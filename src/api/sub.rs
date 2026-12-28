use log::{debug, error};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

use crate::constants::regex_black_list::REGEX_BLACK_LIST;
pub use crate::generator::config::formats::quanx::QuanxMitm;
use crate::interfaces::subconverter::{
    subconverter_with_quanx_mitm, ConversionError, SubconverterConfigBuilder, UploadStatus,
};
use crate::models::ruleset::RulesetConfigs;
use crate::models::{ProxyGroupConfigs, RegexMatchConfigs, SubconverterTarget};
use crate::parser::subparser::ManagedSource;
use crate::settings::external::ExternalSettings;
use crate::settings::settings::init_settings;
use crate::settings::{refresh_configuration, FromIni, FromIniWithDelimiter};
use crate::utils::reg_valid;
use crate::{RuleBases, Settings, TemplateArgs};

#[cfg(target_arch = "wasm32")]
use {js_sys::Promise, wasm_bindgen::prelude::*, wasm_bindgen_futures::future_to_promise};

// START Helper function for deserializing boolean-like values
mod bool_deserializer {
    use serde::{self, Deserialize, Deserializer};

    pub fn deserialize_option_bool<'de, D>(deserializer: D) -> Result<Option<bool>, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum BoolOrString {
            Bool(bool),
            String(String),
            Int(i64),
        }

        match Option::<BoolOrString>::deserialize(deserializer)? {
            Some(BoolOrString::Bool(b)) => Ok(Some(b)),
            Some(BoolOrString::Int(i)) => match i {
                0 => Ok(Some(false)),
                1 => Ok(Some(true)),
                _ => Ok(None), /* Or return an error: Err(serde::de::Error::custom("invalid
                                * integer for bool")) */
            },
            Some(BoolOrString::String(s)) => match s.to_lowercase().as_str() {
                "true" | "yes" | "1" | "on" => Ok(Some(true)),
                "false" | "no" | "0" | "off" => Ok(Some(false)),
                _ => Ok(None), /* Or return an error:
                                * Err(serde::de::Error::custom(format!("invalid string for bool:
                                * {}", s))) */
            },
            None => Ok(None),
        }
    }
}
// END Helper function

/// Query parameters for subscription conversion
#[derive(Deserialize, Serialize, Debug, Default, Clone)]
pub struct SubconverterQuery {
    /// Explicit output format, or `auto` to select from the original client UA.
    pub target: Option<String>,
    /// Optional explicit Surge syntax version; otherwise use detected/default version.
    pub ver: Option<u32>,
    /// Original download UA. Kept separate from headers used to fetch node sources.
    #[serde(skip)]
    pub request_user_agent: Option<String>,
    /// Clash new field name
    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub new_name: Option<bool>,
    /// URLs to convert (pipe separated)
    pub url: Option<String>,
    #[serde(skip)]
    pub managed_sources: Vec<ManagedSource>,
    #[serde(skip)]
    pub quanx_resource: Option<String>,
    /// Custom group name
    pub group: Option<String>,
    /// Upload path (optional)
    pub upload_path: Option<String>,
    /// Include remarks regex, multiple regexes separated by '|'
    pub include: Option<String>,
    /// Exclude remarks regex, multiple regexes separated by '|'
    pub exclude: Option<String>,
    /// custom groups
    pub groups: Option<String>,
    /// Ruleset contents
    pub ruleset: Option<String>,
    /// External configuration file (optional)
    pub config: Option<String>,

    /// Device ID (for device-specific configurations)
    pub dev_id: Option<String>,
    /// Whether to insert nodes
    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub insert: Option<bool>,
    /// Whether to prepend insert nodes
    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub prepend: Option<bool>,
    /// Custom filename for download
    pub filename: Option<String>,
    /// Append proxy type to remarks
    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub append_type: Option<bool>,
    /// Whether to include subscription user info in response headers
    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub append_info: Option<bool>,
    /// Number of leading source subscriptions used for info aggregation
    pub append_info_n: Option<u32>,
    /// Whether to remove old emoji and add new emoji
    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub emoji: Option<bool>,
    /// Whether to add emoji
    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub add_emoji: Option<bool>,
    /// Whether to remove emoji
    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub remove_emoji: Option<bool>,
    /// List mode (node list only)
    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub list: Option<bool>,
    /// Sort nodes
    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub sort: Option<bool>,

