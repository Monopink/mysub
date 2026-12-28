use crate::generator::config::formats::quanx::{proxy_to_quanx_with_mitm, QuanxMitm};
use crate::generator::config::formats::single::{proxy_to_single, ProxyUriTypes};
use crate::generator::config::formats::ssd::proxy_to_ssd;
use crate::generator::config::formats::{
    loon::proxy_to_loon, mellow::proxy_to_mellow, quan::proxy_to_quan, singbox::proxy_to_singbox,
    ss_sub::proxy_to_ss_sub, surge::proxy_to_surge,
};
use crate::generator::exports::proxy_to_clash::proxy_to_clash;
use crate::generator::ruleconvert::ruleset_to_ini::IniDialect;
use crate::models::ruleset::RulesetConfigs;
use crate::models::{
    ExtraSettings, Proxy, ProxyGroupConfigs, RegexMatchConfig, RulesetContent, SubconverterTarget,
};
use crate::parser::parse_settings::ParseSettings;
use crate::parser::subparser::{add_managed_nodes, add_nodes, ManagedSource, SourceKind, SourceParseError};
use crate::resources::{load_text, resource_exists, ResourceLoadOptions};
use crate::rulesets::ruleset::{prepare_rulesets, RulesetDelivery};
use crate::utils::file_get_async;
use crate::utils::http::parse_proxy;
use crate::{Settings, TemplateArgs};
use case_insensitive_string::CaseInsensitiveString;
use log::{error, info, warn};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, Default)]
pub struct RuleBases {
    // Rule bases
    pub clash_rule_base: String,
    pub surge_rule_base: String,
    pub surfboard_rule_base: String,
    pub mellow_rule_base: String,
    pub quan_rule_base: String,
    pub quanx_rule_base: String,
    pub loon_rule_base: String,
    pub sssub_rule_base: String,
    pub singbox_rule_base: String,
}

/// Configuration for subconverter
#[derive(Debug)]
pub struct SubconverterConfig {
    /// Target conversion format
    pub target: SubconverterTarget,
    /// URLs to parse
    pub urls: Vec<String>,
    pub managed_sources: Vec<ManagedSource>,
    pub node_policy: crate::models::node_policy::NodePolicy,
    /// URLs to insert
    pub insert_urls: Vec<String>,
    /// Whether to prepend inserted nodes
    pub prepend_insert: bool,
    /// Custom group name
    pub group_name: Option<String>,
    /// Ruleset configs
    pub ruleset_configs: RulesetConfigs,
    /// Custom proxy groups
    pub proxy_groups: ProxyGroupConfigs,
    /// Include nodes matching these remarks
    pub include_remarks: Vec<String>,
    /// Exclude nodes matching these remarks
    pub exclude_remarks: Vec<String>,
    /// Additional settings
    pub extra: ExtraSettings,
    /// Device ID for certain formats
    pub device_id: Option<String>,
    /// Filename for download
    pub filename: Option<String>,
    /// Update interval in seconds
    pub update_interval: u32,
    /// Filter script
    pub filter_script: Option<String>,
    /// Whether update is strict
    pub update_strict: bool,
    /// Managed config prefix
    pub managed_config_prefix: String,
    /// Upload path
    pub upload_path: Option<String>,
    /// Whether to upload the result
    pub upload: bool,
    /// Proxy for fetching subscriptions
    pub proxy: Option<String>,
    /// Authentication token
    pub token: Option<String>,
    /// Whether this request is authorized
    pub authorized: bool,
    /// Subscription information
    pub sub_info: Option<String>,
    /// Rule bases
    pub rule_bases: RuleBases,
    /// Template arguments
    pub template_args: Option<TemplateArgs>,
    /// Request headers
    pub request_headers: Option<HashMap<String, String>>,
    /// Whether to include aggregated subscription user info in response headers
    pub append_info: bool,
    /// Number of leading main source URLs used for user info aggregation
    pub append_info_n: Option<usize>,
}

/// Builder for SubconverterConfig
#[derive(Debug)]
pub struct SubconverterConfigBuilder {
    config: SubconverterConfig,
}

impl Default for SubconverterConfigBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl SubconverterConfigBuilder {
    /// Create a new default builder
    pub fn new() -> Self {
        SubconverterConfigBuilder {
            config: SubconverterConfig {
                target: SubconverterTarget::Clash,
                urls: Vec::new(),
                managed_sources: Vec::new(),
                node_policy: Default::default(),
                insert_urls: Vec::new(),
                prepend_insert: false,
                group_name: None,
                ruleset_configs: RulesetConfigs::default(),
                proxy_groups: Vec::new(),
                include_remarks: Vec::new(),
                exclude_remarks: Vec::new(),
                extra: ExtraSettings::default(),
                device_id: None,
                filename: None,
                update_interval: 86400, // 24 hours
                filter_script: None,
                update_strict: false,
                managed_config_prefix: String::new(),
                upload_path: None,
                upload: false,
                proxy: None,
                token: None,
                authorized: false,
                sub_info: None,
                rule_bases: RuleBases::default(),
                template_args: None,
                request_headers: None,
                append_info: true,
                append_info_n: None,
            },
        }
    }

    /// Set the target format
    pub fn target(&mut self, target: SubconverterTarget) -> &mut Self {
        self.config.target = target;
        self
    }

    /// Set target from string
    pub fn target_from_str(&mut self, target: &str) -> &mut Self {
        if let Some(t) = SubconverterTarget::from_str(target) {
            self.config.target = t;
        }
        self
    }

    /// Set Surge version if target is Surge
    pub fn surge_version(&mut self, version: i32) -> &mut Self {
        if let SubconverterTarget::Surge(_) = self.config.target {
            self.config.target = SubconverterTarget::Surge(version);
        }
        self
    }

    /// Add a URL to parse
    pub fn add_url(&mut self, url: &str) -> &mut Self {
        self.config.urls.push(url.to_string());
        self
    }

    /// Set URLs to parse
    pub fn urls(&mut self, urls: Vec<String>) -> &mut Self {
        self.config.urls = urls;
        self
    }

    pub fn managed_sources(&mut self, sources: Vec<ManagedSource>) -> &mut Self {
        self.config.managed_sources = sources;
        self
    }

    pub fn node_policy(&mut self, policy: crate::models::node_policy::NodePolicy) -> &mut Self {
        self.config.node_policy = policy;
        self
    }

    pub(crate) fn quanx_resource(&mut self, resource: Option<String>) -> &mut Self {
        self.config.extra.quanx_resource = resource;
        self
    }

    pub(crate) fn strict_export(&mut self, strict: bool) -> &mut Self {
        self.config.extra.strict_export = strict;
        self
    }

    pub fn required_proxy_groups(&mut self, groups: Vec<String>) -> &mut Self {
        self.config.extra.required_proxy_groups = groups;
        self
    }

