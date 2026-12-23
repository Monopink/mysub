use md5::{Digest, Md5};
use mysub::api::sub::{sub_process_with_quanx_mitm, QuanxMitm, SubconverterQuery};
use mysub::update_settings_from_content;
use mysub::Settings;
use mysub::SubconverterTarget;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;
use worker::*;

static PREF_READY: OnceLock<bool> = OnceLock::new();
static CONVERSION_REVISION: OnceLock<String> = OnceLock::new();
static DEFAULT_PREF_CONTENT: &str = include_str!("../../../base/config/my-sub-pref.ini");
static SUBSCRIPTION_URL_HEADER: &str = "x-subscription-url";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManagedSource {
    url: String,
    node_name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManagedConversionRequest {
    query: String,
    sources: Vec<ManagedSource>,
    source_user_agent: String,
    quanx_mitm: Option<QuanxMitm>,
}

fn error_response(message: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&serde_json::json!({ "error": message }))?.with_status(status))
}

fn build_upstream_request_headers(source_user_agent: &str) -> HashMap<String, String> {
    let mut headers = HashMap::new();
    let source_user_agent = source_user_agent.trim();
    if !source_user_agent.is_empty() {
        headers.insert("User-Agent".to_string(), source_user_agent.to_string());
    }
    headers
}

fn pref_content(env: &Env) -> String {
    env.var("SUBCONVERTER_PREF_CONTENT")
        .ok()
        .map(|value| value.to_string())
        .filter(|content| !content.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_PREF_CONTENT.to_string())
}

fn conversion_revision(env: &Env) -> &str {
    CONVERSION_REVISION.get_or_init(|| {
        let mut digest = Md5::new();
        digest.update(env!("MYSUB_BUILD_REVISION"));
        digest.update(pref_content(env));
        format!("{:x}", digest.finalize())
    })
}

async fn ensure_pref_loaded(env: &Env) -> Result<(), String> {
    if PREF_READY.get().copied().unwrap_or(false) {
        return Ok(());
    }

    let pref_content = pref_content(env);
    if pref_content.trim().is_empty() {
        return Err("embedded pref content is empty".to_string());
    }

    update_settings_from_content(&pref_content)
        .await
        .map_err(|err| format!("invalid pref content: {err}"))?;

    // `sub_process` checks `pref_path` and will try to reload from local files
    // when it is empty. In Workers, local pref files do not exist, so we mark
    // settings as initialized from an in-memory source.
    {
        let mut global = Settings::current_mut();
        let settings = std::sync::Arc::make_mut(&mut *global);
        settings.pref_path = "embedded://base/config/my-sub-pref.ini".to_string();
        settings.reload_conf_on_request = false;
    }

    let _ = PREF_READY.set(true);
    Ok(())
}

#[event(fetch)]
pub async fn fetch(mut req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let url = req.url()?;
    if !matches!(url.path(), "/sub" | "/targets" | "/target/resolve") {
        return error_response("not found", 404);
    }
    let valid_method = match url.path() {
        "/sub" => req.method() == Method::Post,
        "/targets" | "/target/resolve" => req.method() == Method::Get,
        _ => false,
    };
    if !valid_method {
        return error_response("method not allowed", 405);
    }

    if url.path() == "/targets" {
        let targets: Vec<String> = std::iter::once("auto".to_string())
            .chain(
                SubconverterTarget::all()
                    .iter()
                    .map(SubconverterTarget::to_str),
            )
            .collect();
        return Response::from_json(&serde_json::json!({ "items": targets }));
    }

    if url.path() == "/target/resolve" {
        let mut query: SubconverterQuery =
            match serde_urlencoded::from_str(url.query().unwrap_or("")) {
                Ok(query) => query,
                Err(error) => return error_response(&format!("invalid query: {error}"), 400),
            };
        query.request_user_agent = Some(req.headers().get("user-agent")?.unwrap_or_default());
        return match query.resolve_target() {
            Ok(selection) => {
                let mut payload = serde_json::json!(selection);
                payload["conversionRevision"] = serde_json::json!(conversion_revision(&env));
                Response::from_json(&payload)
            }
            Err(error) => Ok(Response::from_json(&error)?.with_status(400)),
        };
    }

    if let Err(err) = ensure_pref_loaded(&env).await {
        return error_response(&format!("converter settings unavailable: {err}"), 500);
    }

    let managed_request = {
        let body = match req.json::<ManagedConversionRequest>().await {
            Ok(body) => body,
            Err(_) => return error_response("invalid conversion request", 400),
        };
        if body.sources.is_empty()
            || body.source_user_agent.trim().is_empty()
            || body.source_user_agent.contains('\r')
            || body.source_user_agent.contains('\n')
        {
            return error_response("invalid conversion request", 400);
        }
        body
    };
    let mut query = match serde_urlencoded::from_str::<SubconverterQuery>(&managed_request.query) {
        Ok(q) => q,
        Err(_) => return error_response("invalid conversion request", 400),
    };
    query.managed_source_urls = managed_request
        .sources
        .iter()
        .map(|source| source.url.clone())
        .collect();
    query.managed_source_names = managed_request
        .sources
        .iter()
        .map(|source| source.node_name.clone())
        .collect();

    query.request_user_agent = Some(req.headers().get("user-agent")?.unwrap_or_default());
    let mut upstream_headers = query.request_headers.take().unwrap_or_default();
    upstream_headers.retain(|key, _| !key.eq_ignore_ascii_case("user-agent"));
    upstream_headers.extend(build_upstream_request_headers(
        &managed_request.source_user_agent,
    ));
    query.request_headers = Some(upstream_headers);

    let public_url = req
        .headers()
        .get(SUBSCRIPTION_URL_HEADER)?
        .unwrap_or_else(|| url.to_string());
    let result = match sub_process_with_quanx_mitm(
        Some(public_url),
        query,
        managed_request.quanx_mitm.as_ref(),
    )
    .await
    {
        Ok(resp) => resp,
        Err(err) => return error_response(&format!("conversion failed: {err}"), 500),
    };

    let mut response = Response::ok(result.content)?;
    response
        .headers_mut()
        .set("content-type", &result.content_type)?;
    response = response.with_status(result.status_code);

    for (key, value) in result.headers {
        let _ = response.headers_mut().set(&key, &value);
    }
    response
        .headers_mut()
        .set("x-sub-conversion-revision", conversion_revision(&env))?;
    response
        .headers_mut()
        .set("cache-control", "private, no-store")?;

    Ok(response)
}
