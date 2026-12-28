use crate::models::Proxy;
use crate::parser::explodes::*;
use crate::parser::infoparser::{get_sub_info_from_nodes, get_sub_info_from_ssd};
use crate::parser::parse_settings::ParseSettings;
use crate::resources::{load_text, parse_location, resource_exists, ResourceLoadOptions};
use crate::utils::http::get_sub_info_from_header;
use crate::utils::matcher::NodeSelector;
use crate::utils::network::is_link;
use crate::utils::url::url_decode;
use crate::utils::web_get_async;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
    Subscription,
    Node,
}

impl SourceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Subscription => "subscription",
            Self::Node => "node",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceIdentity {
    pub id: String,
    pub kind: SourceKind,
    pub tags: Vec<String>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchedSubscription {
    pub body: String,
    pub user_info: Option<String>,
}

#[derive(Clone, Deserialize)]
pub struct ManagedSource {
    pub id: String,
    pub kind: SourceKind,
    pub tags: Vec<String>,
    pub input: String,
    pub subscription: Option<FetchedSubscription>,
}

impl std::fmt::Debug for ManagedSource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ManagedSource")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

pub fn is_subscription_url(input: &str) -> bool {
    !input.chars().any(char::is_whitespace)
        && url::Url::parse(input).is_ok_and(|url| {
            matches!(url.scheme(), "http" | "https") && url.host().is_some()
        })
}

pub async fn add_managed_nodes(
    source: &ManagedSource,
    all_nodes: &mut Vec<Proxy>,
    group_id: i32,
    settings: &mut ParseSettings,
) -> Result<(), SourceParseError> {
    let mut nodes = match source.kind {
        SourceKind::Node => vec![parse_single_node(&source.input)
            .ok_or(SourceParseError::InvalidLink)?],
        SourceKind::Subscription => {
            if let Some(subscription) = &source.subscription {
                parse_subscription_body(
                    &subscription.body,
                    subscription.user_info.clone().unwrap_or_default(),
                    settings,
                )?
            } else if is_subscription_url(&source.input) {
                fetch_subscription(&source.input, settings).await?
            } else {
                return Err(SourceParseError::InvalidLink);
            }
        }
    };
    let identity = SourceIdentity {
        id: source.id.clone(),
        kind: source.kind,
        tags: source.tags.clone(),
    };
    for node in &mut nodes {
        node.source = Some(identity.clone());
        node.original_remark = Some(node.remark.clone());
    }
    filter_nodes(
        &mut nodes,
        settings.exclude_remarks.as_ref(),
        settings.include_remarks.as_ref(),
        group_id,
    );
    all_nodes.append(&mut nodes);
    Ok(())
}

pub fn validate_subscription_body(content: &str) -> Option<usize> {
    let mut nodes = Vec::new();
    parse_subscription_content(content, &mut nodes).filter(|count| *count > 0)
}

async fn fetch_subscription(
    input: &str,
    settings: &mut ParseSettings,
) -> Result<Vec<Proxy>, SourceParseError> {
    let response = web_get_async(input, &settings.proxy, settings.request_header.as_ref())
        .await
        .map_err(|_| SourceParseError::FetchFailed)?;
    if !(200..300).contains(&response.status) {
        return Err(SourceParseError::HttpStatus(response.status));
    }
    parse_subscription_body(&response.body, get_sub_info_from_header(&response.headers), settings)
}

fn parse_subscription_body(
    content: &str,
    header_info: String,
    settings: &mut ParseSettings,
) -> Result<Vec<Proxy>, SourceParseError> {
    let mut nodes = Vec::new();
    if content.is_empty() {
        return if settings.allow_empty_subscription {
            Ok(nodes)
        } else {
            Err(SourceParseError::EmptySubscription)
        };
    }
    match parse_subscription_content(content, &mut nodes) {
        Some(0) if settings.allow_empty_subscription => return Ok(nodes),
        Some(count) if count > 0 => {}
        _ => return Err(SourceParseError::InvalidSubscription),
    }
    if content.starts_with("ssd://") {
        settings.sub_info = get_sub_info_from_ssd(content);
    } else if !header_info.is_empty() {
        settings.sub_info = Some(header_info);
    } else if let (Some(stream), Some(time)) = (&settings.stream_rules, &settings.time_rules) {
        settings.sub_info = get_sub_info_from_nodes(&nodes, stream, time);
    }
    Ok(nodes)
}

/// Equivalent to ConfType enum in C++
#[derive(Debug, PartialEq, Eq)]
pub enum ConfType {
    SOCKS,
    HTTP,
    SUB,
    Embedded,
    Netch,
    Local,
    Unknown,
}

#[derive(Debug, thiserror::Error)]
pub enum SourceParseError {
    #[error("unsupported script source")]
    ScriptUnsupported,
    #[error("source request failed")]
    FetchFailed,
    #[error("source returned HTTP {0}")]
    HttpStatus(u16),
    #[error("source contains no proxy nodes")]
    InvalidSubscription,
    #[error("source response is empty")]
    EmptySubscription,
    #[error("local source access is not authorized")]
    LocalUnauthorized,
    #[error("local source is unavailable")]
    LocalUnavailable,
    #[error("local source is not a valid configuration")]
    InvalidLocal,
    #[error("embedded source is unavailable")]
    EmbeddedUnavailable,
    #[error("embedded source is not a valid configuration")]
    InvalidEmbedded,
    #[error("source link has an unsupported format")]
    InvalidLink,
    #[error("source must have exactly one configured role tag")]
    InvalidSourceRole,
}

/// Transform of C++ addNodes function
/// Adds nodes from a link to the provided vector
///
/// # Arguments
/// * `link` - Link to parse for proxies
/// * `all_nodes` - Vector to add nodes to
/// * `group_id` - Group ID to assign to nodes
/// * `parse_settings` - Settings for parsing
///
/// # Returns
/// * `Ok(())` on success
/// * `Err(SourceParseError)` with a safe reason on failure
pub async fn add_nodes(
    mut link: String,
    all_nodes: &mut Vec<Proxy>,
    group_id: i32,
    parse_settings: &mut ParseSettings,
) -> Result<(), SourceParseError> {
    // Extract references to settings for easier access
    let stream_rules = parse_settings.stream_rules.as_ref();
    let time_rules = parse_settings.time_rules.as_ref();
    let authorized = parse_settings.authorized;

    // Variables to store data during processing
    let mut nodes: Vec<Proxy> = Vec::new();
    let mut custom_group = String::new();

    // Clean up the link string - remove quotes
    link = link.replace("\"", "");

    // Handle JavaScript scripts (Not implementing JS support here)
    #[cfg(feature = "js-runtime")]
    if authorized && link.starts_with("script:") {
        // Script processing would go here
        return Err(SourceParseError::ScriptUnsupported);
    }

    // Handle tag: prefix for custom group
    if link.starts_with("tag:") {
        if let Some(pos) = link.find(',') {
            custom_group = link[4..pos].to_string();
            link = link[pos + 1..].to_string();
        }
    }

    // Handle null node
    if link == "nullnode" {
        let mut null_node = Proxy::default();
        null_node.group_id = 0;
        all_nodes.push(null_node);
        return Ok(());
    }

    // Determine link type
    let link_type = if link.starts_with("https://t.me/socks") || link.starts_with("tg://socks") {
        ConfType::SOCKS
    } else if link.starts_with("https://t.me/http") || link.starts_with("tg://http") {
        ConfType::HTTP
    } else if is_link(&link) || link.starts_with("surge:///install-config") {
        ConfType::SUB
    } else if link.starts_with("Netch://") {
        ConfType::Netch
    } else {
        match parse_location(&link) {
            Ok(crate::resources::ResourceLocation::Url(_)) => ConfType::SUB,
            Ok(crate::resources::ResourceLocation::Embedded(_)) => ConfType::Embedded,
            Ok(crate::resources::ResourceLocation::LocalPath(_)) => {
                if resource_exists(&link, None).await {
                    ConfType::Local
                } else {
                    ConfType::Unknown
                }
            }
            Err(_) => ConfType::Unknown,
        }
    };

    match link_type {
        ConfType::SUB => {
            // Handle subscription links
            if link.starts_with("surge:///install-config") {
                // Extract URL from Surge config link
                if let Some(url_arg) = get_url_arg(&link, "url") {
                    link = url_decode(&url_arg);
                }
            }

            nodes = fetch_subscription(&link, parse_settings).await?;
        }
        ConfType::Local => {
            if !authorized {
                return Err(SourceParseError::LocalUnauthorized);
            }

            // Read and parse local file
            let content = match explode_conf(&link).await {
                Ok(content) => content,
                Err(_) => return Err(SourceParseError::LocalUnavailable),
            };
            let result = explode_conf_content(&content, &mut nodes);
            if result > 0 {
                // The rest is similar to SUB case
                // Get subscription info
                if link.starts_with("ssd://") {
                    // Extract info from SSD subscription
                    if let Some(info) = get_sub_info_from_ssd(&link) {
                        parse_settings.sub_info = Some(info);
                    }
                } else {
                    // Try to get info from nodes
                    if let (Some(stream_rules_unwrapped), Some(time_rules_unwrapped)) =
                        (stream_rules, time_rules)
                    {
                        if let Some(info) = get_sub_info_from_nodes(
                            &nodes,
                            stream_rules_unwrapped,
                            time_rules_unwrapped,
                        ) {
                            parse_settings.sub_info = Some(info);
                        }
                    }
                }

            } else {
                return Err(SourceParseError::InvalidLocal);
            }
        }
        ConfType::Embedded => {
            let result = explode_conf(&link).await.map(|content| {
                let mut extracted = Vec::new();
                let parse_count = explode_conf_content(&content, &mut extracted);
                (parse_count, extracted)
            });

            let (parse_count, parsed_nodes) = match result {
                Ok((count, parsed_nodes)) => (count, parsed_nodes),
                Err(_) => return Err(SourceParseError::EmbeddedUnavailable),
            };

            if parse_count <= 0 {
                return Err(SourceParseError::InvalidEmbedded);
            }

            if let (Some(stream_rules_unwrapped), Some(time_rules_unwrapped)) =
                (stream_rules, time_rules)
            {
                if let Some(info) =
                    get_sub_info_from_nodes(&parsed_nodes, stream_rules_unwrapped, time_rules_unwrapped)
                {
                    parse_settings.sub_info = Some(info);
                }
            }

            nodes = parsed_nodes;
        }
        _ => {
            nodes.push(parse_single_node(&link).ok_or(SourceParseError::InvalidLink)?);
        }
    }
    for node in &mut nodes {
        node.original_remark = Some(node.remark.clone());
        if !custom_group.is_empty() {
            node.group.clone_from(&custom_group);
        }
    }
    filter_nodes(
        &mut nodes,
        parse_settings.exclude_remarks.as_ref(),
        parse_settings.include_remarks.as_ref(),
        group_id,
    );
    all_nodes.append(&mut nodes);
    Ok(())
}

/// Extracts a specific argument from a URL
fn get_url_arg(url: &str, arg_name: &str) -> Option<String> {
    if let Some(query_start) = url.find('?') {
        let query = &url[query_start + 1..];
        for pair in query.split('&') {
            let parts: Vec<&str> = pair.split('=').collect();
            if parts.len() == 2 && parts[0] == arg_name {
                return Some(parts[1].to_string());
            }
        }
    }
    None
}

/// Parses a configuration file into a vector of Proxy objects
/// Returns the number of proxies parsed
async fn explode_conf(path: &str) -> Result<String, String> {
    let options = ResourceLoadOptions {
        proxy: None,
        scope_base_path: None,
    };
    load_text(path, &options)
        .await
        .map_err(|e| format!("failed to load {}: {}", path, e))
}

/// Filters nodes based on include/exclude rules
fn filter_nodes(
    nodes: &mut Vec<Proxy>,
    exclude_remarks: Option<&Vec<String>>,
    include_remarks: Option<&Vec<String>>,
    group_id: i32,
) {
    let excludes = exclude_remarks
        .into_iter()
        .flatten()
        .map(|pattern| NodeSelector::compile(pattern))
        .collect::<Vec<_>>();
    let includes = include_remarks
        .into_iter()
        .flatten()
        .map(|pattern| NodeSelector::compile(pattern))
        .collect::<Vec<_>>();
    let mut node_index = 0;
    nodes.retain_mut(|node| {
        if excludes.iter().any(|selector| selector.matches_filter(node))
            || (!includes.is_empty() && !includes.iter().any(|selector| selector.matches_filter(node)))
        {
            return false;
        }
        node.id = node_index;
        node.group_id = group_id;
        node_index += 1;
        true
    });
}

#[cfg(all(test, feature = "web-api", not(target_arch = "wasm32")))]
mod managed_source_tests {
    use super::*;
    use actix_web::{rt, web, App, HttpResponse, HttpServer};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[actix_web::test]
    async fn explicit_kind_controls_fetch_and_keeps_identity_through_filtering() {
        let calls = web::Data::new(AtomicUsize::new(0));
        let server_calls = calls.clone();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let input = format!("http://{}#Example", listener.local_addr().unwrap());
        let server = HttpServer::new(move || {
            App::new().app_data(server_calls.clone()).route("/", web::get().to(
                |calls: web::Data<AtomicUsize>| async move {
                    calls.fetch_add(1, Ordering::Relaxed);
                    HttpResponse::Ok().body("http://upstream.example:8080#Example\nhttp://upstream.example:8081#Excluded")
                },
            ))
        }).workers(1).listen(listener).unwrap().run();
        let handle = server.handle();
        rt::spawn(server);

        let mut settings = ParseSettings {
            include_remarks: Some(vec!["^Example$".into()]),
            ..ParseSettings::default()
        };
        let mut nodes = Vec::new();
        let mut source = ManagedSource {
            id: "stable-local-id".into(),
            kind: SourceKind::Node,
            tags: vec!["trusted".into()],
            input,
            subscription: None,
        };
        add_managed_nodes(&source, &mut nodes, 0, &mut settings).await.unwrap();
        assert_eq!(calls.load(Ordering::Relaxed), 0);
        source.kind = SourceKind::Subscription;
        source.id = "stable-subscription-id".into();
        add_managed_nodes(&source, &mut nodes, 1, &mut settings).await.unwrap();
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        assert_eq!(nodes.len(), 2);
        nodes.reverse();
        for (node, expected_id) in nodes.iter_mut().zip(["stable-subscription-id", "stable-local-id"]) {
            node.remark = "Renamed".into();
            let identity = node.source.as_ref().unwrap();
            assert_eq!(identity.id, expected_id);
            assert_eq!(identity.tags, ["trusted"]);
            assert_eq!(node.original_remark.as_deref(), Some("Example"));
        }
        source.kind = SourceKind::Node;
        source.input.push_str("\nhttp://invalid.example:8080");
        assert!(matches!(
            add_managed_nodes(&source, &mut nodes, 2, &mut settings).await,
            Err(SourceParseError::InvalidLink)
        ));
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        handle.stop(true).await;
    }
}