    /// Set URLs from pipe-separated string
    pub fn urls_from_str(&mut self, urls: &str) -> &mut Self {
        self.config.urls = urls.split('|').map(|s| s.trim().to_string()).collect();
        self
    }

    /// Add an insert URL
    pub fn add_insert_url(&mut self, url: &str) -> &mut Self {
        if !url.is_empty() {
            self.config.insert_urls.push(url.to_string());
        }
        self
    }

    /// Set insert URLs
    pub fn insert_urls(&mut self, urls: Vec<String>) -> &mut Self {
        self.config.insert_urls = urls
            .iter()
            .filter(|u| !u.is_empty())
            .map(|u| u.to_string())
            .collect();
        self
    }

    /// Set insert URLs from pipe-separated string
    pub fn insert_urls_from_str(&mut self, urls: &str) -> &mut Self {
        self.config.insert_urls = urls.split('|').map(|s| s.trim().to_string()).collect();
        self
    }

    /// Set whether to prepend inserted nodes
    pub fn prepend_insert(&mut self, prepend: bool) -> &mut Self {
        self.config.prepend_insert = prepend;
        self
    }

    /// Set custom group name
    pub fn group_name(&mut self, name: Option<String>) -> &mut Self {
        self.config.group_name = name;
        self
    }

    /// Set proxy groups
    pub fn proxy_groups(&mut self, groups: ProxyGroupConfigs) -> &mut Self {
        self.config.proxy_groups = groups;
        self
    }

    pub fn ruleset_configs(&mut self, configs: RulesetConfigs) -> &mut Self {
        self.config.ruleset_configs = configs;
        self
    }

    /// Add an include remark pattern
    pub fn add_include_remark(&mut self, pattern: &str) -> &mut Self {
        self.config.include_remarks.push(pattern.to_string());
        self
    }

    /// Set include remark patterns
    pub fn include_remarks(&mut self, patterns: Vec<String>) -> &mut Self {
        self.config.include_remarks = patterns;
        self
    }

    /// Add an exclude remark pattern
    pub fn add_exclude_remark(&mut self, pattern: &str) -> &mut Self {
        self.config.exclude_remarks.push(pattern.to_string());
        self
    }

    /// Set exclude remark patterns
    pub fn exclude_remarks(&mut self, patterns: Vec<String>) -> &mut Self {
        self.config.exclude_remarks = patterns;
        self
    }

    pub fn emoji_array(&mut self, patterns: Vec<RegexMatchConfig>) -> &mut Self {
        self.config.extra.emoji_array = patterns;
        self
    }

    pub fn rename_array(&mut self, patterns: Vec<RegexMatchConfig>) -> &mut Self {
        self.config.extra.rename_array = patterns;
        self
    }

    pub fn add_emoji(&mut self, add: bool) -> &mut Self {
        self.config.extra.add_emoji = add;
        self
    }

    pub fn remove_emoji(&mut self, remove: bool) -> &mut Self {
        self.config.extra.remove_emoji = remove;
        self
    }

    /// Set extra settings
    pub fn extra(&mut self, extra: ExtraSettings) -> &mut Self {
        self.config.extra = extra;
        self
    }

    /// Set whether to append proxy type to remarks
    pub fn append_proxy_type(&mut self, append: bool) -> &mut Self {
        self.config.extra.append_proxy_type = append;
        self
    }

    /// Set whether to enable TCP Fast Open
    pub fn tfo(&mut self, tfo: Option<bool>) -> &mut Self {
        self.config.extra.tfo = tfo;
        self
    }

    /// Set whether to enable UDP
    pub fn udp(&mut self, udp: Option<bool>) -> &mut Self {
        self.config.extra.udp = udp;
        self
    }

    /// Set whether to skip certificate verification
    pub fn skip_cert_verify(&mut self, skip: Option<bool>) -> &mut Self {
        self.config.extra.skip_cert_verify = skip;
        self
    }

    /// Set whether to enable TLS 1.3
    pub fn tls13(&mut self, tls13: Option<bool>) -> &mut Self {
        self.config.extra.tls13 = tls13;
        self
    }

    /// Set whether to sort nodes
    pub fn sort(&mut self, sort: bool) -> &mut Self {
        self.config.extra.sort_flag = sort;
        self
    }

    /// Set sort script
    pub fn sort_script(&mut self, script: String) -> &mut Self {
        self.config.extra.sort_script = script;
        self
    }

    /// Set whether to filter deprecated nodes
    pub fn filter_deprecated(&mut self, filter: bool) -> &mut Self {
        self.config.extra.filter_deprecated = filter;
        self
    }

    /// Set whether to use new field names in Clash
    pub fn clash_new_field_name(&mut self, new_field: bool) -> &mut Self {
        self.config.extra.clash_new_field_name = new_field;
        self
    }

    /// Set whether to enable Clash script
    pub fn clash_script(&mut self, enable: bool) -> &mut Self {
        self.config.extra.clash_script = enable;
        self
    }

    pub fn clash_classical_ruleset(&mut self, enable: bool) -> &mut Self {
        self.config.extra.clash_classical_ruleset = enable;
        self
    }

    /// Set whether to generate node list
    pub fn nodelist(&mut self, nodelist: bool) -> &mut Self {
        self.config.extra.nodelist = nodelist;
        self
    }

    /// Set whether to enable rule generator
    pub fn enable_rule_generator(&mut self, enable: bool) -> &mut Self {
        self.config.extra.enable_rule_generator = enable;
        self
    }

    /// Set whether to overwrite original rules
    pub fn overwrite_original_rules(&mut self, overwrite: bool) -> &mut Self {
        self.config.extra.overwrite_original_rules = overwrite;
        self
    }

    pub fn quanx_node_delivery(&mut self, mode: crate::models::QuanxNodeDelivery) -> &mut Self {
        self.config.extra.quanx_node_delivery = mode;
        self
    }

    pub(crate) fn quanx_excluded_proxy_groups(
        &mut self,
        exclusions: std::collections::HashSet<String>,
    ) -> &mut Self {
        self.config.extra.quanx_excluded_proxy_groups = exclusions;
        self
    }

    /// Set device ID
    pub fn device_id(&mut self, device_id: Option<String>) -> &mut Self {
        self.config.device_id = device_id;
        self
    }

    /// Set filename
    pub fn filename(&mut self, filename: Option<String>) -> &mut Self {
        self.config.filename = filename;
        self
    }

    /// Set update interval
    pub fn update_interval(&mut self, interval: u32) -> &mut Self {
        self.config.update_interval = interval;
        self
    }

    /// Set filter script
    pub fn filter_script(&mut self, script: Option<String>) -> &mut Self {
        self.config.filter_script = script;
        self
    }

    /// Set whether update is strict
    pub fn update_strict(&mut self, strict: bool) -> &mut Self {
        self.config.update_strict = strict;
        self
    }