    /// Sort Script
    pub sort_script: Option<String>,

    /// argFilterDeprecated
    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub fdn: Option<bool>,

    /// Information for filtering, rename, emoji addition
    pub rename: Option<String>,
    /// Whether to enable TCP Fast Open
    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub tfo: Option<bool>,
    /// Whether to enable UDP
    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub udp: Option<bool>,
    /// Whether to skip certificate verification
    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub scv: Option<bool>,
    /// Whether to enable TLS 1.3
    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub tls13: Option<bool>,
    /// Enable rule generator
    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub rename_node: Option<bool>,
    /// Update interval in seconds
    pub interval: Option<u32>,
    /// Update strict mode
    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub strict: Option<bool>,
    /// Upload to gist
    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub upload: Option<bool>,
    /// Authentication token
    pub token: Option<String>,
    /// Filter script
    pub filter: Option<String>,

    /// Clash script
    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub script: Option<bool>,
    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub classic: Option<bool>,

    #[serde(
        default,
        deserialize_with = "bool_deserializer::deserialize_option_bool"
    )]
    pub expand: Option<bool>,

    /// Singbox specific parameters
    #[serde(default)]
    pub singbox: HashMap<String, String>,

    /// Request headers
    pub request_headers: Option<HashMap<String, String>>,
}

impl SubconverterQuery {
    pub fn resolve_target(
        &self,
    ) -> Result<crate::utils::useragent::TargetResolution, crate::utils::useragent::TargetError>
    {
        let ua = self
            .request_user_agent
            .as_deref()
            .or_else(|| {
                self.request_headers.as_ref().and_then(|headers| {
                    headers
                        .iter()
                        .find(|(key, _)| key.eq_ignore_ascii_case("user-agent"))
                        .map(|(_, value)| value.as_str())
                })
            })
            .unwrap_or("");
        crate::utils::useragent::resolve_target(
            self.target.as_deref().unwrap_or(""),
            ua,
            self.ver,
            self.new_name,
        )
    }
}

/// Parse a query string into a HashMap
pub fn parse_query_string(query: &str) -> HashMap<String, String> {
    let mut params = HashMap::new();
    for pair in query.split('&') {
        let mut parts = pair.splitn(2, '=');
        if let Some(key) = parts.next() {
            let value = parts.next().unwrap_or("");
            params.insert(key.to_string(), value.to_string());
        }
    }
    params
}

/// Struct to represent a subscription process response
#[derive(Debug, Serialize)]
pub struct SubResponse {
    pub content: String,
    pub content_type: String,
    pub headers: HashMap<String, String>,
    pub status_code: u16,
    #[serde(skip)]
    pub report: Option<crate::models::extra_settings::ConversionReport>,
    #[serde(skip_serializing_if = "is_not_attempted")] // Don't include if upload wasn't attempted
    pub upload_status: UploadStatus,
}

// Helper function for skip_serializing_if
fn is_not_attempted(status: &UploadStatus) -> bool {
    matches!(status, UploadStatus::NotAttempted)
}

impl SubResponse {
    pub fn ok(content: String, content_type: String) -> Self {
        Self {
            content,
            content_type,
            headers: HashMap::new(),
            status_code: 200,
            report: None,
            upload_status: UploadStatus::NotAttempted, // Default to not attempted
        }
    }

    pub fn error(content: String, status_code: u16) -> Self {
        Self {
            content,
            content_type: "text/plain".to_string(),
            headers: HashMap::new(),
            status_code,
            report: None,
            upload_status: UploadStatus::NotAttempted, // Default to not attempted
        }
    }

    pub fn with_headers(mut self, headers: HashMap<String, String>) -> Self {
        self.headers = headers;
        self
    }

    pub fn with_upload_status(mut self, status: UploadStatus) -> Self {
        self.upload_status = status;
        self
    }
}

/// Handler for subscription conversion
pub async fn sub_process(
    req_url: Option<String>,
    query: SubconverterQuery,
) -> Result<SubResponse, Box<dyn std::error::Error>> {
    sub_process_with_quanx_mitm(req_url, query, None).await
}

