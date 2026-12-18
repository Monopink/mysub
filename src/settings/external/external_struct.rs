use serde_yaml;
use std::collections::{HashMap, HashSet};
use toml;

use crate::models::{ProxyGroupConfig, QuanxNodeDelivery, RegexMatchConfig, RulesetConfig};
use crate::settings::Settings;
use crate::template::{render_template, TemplateArgs};
use crate::utils::file::load_content_async;

use super::ini_external::IniExternalSettings;
use super::toml_external::TomlExternalSettings;
use super::yaml_external::YamlExternalSettings;

/// External configuration structure with flattened fields
#[derive(Debug, Clone, Default)]
pub struct ExternalSettings {
    // Rule bases
    pub clash_rule_base: String,
    pub surge_rule_base: String,
    pub shadowrocket_rule_base: String,
    pub surfboard_rule_base: String,
    pub mellow_rule_base: String,
    pub quan_rule_base: String,
    pub quanx_rule_base: String,
    pub quanx_node_delivery: QuanxNodeDelivery,
    pub loon_rule_base: String,
    pub sssub_rule_base: String,
    pub singbox_rule_base: String,

    // Rule generation options
    pub enable_rule_generator: Option<bool>,
    pub overwrite_original_rules: Option<bool>,

    // Emoji settings
    pub add_emoji: Option<bool>,
    pub remove_old_emoji: Option<bool>,
    pub emojis: Vec<RegexMatchConfig>,

    // Filtering
    pub include_remarks: Vec<String>,
    pub exclude_remarks: Vec<String>,
    // #[serde(default, deserialize_with = "deserialize_rulesets")]
    pub custom_rulesets: Vec<RulesetConfig>,
    pub custom_proxy_groups: Vec<ProxyGroupConfig>,
    pub excluded_proxy_groups: HashSet<String>,

    // Node operations
    pub rename_nodes: Vec<RegexMatchConfig>,

    // Template arguments
    pub tpl_args: Option<HashMap<String, String>>,
}

impl ExternalSettings {
    pub fn new() -> Self {
        Self::default()
    }

    /// Load and render an external configuration using the resolved request.
    pub async fn load_from_file(
        path: &str,
        args: &TemplateArgs,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let content = load_content_async(path).await?;
        Self::parse_content(&content, args).await
    }

    async fn parse_content(
        content: &str,
        args: &TemplateArgs,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        // Render before format detection and imports so only the selected
        // branch contributes settings or loads resources.
        let content = render_template(content, args, &Settings::current().template_path)
            .map_err(|error| format!("Failed to render external config: {error}"))?;

        // Try YAML format first
        if content.contains("custom:") {
            let mut yaml_settings: YamlExternalSettings = serde_yaml::from_str(&content)?;
            yaml_settings.process_imports().await?;
            // Convert to ExternalSettings
            let config = Self::from(yaml_settings);
            return Ok(config);
        }

        if toml::from_str::<toml::Value>(&content).is_ok() {
            let mut toml_settings: TomlExternalSettings = toml::from_str(&content)?;
            toml_settings.process_imports().await?;
            // Convert to ExternalSettings
            let config = Self::from(toml_settings);
            return Ok(config);
        }

        // Fall back to INI format
        let mut ini_settings = IniExternalSettings::new();
        match ini_settings.load_from_ini(&content) {
            Ok(_) => {
                // Process any imports
                ini_settings.process_imports().await?;
                // Convert to ExternalSettings
                let config = Self::from(ini_settings);
                return Ok(config);
            }
            Err(e) => Err(format!("Failed to parse external config as INI: {}", e).into()),
        }
    }

    /// Validate rulesets count
    pub fn validate_rulesets(&self) -> Result<(), Box<dyn std::error::Error>> {
        let settings = Settings::current();
        if settings.max_allowed_rulesets > 0
            && self.custom_rulesets.len() > settings.max_allowed_rulesets
        {
            return Err("Ruleset count in external config has exceeded limit.".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn target_branches_and_globals_work_in_all_external_formats() {
        let mut args = TemplateArgs::default();
        args.global_vars = [
            ("group".into(), "Office".into()),
            ("service".into(), "office.example".into()),
        ]
        .into();
        for content in [
            r#"
[custom]
{% if request.target == "shadowrocket" %}
ruleset=PROXY,[]DOMAIN,{{ global.service }}
{% else %}
custom_proxy_group={{ global.group }}`select`.*
ruleset={{ global.group }},[]DOMAIN,{{ global.service }}
{% endif %}
"#,
            r#"
custom:
{% if request.target == "shadowrocket" %}
  rulesets: ["PROXY,[]DOMAIN,{{ global.service }}"]
{% else %}
  proxy_groups: ["{{ global.group }}`select`.*"]
  rulesets: ["{{ global.group }},[]DOMAIN,{{ global.service }}"]
{% endif %}
"#,
            r#"
[custom]
{% if request.target == "shadowrocket" %}
custom_rulesets = [{ group = "PROXY", ruleset = "[]DOMAIN,{{ global.service }}" }]
{% else %}
custom_proxy_groups = [{ name = "{{ global.group }}", type = "select", rule = [".*"] }]
custom_rulesets = [{ group = "{{ global.group }}", ruleset = "[]DOMAIN,{{ global.service }}" }]
{% endif %}
"#,
        ] {
            for target in ["shadowrocket", "clash"] {
                args.request_params.target = Some(target.into());
                let settings = ExternalSettings::parse_content(content, &args)
                    .await
                    .unwrap();
                assert_eq!(settings.custom_rulesets.len(), 1);
                assert_eq!(settings.custom_rulesets[0].url, "[]DOMAIN,office.example");
                if target == "shadowrocket" {
                    assert_eq!(settings.custom_rulesets[0].group, "PROXY");
                    assert!(settings.custom_proxy_groups.is_empty());
                } else {
                    assert_eq!(settings.custom_rulesets[0].group, "Office");
                    assert_eq!(settings.custom_proxy_groups.len(), 1);
                    assert_eq!(settings.custom_proxy_groups[0].name, "Office");
                    assert_eq!(settings.custom_proxy_groups[0].proxies, [".*"]);
                }
            }
        }
    }

    #[tokio::test]
    async fn inactive_branches_do_not_affect_format_detection_or_imports() {
        let content = r#"
{% if request.target == "shadowrocket" %}
[custom]
ruleset=PROXY,[]FINAL
{% else %}
custom:
  proxy_groups: ["!!import:embedded://base/missing-template-test-groups.ini"]
{% endif %}
"#;
        let mut args = TemplateArgs::default();
        args.request_params.target = Some("shadowrocket".into());
        let settings = ExternalSettings::parse_content(content, &args)
            .await
            .unwrap();
        assert_eq!(settings.custom_rulesets[0].group, "PROXY");
        args.request_params.target = Some("clash".into());
        let error = ExternalSettings::parse_content(content, &args)
            .await
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("missing-template-test-groups.ini"),
            "{error}"
        );
    }

    #[tokio::test]
    async fn invalid_templates_are_not_parsed_as_unrendered_settings() {
        for content in [
            "[custom]\nruleset=PROXY,[]FINAL\n{% if true %}",
            "[custom]\nruleset=PROXY,[]FINAL\n{{ missing_function() }}",
        ] {
            let error = ExternalSettings::parse_content(content, &TemplateArgs::default())
                .await
                .unwrap_err();
            assert!(
                error
                    .to_string()
                    .contains("Failed to render external config"),
                "{error}"
            );
        }
    }
}