    /// Set managed config prefix
    pub fn managed_config_prefix(&mut self, prefix: String) -> &mut Self {
        self.config.managed_config_prefix = prefix;
        self
    }

    /// Set upload path
    pub fn upload_path(&mut self, path: Option<String>) -> &mut Self {
        self.config.upload_path = path;
        self
    }

    /// Set whether to upload the result
    pub fn upload(&mut self, upload: bool) -> &mut Self {
        self.config.upload = upload;
        self
    }

    /// Set proxy for fetching subscriptions
    pub fn proxy(&mut self, proxy: Option<String>) -> &mut Self {
        self.config.proxy = proxy;
        self
    }

    /// Set authentication token
    pub fn token(&mut self, token: Option<String>) -> &mut Self {
        self.config.token = token;
        self
    }

    /// Set whether this request is authorized
    pub fn authorized(&mut self, authorized: bool) -> &mut Self {
        self.config.authorized = authorized;
        self
    }

    /// Set subscription information
    pub fn sub_info(&mut self, sub_info: Option<String>) -> &mut Self {
        self.config.sub_info = sub_info;
        self
    }
    /// rule bases updates
    pub fn rule_bases(&mut self, rule_bases: RuleBases) -> &mut Self {
        self.config.rule_bases = rule_bases;
        self
    }

    /// Set template arguments
    pub fn template_args(&mut self, template_args: TemplateArgs) -> &mut Self {
        self.config.template_args = Some(template_args);
        self
    }

    /// Set rule base for Clash
    pub fn clash_rule_base(&mut self, path: &str) -> &mut Self {
        self.config.rule_bases.clash_rule_base = path.to_string();
        self
    }

    /// Set rule base for Surge
    pub fn surge_rule_base(&mut self, path: &str) -> &mut Self {
        self.config.rule_bases.surge_rule_base = path.to_string();
        self
    }

    /// Set rule base for Surfboard
    pub fn surfboard_rule_base(&mut self, path: &str) -> &mut Self {
        self.config.rule_bases.surfboard_rule_base = path.to_string();
        self
    }

    /// Set rule base for Mellow
    pub fn mellow_rule_base(&mut self, path: &str) -> &mut Self {
        self.config.rule_bases.mellow_rule_base = path.to_string();
        self
    }

    /// Set rule base for Quantumult
    pub fn quan_rule_base(&mut self, path: &str) -> &mut Self {
        self.config.rule_bases.quan_rule_base = path.to_string();
        self
    }

    /// Set rule base for QuantumultX
    pub fn quanx_rule_base(&mut self, path: &str) -> &mut Self {
        self.config.rule_bases.quanx_rule_base = path.to_string();
        self
    }

    /// Set rule base for Loon
    pub fn loon_rule_base(&mut self, path: &str) -> &mut Self {
        self.config.rule_bases.loon_rule_base = path.to_string();
        self
    }

    /// Set rule base for SS Subscription
    pub fn sssub_rule_base(&mut self, path: &str) -> &mut Self {
        self.config.rule_bases.sssub_rule_base = path.to_string();
        self
    }

    /// Set rule base for SingBox
    pub fn singbox_rule_base(&mut self, path: &str) -> &mut Self {
        self.config.rule_bases.singbox_rule_base = path.to_string();
        self
    }

    /// Set request headers
    pub fn request_headers(&mut self, headers: HashMap<String, String>) -> &mut Self {
        self.config.request_headers = Some(headers);
        self
    }

    /// Set whether to append aggregated subscription user info
    pub fn append_info(&mut self, append: bool) -> &mut Self {
        self.config.append_info = append;
        self
    }

    /// Set number of leading main sources used for user info aggregation
    pub fn append_info_n(&mut self, n: Option<usize>) -> &mut Self {
        self.config.append_info_n = n;
        self
    }

    /// Build the final configuration
    pub fn build(self) -> Result<SubconverterConfig, String> {
        let config = self.config;

        // Basic validation
        if config.urls.is_empty() && config.insert_urls.is_empty() && config.managed_sources.is_empty() {
            return Err("No URLs provided".to_string());
        }

        Ok(config)
    }
}

/// Represents the status of the Gist upload operation
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "status", content = "url")]
pub enum UploadStatus {
    /// Upload was not attempted
    NotAttempted,
    /// Upload was successful, contains the Gist raw URL
    Success(String),
    /// Upload failed, contains the error message
    Failure(String),
}

/// Result of subscription conversion
#[derive(Debug, Clone)]
pub struct SubconverterResult {
    /// Converted content
    pub content: String,
    /// Response headers
    pub headers: HashMap<String, String>,
    /// Status of the Gist upload
    pub upload_status: UploadStatus,
    pub report: crate::models::extra_settings::ConversionReport,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum ConversionError {
    #[error("{0}")]
    Failed(String),
    #[error("source {position}: {reason}")]
    Source {
        group: SourceGroup,
        position: usize,
        reason: SourceParseError,
    },
    #[error("no nodes were found")]
    NoNodes,
    #[error("required rulesets unavailable")]
    Rulesets(HashMap<String, String>),
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum SourceGroup {
    Main,
    Insert,
}

impl SourceGroup {
    fn as_str(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Insert => "insert",
        }
    }
}

impl ConversionError {
    pub(crate) fn diagnostic(
        &self,
    ) -> Option<(
        &'static str,
        &'static str,
        Option<&'static str>,
        Option<usize>,
        Option<u16>,
    )> {
        match self {
            Self::Source {
                group,
                position,
                reason,
            } => {
                let (code, stage, upstream_status) = match reason {
                    SourceParseError::FetchFailed => ("SOURCE_FETCH_FAILED", "fetch", None),
                    SourceParseError::HttpStatus(status) => {
                        ("SOURCE_HTTP_ERROR", "fetch", Some(*status))
                    }
                    SourceParseError::InvalidSubscription => {
                        ("SOURCE_CONTENT_INVALID", "parse", None)
                    }
                    SourceParseError::EmptySubscription => ("SOURCE_EMPTY", "parse", None),
                    SourceParseError::LocalUnauthorized => ("SOURCE_UNAUTHORIZED", "load", None),
                    SourceParseError::LocalUnavailable | SourceParseError::EmbeddedUnavailable => {
                        ("SOURCE_UNAVAILABLE", "load", None)
                    }
                    SourceParseError::InvalidLocal | SourceParseError::InvalidEmbedded => {
                        ("SOURCE_CONTENT_INVALID", "parse", None)
                    }
                    SourceParseError::ScriptUnsupported => ("SOURCE_UNSUPPORTED", "parse", None),
                    SourceParseError::InvalidLink => ("INVALID_SOURCE_LINK", "parse", None),
                    SourceParseError::InvalidSourceRole => ("INVALID_SOURCE_ROLE", "parse", None),
                };
                Some((
                    code,
                    stage,
                    Some(group.as_str()),
                    Some(*position),
                    upstream_status,
                ))
            }
            Self::NoNodes => Some(("NO_NODES", "convert", None, None, None)),
            Self::Failed(_) | Self::Rulesets(_) => None,
        }
    }