pub async fn sub_process_with_quanx_mitm(
    req_url: Option<String>,
    mut query: SubconverterQuery,
    mitm: Option<&QuanxMitm>,
) -> Result<SubResponse, Box<dyn std::error::Error>> {
    let selection = match query.resolve_target() {
        Ok(selection) => selection,
        Err(error) => return Ok(SubResponse::error(error.error, 400)),
    };
    if mitm.is_some()
        && (selection.target != SubconverterTarget::QuantumultX
            || query.list != Some(false)
            || query.upload.unwrap_or_default())
    {
        return Ok(SubResponse::error(
            "Invalid Quantumult X MITM output mode".into(),
            400,
        ));
    }
    // Keep a settings snapshot without holding the lock during reload or conversion.
    let mut global = Arc::clone(&Settings::current());

    // not initialized, in wasm that's common for cold start.
    if global.pref_path.is_empty() {
        debug!("Global config not initialized, reloading");
        init_settings("").await?;
        global = Arc::clone(&Settings::current());
    } else if global.reload_conf_on_request && !global.api_mode && !global.generator_mode {
        refresh_configuration().await;
        global = Arc::clone(&Settings::current());
    }

    // Start building configuration
    let mut builder = SubconverterConfigBuilder::new();

    let target = selection.target.clone();
    builder.target(target.clone());

    builder.update_interval(match query.interval {
        Some(interval) => interval,
        None => global.update_interval,
    });
    // Check if we should authorize the request, if we are in API mode
    #[cfg(not(feature = "js-runtime"))]
    let authorized = false;

    #[cfg(feature = "js-runtime")]
    let authorized =
        !global.api_mode || query.token.as_deref().unwrap_or_default() == global.api_access_token;
    builder.authorized(authorized);
    builder.update_strict(query.strict.unwrap_or(global.update_strict));
    builder.strict_export(query.strict.unwrap_or(false));

    if query
        .include
        .clone()
        .is_some_and(|include| REGEX_BLACK_LIST.contains(&include))
        || query
            .exclude
            .clone()
            .is_some_and(|exclude| REGEX_BLACK_LIST.contains(&exclude))
    {
        return Ok(SubResponse::error(
            "Invalid regex in request!".to_string(),
            400,
        ));
    }

    let enable_insert = match query.insert {
        Some(insert) => insert,
        None => global.enable_insert,
    };

    if enable_insert && query.managed_sources.is_empty() {
        builder.insert_urls(global.insert_urls.clone());
        // 加在前面还是加在后面
        builder.prepend_insert(query.prepend.unwrap_or(global.prepend_insert));
    }

    if query.managed_sources.is_empty() {
        let urls = match query.url.as_deref() {
            Some(query_url) => query_url.split('|').map(|s| s.to_owned()).collect(),
            None => {
                if authorized {
                    global.default_urls.clone()
                } else {
                    vec![]
                }
            }
        };
        builder.urls(urls);
    } else {
        builder.managed_sources(std::mem::take(&mut query.managed_sources));
    }

    // TODO: what if urls still empty after insert?

    // Create template args from request parameters and other settings
    let mut template_args = TemplateArgs::default();
    template_args.global_vars = global.template_vars.clone();
    template_args.node_list_url = req_url
        .as_deref()
        .and_then(|value| url::Url::parse(value).ok())
        .filter(|url| matches!(url.scheme(), "http" | "https") && url.host_str().is_some())
        .map(|mut url| {
            let params: Vec<_> = url
                .query_pairs()
                .filter(|(key, _)| key != "target" && key != "list")
                .map(|(key, value)| (key.into_owned(), value.into_owned()))
                .collect();
            url.set_query(None);
            url.set_fragment(None);
            url.query_pairs_mut()
                .extend_pairs(params)
                .append_pair("target", &target.to_str())
                .append_pair("list", "true");
            url.to_string()
        });

    template_args.request_params = query.clone();
    template_args.request_params.target = Some(target.to_str());
    template_args.request_params.ver = selection.surge_version;
    template_args.request_params.new_name = if target.is_clash() {
        selection.clash_new_name
    } else {
        None
    };

    builder.append_proxy_type(query.append_type.unwrap_or(global.append_type));
    builder.append_info(query.append_info.unwrap_or(global.append_userinfo));
    builder.append_info_n(query.append_info_n.map(|v| v as usize));

    let mut arg_expand_rulesets = query.expand;
    if target.is_clash() && query.script.is_none() {
        arg_expand_rulesets = Some(true);
    }

    // flags
    builder.tfo(query.tfo.or(global.tfo_flag));
    builder.udp(query.udp.or(global.udp_flag));
    builder.skip_cert_verify(query.scv.or(global.skip_cert_verify));
    builder.tls13(query.tls13.or(global.tls13_flag));
    builder.sort(query.sort.unwrap_or(global.enable_sort));
    builder.sort_script(query.sort_script.unwrap_or(global.sort_script.clone()));

    builder.filter_deprecated(query.fdn.unwrap_or(global.filter_deprecated));
    builder.clash_new_field_name(
        selection
            .clash_new_name
            .unwrap_or(global.clash_use_new_field),
    );
    builder.clash_script(query.script.unwrap_or_default());
    builder.clash_classical_ruleset(query.classic.unwrap_or_default());
    let nodelist = query.list.unwrap_or_default();
    builder.nodelist(nodelist);
    if query.quanx_resource.is_some() && (!nodelist || target != SubconverterTarget::QuantumultX) {
        return Ok(SubResponse::error("Invalid resource request".into(), 400));
    }
    let quanx_resource = query.quanx_resource.take();
    builder.quanx_resource(quanx_resource.clone());

    if arg_expand_rulesets != Some(true) {
        builder.clash_new_field_name(true);
    } else {
        builder.managed_config_prefix(global.managed_config_prefix.clone());
        builder.clash_script(false);
    }

    let mut ruleset_configs = global.custom_rulesets.clone();
    let mut custom_group_configs = global.custom_proxy_groups.clone();
    builder.overwrite_original_rules(global.overwrite_original_rules);

    // 这部分参数有优先级：query > external > global
    builder.include_remarks(global.include_remarks.clone());
    builder.exclude_remarks(global.exclude_remarks.clone());
    builder.rename_array(global.renames.clone());
    builder.emoji_array(global.emojis.clone());
    builder.add_emoji(global.add_emoji);
    builder.remove_emoji(global.remove_emoji);
    builder.enable_rule_generator(global.enable_rule_gen);
    let mut rule_bases = RuleBases {
        clash_rule_base: global.clash_base.clone(),
        surge_rule_base: global.surge_base.clone(),
        surfboard_rule_base: global.surfboard_base.clone(),
        mellow_rule_base: global.mellow_base.clone(),
        quan_rule_base: global.quan_base.clone(),
        quanx_rule_base: global.quanx_base.clone(),
        loon_rule_base: global.loon_base.clone(),
        sssub_rule_base: global.ssub_base.clone(),
        singbox_rule_base: global.singbox_base.clone(),
    };
    builder.rule_bases(rule_bases.clone());
    builder.template_args(template_args.clone());

    let ext_config = match query.config.as_deref() {
        Some(config) => config.to_owned(),
        None => global.default_ext_config.clone(),
    };
    if !ext_config.is_empty() {
        debug!("Loading external configuration");

        // In WebAssembly environment, we can't use std::thread::spawn
        // Instead, we use the async version directly
        let extconf_result = ExternalSettings::load_from_file(&ext_config, &template_args).await;

        match extconf_result {
            Ok(extconf) => {
                debug!("Loaded external configuration");
                if let Some(id) = quanx_resource.as_deref() {
                    match extconf.node_policy.quanx_resources() {
                        Ok(resources) if resources.iter().any(|(name, _)| *name == id) => {}
                        Ok(_) => return Ok(SubResponse::error("Resource unavailable".into(), 404)),
                        Err(_) => return Ok(SubResponse::error("Invalid resource configuration".into(), 502)),
                    }
                }
                if !nodelist {
                    template_args.quanx_partitioned = !extconf.node_policy.quanx_resources.is_empty();
                    if let Some(tpl_args) = &extconf.tpl_args {
                        template_args.local_vars = tpl_args.clone();
                    }
                    builder.template_args(template_args);

                    if rule_bases.select_external_base(&target, &extconf, &global.base_path).await.is_err() {
                        return Ok(SubResponse::error("Client base unavailable".into(), 502));
                    }
                    if !target.is_simple() {
                        if target == SubconverterTarget::QuantumultX {
                            builder.quanx_node_delivery(extconf.quanx_node_delivery);
                            builder.quanx_excluded_proxy_groups(extconf.excluded_proxy_groups);
                        }
                        if !extconf.custom_rulesets.is_empty() {
                            ruleset_configs = extconf.custom_rulesets;
                        }
                        if !extconf.custom_proxy_groups.is_empty() {
                            custom_group_configs = extconf.custom_proxy_groups;
                        }
                        if let Some(enable_rule_gen) = extconf.enable_rule_generator {
                            builder.enable_rule_generator(enable_rule_gen);
                        }
                        if let Some(overwrite_original_rules) = extconf.overwrite_original_rules {
                            builder.overwrite_original_rules(overwrite_original_rules);
                        }
                    }
                    builder.rule_bases(rule_bases);
                    builder.required_proxy_groups(extconf.required_proxy_groups);
                }
                builder.node_policy(extconf.node_policy);
                if !extconf.rename_nodes.is_empty() {
                    builder.rename_array(extconf.rename_nodes);
                }
                if !extconf.emojis.is_empty() {
                    builder.emoji_array(extconf.emojis);
                }
                if !extconf.include_remarks.is_empty() {
                    builder.include_remarks(extconf.include_remarks);
                }
                if !extconf.exclude_remarks.is_empty() {
                    builder.exclude_remarks(extconf.exclude_remarks);
                }
                if extconf.add_emoji.is_some() {
                    builder.add_emoji(extconf.add_emoji.unwrap());
                }
                if extconf.remove_old_emoji.is_some() {
                    builder.remove_emoji(extconf.remove_old_emoji.unwrap());
                }
            }
            Err(_) => {
                let mut response = SubResponse::error("Configuration unavailable".into(), 502);
                response.headers.insert("x-sub-error-code".into(), "SOURCE_UNAVAILABLE".into());
                response.headers.insert("x-sub-error-stage".into(), "load".into());
                return Ok(response);
            }
        }
    }

    // 请求参数的覆盖优先级最高
    if let Some(include) = query.include.as_deref() {
        if reg_valid(&include) {
            builder.include_remarks(vec![include.to_owned()]);
        }
    }
    if let Some(exclude) = query.exclude.as_deref() {
        if reg_valid(&exclude) {
            builder.exclude_remarks(vec![exclude.to_owned()]);
        }
    }
    if let Some(emoji) = query.emoji {
        builder.add_emoji(emoji);
        builder.remove_emoji(true);
    }

    if let Some(add_emoji) = query.add_emoji {
        builder.add_emoji(add_emoji);
    }
    if let Some(remove_emoji) = query.remove_emoji {
        builder.remove_emoji(remove_emoji);
    }
    if let Some(rename) = query.rename.as_deref() {
        if !rename.is_empty() {
            let v_array: Vec<String> = rename.split('`').map(|s| s.to_string()).collect();
            builder.rename_array(RegexMatchConfigs::from_ini_with_delimiter(&v_array, "@"));
        }
    }

    if ext_config.is_empty() && !target.is_simple() {
        // loading custom groups
        if !query
            .groups
            .as_deref()
            .is_none_or(|groups| groups.is_empty())
            && !nodelist
        {
            if let Some(groups) = query.groups.as_deref() {
                let v_array: Vec<String> = groups.split('@').map(|s| s.to_string()).collect();
                custom_group_configs = ProxyGroupConfigs::from_ini(&v_array);
            }
        }
        // loading custom rulesets
        if !query
            .ruleset
            .as_deref()
            .is_none_or(|ruleset| ruleset.is_empty())
            && !nodelist
        {
            if let Some(ruleset) = query.ruleset.as_deref() {
                let v_array: Vec<String> = ruleset.split('@').map(|s| s.to_string()).collect();
                ruleset_configs = RulesetConfigs::from_ini(&v_array);
            }
        }
    }
    builder.proxy_groups(custom_group_configs);
    builder.ruleset_configs(ruleset_configs);

    // TODO: process with the script runtime

    // parse settings

    // Process group name
    builder.group_name(query.group.clone());
    builder.filename(query.filename.clone());
    builder.upload(query.upload.unwrap_or_default());

    // Process filter script
    let filter = query.filter.unwrap_or(global.filter_script.clone());
    if !filter.is_empty() {
        builder.filter_script(Some(filter));
    }

    // // Process device ID
    // if let Some(dev_id) = &query.dev_id {
    //     builder.device_id(Some(dev_id.clone()));
    // }

    // // Set managed config prefix from global settings
    // if !global.managed_config_prefix.is_empty() {
    //     builder =
    // builder.managed_config_prefix(global.managed_config_prefix.clone()); }

    let mut source_headers = query.request_headers.clone().unwrap_or_default();
    if !source_headers
        .keys()
        .any(|key| key.eq_ignore_ascii_case("user-agent"))
    {
        source_headers.insert("User-Agent".into(), selection.source_user_agent.into());
    }
    builder.request_headers(source_headers);

    // Build and validate configuration
    let config = match builder.build() {
        Ok(cfg) => cfg,
        Err(e) => {
            error!("Failed to build subconverter config");
            return Ok(SubResponse::error(
                format!("Configuration error: {}", e),
                400,
            ));
        }
    };

    // Run subconverter directly instead of spawning a thread
    // This is necessary for WebAssembly compatibility
    debug!("Running subconverter for {}", target.to_str());
    let subconverter_result = subconverter_with_quanx_mitm(config, mitm).await;

    match subconverter_result {
        Ok(result) => {
            // Determine content type based on target
            let content_type = match target {
                SubconverterTarget::Clash
                | SubconverterTarget::ClashR
                | SubconverterTarget::SingBox => "application/yaml",
                SubconverterTarget::SSSub | SubconverterTarget::SSD => "application/json",
                _ => "text/plain",
            };

            debug!("Subconverter completed successfully");
            let mut headers = result.headers;
            headers.insert("x-sub-target".into(), selection.target.to_str());
            headers.insert("vary".into(), "User-Agent".into());
            headers.insert("cache-control".into(), "private, no-store".into());
            let mut response = SubResponse::ok(result.content, content_type.to_string())
                .with_headers(headers)
                .with_upload_status(result.upload_status);
            response.report = Some(result.report);
            Ok(response)
        }
        Err(ConversionError::Rulesets(mut headers)) => {
            headers.insert(
                "x-sub-error-code".into(),
                "REQUIRED_RULESETS_UNAVAILABLE".into(),
            );
            headers.insert("x-sub-error-stage".into(), "convert".into());
            Ok(
                SubResponse::error("Required rulesets unavailable".into(), 502)
                    .with_headers(headers),
            )
        }
        Err(e) => {
            error!("Subconverter conversion failed with status {}", e.status_code());
            let mut response = SubResponse::error("Conversion failed".into(), e.status_code());
            if let Some((code, stage, source_group, source_index, upstream_status)) = e.diagnostic()
            {
                response
                    .headers
                    .insert("x-sub-error-code".into(), code.into());
                response
                    .headers
                    .insert("x-sub-error-stage".into(), stage.into());
                if let Some(source_group) = source_group {
                    response
                        .headers
                        .insert("x-sub-error-source-group".into(), source_group.into());
                }
                if let Some(source_index) = source_index {
                    response
                        .headers
                        .insert("x-sub-error-source-index".into(), source_index.to_string());
                }
                if let Some(upstream_status) = upstream_status {
                    response.headers.insert(
                        "x-sub-error-upstream-status".into(),
                        upstream_status.to_string(),
                    );
                }
            }
            Ok(response)
        }
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn sub_process_wasm(query_json: &str) -> Promise {
    // Parse the query from JSON
    let query = match serde_json::from_str::<SubconverterQuery>(query_json) {
        Ok(q) => q,
        Err(e) => {
            return Promise::reject(&JsValue::from_str(&format!("Failed to parse query: {}", e)));
        }
    };

    // Create a future for the async sub_process
    let future = async move {
        match sub_process(None, query).await {
            Ok(response) => {
                // Convert the SubResponse to JSON string
                match serde_json::to_string(&response) {
                    Ok(json) => Ok(JsValue::from_str(&json)),
                    Err(e) => Err(JsValue::from_str(&format!(
                        "Failed to serialize response: {}",
                        e
                    ))),
                }
            }
            Err(e) => Err(JsValue::from_str(&format!(
                "Conversion processing error: {}",
                e
            ))),
        }
    };

    // Convert the future to a JavaScript Promise
    future_to_promise(future)
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn init_settings_wasm(pref_path: &str) -> Promise {
    let pref_path = pref_path.to_string();
    let future = async move {
        match init_settings(&pref_path).await {
            Ok(_) => Ok(JsValue::from_bool(true)),
            Err(e) => Err(JsValue::from_str(&format!(
                "Failed to initialize settings: {}",
                e
            ))),
        }
    };

    future_to_promise(future)
}