    pub(crate) fn status_code(&self) -> u16 {
        match self {
            Self::Source {
                reason: SourceParseError::FetchFailed | SourceParseError::HttpStatus(_),
                ..
            } => 502,
            Self::Source { .. } | Self::NoNodes => 422,
            Self::Failed(_) => 500,
            Self::Rulesets(_) => 502,
        }
    }
}

impl From<String> for ConversionError {
    fn from(message: String) -> Self {
        Self::Failed(message)
    }
}

/// Options for parsing subscriptions
#[derive(Debug, Clone)]
pub struct ParseOptions {
    /// Remarks to include in parsing
    pub include_remarks: Vec<String>,

    /// Remarks to exclude from parsing
    pub exclude_remarks: Vec<String>,

    /// Whether the request is authorized
    pub authorized: bool,
    pub allow_empty_subscription: bool,
}

impl Default for ParseOptions {
    fn default() -> Self {
        Self {
            include_remarks: Vec::new(),
            exclude_remarks: Vec::new(),
            authorized: false,
            allow_empty_subscription: false,
        }
    }
}

/// Parse a subscription URL and return a vector of proxies
///
/// # Arguments
/// * `url` - The subscription URL to parse
/// * `options` - Options for parsing
///
/// # Returns
/// * `Ok(Vec<Proxy>)` - The parsed proxies
/// * `Err(SourceParseError)` - Safe reason if parsing fails
pub async fn parse_subscription(
    url: &str,
    options: ParseOptions,
    group_id: i32,
    request_headers: &Option<HashMap<String, String>>,
) -> Result<(Vec<Proxy>, Option<String>), SourceParseError> {
    parse_source(url, None, options, group_id, request_headers).await
}

async fn parse_source(
    input: &str,
    managed: Option<&ManagedSource>,
    options: ParseOptions,
    group_id: i32,
    request_headers: &Option<HashMap<String, String>>,
) -> Result<(Vec<Proxy>, Option<String>), SourceParseError> {
    // Create a new parse settings instance
    let mut parse_settings = ParseSettings::default();

    if let Some(headers) = request_headers {
        let mut i_request_headers = HashMap::new();
        for (key, value) in headers {
            if should_forward_request_header(key) {
                i_request_headers.insert(CaseInsensitiveString::new(&key), value.clone());
            }
        }
        if !i_request_headers.is_empty() {
            parse_settings.request_header = Some(i_request_headers);
        }
    }

    // Set options from the provided config
    if !options.include_remarks.is_empty() {
        parse_settings.include_remarks = Some(options.include_remarks.clone());
    }

    if !options.exclude_remarks.is_empty() {
        parse_settings.exclude_remarks = Some(options.exclude_remarks.clone());
    }

    parse_settings.authorized = options.authorized;
    parse_settings.allow_empty_subscription = options.allow_empty_subscription;

    // Create a vector to hold the nodes
    let mut nodes = Vec::new();

    if let Some(source) = managed {
        add_managed_nodes(source, &mut nodes, group_id, &mut parse_settings).await?;
    } else {
        add_nodes(input.to_owned(), &mut nodes, group_id, &mut parse_settings).await?;
    }

    Ok((nodes, parse_settings.sub_info))
}

fn should_forward_request_header(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    !matches!(
        lower.as_str(),
        // Compression negotiation is handled by the HTTP client itself.
        "accept-encoding"
            // Hop-by-hop headers must not be forwarded.
            | "connection"
            | "proxy-connection"
            | "transfer-encoding"
            | "te"
            | "trailer"
            | "upgrade"
            // Transport/framing headers should be generated by client.
            | "host"
            | "content-length"
            | "content-encoding"
    )
}

#[cfg(test)]
mod tests {
    use super::{should_forward_request_header, RuleBases};
    use crate::{ExternalSettings, SubconverterTarget};

    #[test]
    fn drops_hop_by_hop_and_encoding_headers() {
        assert!(!should_forward_request_header("Accept-Encoding"));
        assert!(!should_forward_request_header("connection"));
        assert!(!should_forward_request_header("Host"));
        assert!(!should_forward_request_header("Content-Length"));
    }

    #[test]
    fn keeps_application_headers() {
        assert!(should_forward_request_header("Authorization"));
        assert!(should_forward_request_header("X-Auth-Token"));
        assert!(should_forward_request_header("User-Agent"));
    }

    #[tokio::test]
    async fn invalid_external_local_base_preserves_global_base() {
        let mut bases = RuleBases {
            clash_rule_base: "embedded://base/base/clash.yaml".into(),
            ..Default::default()
        };
        let external = ExternalSettings {
            clash_rule_base: "embedded://base/base/missing-dns-template.yaml".into(),
            ..Default::default()
        };
        bases.apply_external_bases(&external, "base").await;
        assert_eq!(bases.clash_rule_base, "embedded://base/base/clash.yaml");

        // An invalid global base still reports the load error.
        bases.clash_rule_base = external.clash_rule_base;
        let err = bases
            .get_base_content(&SubconverterTarget::Clash, None)
            .await
            .unwrap_err();
        assert!(err.contains("missing-dns-template.yaml"), "{err}");
    }

    #[tokio::test]
    async fn external_bases_override_only_valid_scoped_resources_or_urls() {
        let scope = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let valid = scope.path().join("valid.conf");
        let out_of_scope = outside.path().join("outside.conf");
        std::fs::write(&valid, "[General]\n").unwrap();
        std::fs::write(&out_of_scope, "[General]\n").unwrap();
        let mut bases = RuleBases {
            clash_rule_base: "embedded://base/base/clash.yaml".into(),
            surge_rule_base: "global.conf".into(),
            ..Default::default()
        };
        let external = ExternalSettings {
            surge_rule_base: out_of_scope.display().to_string(),
            clash_rule_base: valid.display().to_string(),
            ..Default::default()
        };
        bases
            .apply_external_bases(&external, scope.path().to_str().unwrap())
            .await;
        assert_eq!(bases.surge_rule_base, "global.conf");
        assert_eq!(bases.clash_rule_base, valid.display().to_string());
        let external = ExternalSettings {
            surge_rule_base: "http://127.0.0.1:9/declared-but-unavailable.conf".into(),
            ..Default::default()
        };
        bases.apply_external_bases(&external, "base").await;
        assert_eq!(bases.surge_rule_base, external.surge_rule_base);
    }

    #[tokio::test]
    async fn omitted_base_remains_supported_and_embedded_base_renders_defaults() {
        let mut bases = RuleBases::default();
        bases
            .apply_external_bases(&ExternalSettings::default(), "base")
            .await;
        assert_eq!(
            bases
                .get_base_content(&SubconverterTarget::Clash, None)
                .await
                .unwrap(),
            ""
        );
        bases.clash_rule_base = "embedded://base/base/clash.yaml".into();
        let content = bases
            .get_base_content(&SubconverterTarget::Clash, None)
            .await
            .unwrap();
        assert!(content.contains("#Global"), "{content}");
        assert!(!content.contains("{{"));
    }

    #[tokio::test]
    async fn empty_and_invalid_templates_error_instead_of_returning_unrendered_content() {
        let temporary = tempfile::tempdir().unwrap();
        let path = temporary.path().join("dns-template.yaml");
        let bases = RuleBases {
            clash_rule_base: path.to_string_lossy().into_owned(),
            ..Default::default()
        };
        for content in [
            "",
            "{% invalid-template %}",
            "{% if false %}dns: {}{% endif %}",
        ] {
            std::fs::write(&path, content).unwrap();
            assert!(bases
                .get_base_content(&SubconverterTarget::Clash, None)
                .await
                .is_err());
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
struct SubInfoStats {
    upload: u64,
    download: u64,
    total: u64,
    expire: Option<i64>,
}

fn parse_sub_info_stats(raw: &str) -> Option<SubInfoStats> {
    let normalized = raw.replace(';', ",");
    let mut stats = SubInfoStats::default();
    let mut has_any = false;

    for part in normalized.split(',') {
        let item = part.trim();
        if item.is_empty() {
            continue;
        }
        let mut split = item.splitn(2, '=');
        let key = split.next().unwrap_or_default().trim().to_ascii_lowercase();
        let value = split.next().unwrap_or_default().trim();
        if value.is_empty() {
            continue;
        }
        match key.as_str() {
            "upload" => {
                if let Ok(v) = value.parse::<u64>() {
                    stats.upload = v;
                    has_any = true;
                }
            }
            "download" => {
                if let Ok(v) = value.parse::<u64>() {
                    stats.download = v;
                    has_any = true;
                }
            }
            "total" => {
                if let Ok(v) = value.parse::<u64>() {
                    stats.total = v;
                    has_any = true;
                }
            }
            "expire" => {
                if let Ok(v) = value.parse::<i64>() {
                    stats.expire = Some(v);
                    has_any = true;
                }
            }
            _ => {}
        }
    }

    if has_any {
        Some(stats)
    } else {
        None
    }
}

fn aggregate_sub_info(raw_infos: &[Option<String>], take_n: Option<usize>) -> Option<String> {
    let limit = take_n.unwrap_or(raw_infos.len()).min(raw_infos.len());
    if limit == 0 {
        return None;
    }

    let mut agg = SubInfoStats::default();
    let mut seen = false;

    for raw in raw_infos.iter().take(limit).flatten() {
        if let Some(parsed) = parse_sub_info_stats(raw) {
            agg.upload = agg.upload.saturating_add(parsed.upload);
            agg.download = agg.download.saturating_add(parsed.download);
            agg.total = agg.total.saturating_add(parsed.total);
            agg.expire = match (agg.expire, parsed.expire) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (None, Some(b)) => Some(b),
                (Some(a), None) => Some(a),
                (None, None) => None,
            };
            seen = true;
        }
    }

    if !seen {
        return None;
    }

    let mut out = vec![
        format!("upload={}", agg.upload),
        format!("download={}", agg.download),
        format!("total={}", agg.total),
    ];
    if let Some(expire) = agg.expire {
        out.push(format!("expire={expire}"));
    }
    Some(out.join("; "))
}

/// Process a subscription conversion request
pub async fn subconverter(config: SubconverterConfig) -> Result<SubconverterResult, String> {
    subconverter_with_quanx_mitm(config, None)
        .await
        .map_err(|error| error.to_string())
}

pub(crate) async fn subconverter_with_quanx_mitm(
    mut config: SubconverterConfig,
    mitm: Option<&QuanxMitm>,
) -> Result<SubconverterResult, ConversionError> {
    // The selected Target is the only source of the native serialization mode.
    let mut response_headers = HashMap::new();
    let mut nodes = Vec::new();
    let mut main_source_sub_infos: Vec<Option<String>> = Vec::new();
    let global = Arc::clone(&Settings::current());

    if let Err(position) = config.node_policy.validate_sources(&config.managed_sources) {
        return Err(ConversionError::Source {
            group: SourceGroup::Main,
            position,
            reason: SourceParseError::InvalidSourceRole,
        });
    }

    info!(
        "Processing subscription conversion request to {}",
        config.target.to_str()
    );

    // Parse subscription URLs
    let opts = ParseOptions {
        include_remarks: config.include_remarks.clone(),
        exclude_remarks: config.exclude_remarks.clone(),
        authorized: config.authorized,
        allow_empty_subscription: config.target == SubconverterTarget::QuantumultX,
    };

    // Parse insert URLs first if needed
    let mut insert_nodes = Vec::new();
    if !config.insert_urls.is_empty() {
        let mut group_id = -1;
        info!("Fetching node data from insert URLs");
        for (index, url) in config.insert_urls.iter().enumerate() {
            match parse_subscription(url, opts.clone(), group_id, &config.request_headers).await {
                Ok((mut parsed_nodes, _sub_info)) => {
                    info!("Found {} nodes from insert URL", parsed_nodes.len());
                    insert_nodes.append(&mut parsed_nodes);
                }
                Err(reason) => {
                    let failure = ConversionError::Source {
                        group: SourceGroup::Insert,
                        position: index + 1,
                        reason,
                    };
                    warn!("{failure}");
                    if !global.skip_failed_links {
                        return Err(failure);
                    }
                }
            }
            group_id += 1;
        }
    }

    let mut group_id = 0;
    // Parse main URLs
    info!("Fetching node data from main URLs");
    let inputs: Box<dyn Iterator<Item = (&str, Option<&ManagedSource>)> + Send> =
        if config.managed_sources.is_empty() {
            Box::new(config.urls.iter().map(|url| (url.as_str(), None)))
        } else {
            Box::new(config.managed_sources.iter().map(|source| (source.input.as_str(), Some(source))))
        };
    for (index, (input, managed)) in inputs.enumerate() {
        // The control plane can supply the identity of an unavailable source.
        // Its role has already been checked, so only node parsing is skipped.
        if managed.is_some_and(|source| {
            source.kind == SourceKind::Subscription
                && source.input.is_empty()
                && source.subscription.is_none()
        }) {
            continue;
        }
        match parse_source(input, managed, opts.clone(), group_id, &config.request_headers).await {
            Ok((mut parsed_nodes, sub_info)) => {
                info!("Found {} nodes from URL", parsed_nodes.len());
                if let Some(source) = managed {
                    config.extra.report.source_nodes.insert(source.id.clone(), parsed_nodes.len());
                }
                nodes.append(&mut parsed_nodes);
                main_source_sub_infos.push(sub_info);
            }
            Err(reason) => {
                let failure = ConversionError::Source {
                    group: SourceGroup::Main,
                    position: index + 1,
                    reason,
                };
                error!("{failure}");
                if !global.skip_failed_links {
                    return Err(failure);
                }
            }
        }
        group_id += 1;
    }

    // Exit if found nothing
    if nodes.is_empty() && insert_nodes.is_empty() {
        return Err(ConversionError::NoNodes);
    }

    // Merge insert nodes and main nodes
    if config.prepend_insert {
        // Prepend insert nodes
        info!(
            "Prepending {} insert nodes to {} main nodes",
            insert_nodes.len(),
            nodes.len()
        );
        let mut combined = insert_nodes;
        combined.append(&mut nodes);
        nodes = combined;
    } else {
        // Append insert nodes
        info!(
            "Appending {} insert nodes to {} main nodes",
            insert_nodes.len(),
            nodes.len()
        );
        nodes.append(&mut insert_nodes);
    }

    let before_policy = nodes.len();
    config.node_policy.apply(&mut nodes)?;
    if before_policy > nodes.len() {
        config.extra.report.skipped.insert("NODE_POLICY", before_policy - nodes.len());
    }

    // Apply group name if specified
    if let Some(group_name) = &config.group_name {
        info!("Setting group name to '{}'", group_name);
        for node in &mut nodes {
            node.group = group_name.clone();
        }
    }

    // Apply filter script if available
    if global.enable_filter && config.extra.authorized {
        if let Some(_script) = &config.filter_script {
            if !_script.is_empty() {
                info!("Applying filter script");
                if _script.starts_with("path:") {
                    let import_script = file_get_async(&_script[5..], None)
                        .await
                        .map_err(|e| e.to_string())?;
                    config
                        .extra
                        .eval_filter_function(&mut nodes, &import_script)
                        .map_err(|e| e.to_string())?;
                } else {
                    config
                        .extra
                        .eval_filter_function(&mut nodes, &_script)
                        .map_err(|e| e.to_string())?;
                }
                info!("Filter script applied successfully");
            }
        }
    }

    // Process nodes (rename, emoji, sort, etc.)
    let before_preprocess = nodes.len();
    preprocess_nodes(&mut nodes, &mut config.extra)
        .await
        .map_err(|e| e.to_string())?;
    if before_preprocess > nodes.len() {
        config.extra.report.skipped.insert("NODE_FILTER", before_preprocess - nodes.len());
    }
    if nodes.is_empty() {
        return Err(ConversionError::NoNodes);
    }
    crate::generator::config::group::deduplicate_node_names(
        &mut nodes, &config.proxy_groups, &config.node_policy.reserved_names,
    );

    if config.append_info {
        if let Some(sub_info) = aggregate_sub_info(&main_source_sub_infos, config.append_info_n) {
            response_headers.insert("Subscription-UserInfo".to_string(), sub_info);
        } else if let Some(sub_info) = &config.sub_info {
            response_headers.insert("Subscription-UserInfo".to_string(), sub_info.clone());
        }
    }

    if config.target == SubconverterTarget::QuantumultX {
        config.extra.quanx_resources = std::mem::take(&mut config.node_policy.quanx_resources);
        config.extra.quanx_resource_url = config.template_args.as_ref()
            .and_then(|args| args.node_list_url.clone());
    }
    let mut ruleset_content = Vec::new();
    if config.extra.enable_rule_generator && !config.target.is_simple() && !config.extra.nodelist {
        let delivery = if config.target.is_clash() {
            RulesetDelivery::Clash
        } else {
            match config.target {
                SubconverterTarget::QuantumultX => RulesetDelivery::Ini(IniDialect::QuantumultX),
                SubconverterTarget::Surge(version) => {
                    RulesetDelivery::Ini(IniDialect::Surge(version))
                }
                _ => RulesetDelivery::Inline,
            }
        };
        let ruleset_report =
            prepare_rulesets(&config.ruleset_configs, &mut ruleset_content, delivery).await;
        response_headers.insert(
            "x-sub-ruleset-total".to_string(),
            ruleset_report.total.to_string(),
        );
        response_headers.insert(
            "x-sub-ruleset-inline".to_string(),
            ruleset_report.inline.to_string(),
        );
        response_headers.insert(
            "x-sub-ruleset-fetch-ok".to_string(),
            ruleset_report.fetch_ok.to_string(),
        );
        response_headers.insert(
            "x-sub-ruleset-fetch-fail".to_string(),
            ruleset_report.fetch_fail.to_string(),
        );
        response_headers.insert(
            "x-sub-ruleset-forwarded".into(),
            ruleset_report.total.saturating_sub(
                ruleset_report.inline + ruleset_report.fetch_ok + ruleset_report.fetch_fail
            ).to_string(),
        );
        if ruleset_report.fetch_fail > 0 {
            let sample = ruleset_report
                .failed_urls
                .iter()
                .take(3)
                .map(|reference| {
                    url::Url::parse(reference)
                        .ok()
                        .and_then(|parsed| parsed.host_str().map(str::to_owned))
                        .unwrap_or_else(|| "local ruleset".to_string())
                })
                .collect::<Vec<String>>()
                .join("|");
            if !sample.is_empty() {
                response_headers.insert("x-sub-ruleset-fail-sample".to_string(), sample);
            }
            return Err(ConversionError::Rulesets(response_headers));
        }

        // Prepend proxy direct ruleset if enabled
        if global.prepend_proxy_direct_ruleset {
            prepend_proxy_direct_ruleset(&mut ruleset_content, &nodes);
        }
    }

    // Node-list mode does not load any base. Simple formats have no base path
    // except SSSub's optional JSON defaults.
    let base = if config.extra.nodelist {
        String::new()
    } else {
        config
            .rule_bases
            .get_base_content(&config.target, config.template_args.as_ref())
            .await?
    };

    // Generate output based on target
    let output_content = match &config.target {
        SubconverterTarget::Clash => {
            info!("Generate target: Clash");
            proxy_to_clash(
                &mut nodes,
                &base,
                &mut ruleset_content,
                &config.proxy_groups,
                false,
                &mut config.extra,
            )?
        }
        SubconverterTarget::ClashR => {
            info!("Generate target: ClashR");
            proxy_to_clash(
                &mut nodes,
                &base,
                &mut ruleset_content,
                &config.proxy_groups,
                true,
                &mut config.extra,
            )?
        }
        SubconverterTarget::Surge(version) => {
            info!("Generate target: Surge");
            proxy_to_surge(
                &mut nodes,
                &base,
                &mut ruleset_content,
                &config.proxy_groups,
                IniDialect::Surge(*version),
                &mut config.extra,
            )
            .await?
        }
        SubconverterTarget::Surfboard => {
            info!("Generate target: Surfboard");
            proxy_to_surge(
                &mut nodes,
                &base,
                &mut ruleset_content,
                &config.proxy_groups,
                IniDialect::Surfboard,
                &mut config.extra,
            )
            .await?
        }
        SubconverterTarget::Mellow => {
            info!("Generate target: Mellow");
            proxy_to_mellow(
                &mut nodes,
                &base,
                &mut ruleset_content,
                &config.proxy_groups,
                &mut config.extra,
            )
            .await?
        }
        SubconverterTarget::SSSub => {
            info!("Generate target: SS Subscription");
            proxy_to_ss_sub(&base, &mut nodes, &mut config.extra)
        }
        SubconverterTarget::SS => {
            info!("Generate target: SS");
            proxy_to_single(&mut nodes, ProxyUriTypes::SS, &mut config.extra)
        }
        SubconverterTarget::SSR => {
            info!("Generate target: SSR");
            proxy_to_single(
                &mut nodes,
                ProxyUriTypes::SSR | ProxyUriTypes::SS,
                &mut config.extra,
            )
        }
        SubconverterTarget::V2Ray => {
            info!("Generate target: V2Ray");
            proxy_to_single(&mut nodes, ProxyUriTypes::VMESS, &mut config.extra)
        }
        SubconverterTarget::Trojan => {
            info!("Generate target: Trojan");
            proxy_to_single(&mut nodes, ProxyUriTypes::TROJAN, &mut config.extra)
        }
        SubconverterTarget::Mixed => {
            info!("Generate target: Mixed");
            proxy_to_single(&mut nodes, ProxyUriTypes::MIXED, &mut config.extra)
        }
        SubconverterTarget::Quantumult => {
            info!("Generate target: Quantumult");
            proxy_to_quan(
                &mut nodes,
                &base,
                &mut ruleset_content,
                &config.proxy_groups,
                &mut config.extra,
            )
            .await?
        }
        SubconverterTarget::QuantumultX => {
            info!("Generate target: Quantumult X");
            proxy_to_quanx_with_mitm(
                &mut nodes,
                &base,
                &mut ruleset_content,
                &config.proxy_groups,
                &mut config.extra,
                mitm,
            )
            .await?
        }
        SubconverterTarget::Loon => {
            info!("Generate target: Loon");
            proxy_to_loon(
                &mut nodes,
                &base,
                &mut ruleset_content,
                &config.proxy_groups,
                &mut config.extra,
            )
            .await?
        }
        SubconverterTarget::SSD => {
            info!("Generate target: SSD");
            proxy_to_ssd(
                &mut nodes,
                &config.group_name.as_deref().unwrap_or(""),
                &config.sub_info.as_deref().unwrap_or(""),
                &mut config.extra,
            )
        }
        SubconverterTarget::SingBox => {
            info!("Generate target: SingBox");
            proxy_to_singbox(
                &mut nodes,
                &base,
                &mut ruleset_content,
                &config.proxy_groups,
                &mut config.extra,
            )?
        }
    };

    if output_content.trim().is_empty() {
        return Err(ConversionError::NoNodes);
    }
    let output_content = prepend_managed_config_header(&config, output_content);

    // Set filename header if provided
    if let Some(filename) = &config.filename {
        response_headers.insert(
            "Content-Disposition".to_string(),
            format!("attachment; filename=\"{}\"; filename*=utf-8''", filename),
        );
    }

    let mut upload_status: UploadStatus = UploadStatus::NotAttempted;

    // Upload result if needed
    if config.upload {
        // Determine arguments for upload_gist based on C++ logic
        let (gist_name, write_manage_url) = match &config.target {
            SubconverterTarget::Clash => ("clash".to_string(), false),
            SubconverterTarget::ClashR => ("clashr".to_string(), false),
            SubconverterTarget::Surge(ver) => {
                let name = format!("surge{}", ver);
                if config.extra.nodelist {
                    (format!("{}list", name), true)
                } else {
                    (name, true)
                }
            }
            SubconverterTarget::Surfboard => ("surfboard".to_string(), !config.extra.nodelist), /* Only true for config, not list */
            SubconverterTarget::Mellow => ("mellow".to_string(), !config.extra.nodelist), /* Only true for config, not list */
            SubconverterTarget::SSSub => ("sssub".to_string(), false),
            SubconverterTarget::SS => ("ss".to_string(), false),
            SubconverterTarget::SSR => ("ssr".to_string(), false),
            SubconverterTarget::V2Ray => ("v2ray".to_string(), false),
            SubconverterTarget::Trojan => ("trojan".to_string(), false),
            SubconverterTarget::Mixed => ("sub".to_string(), false), // Corresponds to "sub" in C++
            SubconverterTarget::Quantumult => ("quan".to_string(), false),
            SubconverterTarget::QuantumultX => ("quanx".to_string(), false),
            SubconverterTarget::Loon => ("loon".to_string(), false),
            SubconverterTarget::SSD => ("ssd".to_string(), false),
            SubconverterTarget::SingBox => ("singbox".to_string(), false),
        };

        // Use filename as path if provided, otherwise use the derived gist_name
        let gist_path = config.filename.clone().unwrap_or_else(|| gist_name.clone());

        info!(
            "Attempting to upload result to Gist: name='{}', path='{}', write_manage_url={}",
            gist_name, gist_path, write_manage_url
        );

        match crate::upload::gist::upload_gist(
            &gist_name,
            gist_path,
            output_content.clone(), // Clone content for upload
            write_manage_url,
        )
        .await
        {
            Ok(url) => {
                info!("Successfully uploaded result to Gist: {}", url);
                upload_status = UploadStatus::Success(url);
            }
            Err(e) => {
                warn!("Failed to upload result to Gist: {}", e);
                upload_status = UploadStatus::Failure(e);
            }
        }
    }

    info!("Conversion completed");
    response_headers.insert(
        "x-sub-groups".into(),
        config.extra.report.groups.len().to_string(),
    );
    if let Some(forwarded) = config.extra.report.forwarded_rulesets {
        response_headers.insert("x-sub-ruleset-forwarded".into(), forwarded.to_string());
    }
    if !config.managed_sources.is_empty() {
        let counts = config.managed_sources.iter().map(|source| {
            config.extra.report.source_nodes.get(&source.id)
                .map_or_else(|| "-".into(), usize::to_string)
        }).collect::<Vec<_>>().join(",");
        response_headers.insert("x-sub-source-counts".into(), counts);
    }
    Ok(SubconverterResult {
        report: config.extra.report,
        content: output_content,
        headers: response_headers,
        upload_status: upload_status,
    })
}

fn prepend_managed_config_header(config: &SubconverterConfig, content: String) -> String {
    if config.managed_config_prefix.is_empty() || !config.extra.enable_rule_generator {
        return content;
    }
    let target_params = match config.target {
        SubconverterTarget::Surge(version) => format!("target=surge&ver={version}"),
        SubconverterTarget::Surfboard => "target=surfboard".to_string(),
        _ => return content,
    };
    let managed_url = format!(
        "{}sub?{}&url={}",
        config.managed_config_prefix,
        target_params,
        config.urls.join("|")
    );
    format!(
        "#!MANAGED-CONFIG {} interval={} strict={}\n\n{}",
        managed_url, config.update_interval, config.update_strict, content
    )
}

/// Preprocess nodes before conversion
pub async fn preprocess_nodes(
    nodes: &mut Vec<Proxy>,
    extra: &mut ExtraSettings,
) -> Result<(), Box<dyn std::error::Error>> {
    // Call the implementation in utils/node_manip
    crate::utils::preprocess_nodes(nodes, extra).await
}

/// Prepend proxy direct ruleset to ruleset content
fn prepend_proxy_direct_ruleset(ruleset_content: &mut Vec<RulesetContent>, nodes: &[Proxy]) {
    use crate::models::ruleset::RulesetType;
    use crate::utils::network::{is_ipv4, is_ipv6};

    info!("Prepending proxy direct ruleset");

    // Create content for the ruleset
    for node in nodes {
        let mut content = String::new();
        if is_ipv6(&node.hostname) {
            content.push_str(&format!("IP-CIDR6,{}/128,no-resolve", node.hostname));
        } else if is_ipv4(&node.hostname) {
            content.push_str(&format!("IP-CIDR,{}/32,no-resolve", node.hostname));
        } else {
            content.push_str(&format!("DOMAIN,{}", node.hostname));
        }
        // Create the ruleset
        let mut ruleset = RulesetContent::new("", "DIRECT");
        ruleset.rule_type = RulesetType::Surge;
        ruleset.set_rule_content(&content);

        // Insert at the beginning
        ruleset_content.insert(0, ruleset);
    }
}

impl RuleBases {
    pub async fn select_external_base(
        &mut self,
        target: &SubconverterTarget,
        external: &crate::settings::external::ExternalSettings,
        base_path: &str,
    ) -> Result<(), &'static str> {
        let (path, selected) = match target {
            SubconverterTarget::Clash | SubconverterTarget::ClashR => {
                (&external.clash_rule_base, &mut self.clash_rule_base)
            }
            SubconverterTarget::Surge(_) => (&external.surge_rule_base, &mut self.surge_rule_base),
            SubconverterTarget::Surfboard => (&external.surfboard_rule_base, &mut self.surfboard_rule_base),
            SubconverterTarget::Mellow => (&external.mellow_rule_base, &mut self.mellow_rule_base),
            SubconverterTarget::Quantumult => (&external.quan_rule_base, &mut self.quan_rule_base),
            SubconverterTarget::QuantumultX => (&external.quanx_rule_base, &mut self.quanx_rule_base),
            SubconverterTarget::Loon => (&external.loon_rule_base, &mut self.loon_rule_base),
            SubconverterTarget::SSSub => (&external.sssub_rule_base, &mut self.sssub_rule_base),
            SubconverterTarget::SingBox => (&external.singbox_rule_base, &mut self.singbox_rule_base),
            _ => return Ok(()),
        };
        if !path.trim().is_empty() {
            if !resource_exists(path, Some(base_path)).await {
                return Err("Client base unavailable");
            }
            selected.clone_from(path);
        }
        Ok(())
    }

    /// Get base content for a specific target
    pub async fn get_base_content(
        &self,
        target: &SubconverterTarget,
        template_args: Option<&TemplateArgs>,
    ) -> Result<String, String> {
        let global = Arc::clone(&Settings::current());
        let proxy_config = parse_proxy(&global.proxy_config);

        // Get path based on target
        let path = match target {
            SubconverterTarget::Clash | SubconverterTarget::ClashR => &self.clash_rule_base,
            SubconverterTarget::Surge(_) => &self.surge_rule_base,
            SubconverterTarget::Surfboard => &self.surfboard_rule_base,
            SubconverterTarget::Mellow => &self.mellow_rule_base,
            SubconverterTarget::Quantumult => &self.quan_rule_base,
            SubconverterTarget::QuantumultX => &self.quanx_rule_base,
            SubconverterTarget::Loon => &self.loon_rule_base,
            SubconverterTarget::SSSub => &self.sssub_rule_base,
            SubconverterTarget::SingBox => &self.singbox_rule_base,
            _ => return Ok(String::new()),
        };

        // An omitted base permits generation from rules/groups alone.
        if path.trim().is_empty() {
            return Ok(String::new());
        }

        let options = ResourceLoadOptions {
            proxy: Some(&proxy_config),
            scope_base_path: None,
        };
        let content = load_text(path, &options).await.map_err(|err| {
            format!(
                "Failed to load {} rule base {}: {}",
                target.to_str(),
                path,
                err
            )
        })?;
        if content.trim().is_empty() {
            return Err(format!("{} rule base {} is empty", target.to_str(), path));
        }

        let mut default_args = TemplateArgs::default();
        default_args.request_params.target = Some(target.to_str().to_string());
        let rendered = crate::template::render_template(
            &content,
            template_args.unwrap_or(&default_args),
            &global.template_path,
        )
        .map_err(|err| format!("Failed to render rule base {}: {}", path, err))?;
        if rendered.trim().is_empty() {
            return Err(format!(
                "{} rule base {} rendered empty",
                target.to_str(),
                path
            ));
        }
        Ok(rendered)
    }

    /// Apply upstream's checkExternalBase rule: links or existing scoped
    /// resources override the global base; omitted/invalid paths leave it alone.
    pub async fn apply_external_bases(
        &mut self,
        ext_conf: &crate::settings::external::ExternalSettings,
        base_path: &str,
    ) {
        for (path, destination) in [
            (&ext_conf.clash_rule_base, &mut self.clash_rule_base),
            (&ext_conf.surge_rule_base, &mut self.surge_rule_base),
            (&ext_conf.surfboard_rule_base, &mut self.surfboard_rule_base),
            (&ext_conf.mellow_rule_base, &mut self.mellow_rule_base),
            (&ext_conf.quan_rule_base, &mut self.quan_rule_base),
            (&ext_conf.quanx_rule_base, &mut self.quanx_rule_base),
            (&ext_conf.loon_rule_base, &mut self.loon_rule_base),
            (&ext_conf.sssub_rule_base, &mut self.sssub_rule_base),
            (&ext_conf.singbox_rule_base, &mut self.singbox_rule_base),
        ] {
            if !path.is_empty() && resource_exists(path, Some(base_path)).await {
                *destination = path.to_string();
            }
        }
    }
}
