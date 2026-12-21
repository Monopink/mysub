#[cfg(not(target_arch = "wasm32"))]
use futures::future::join_all;
use log::{debug, info, warn};

use crate::generator::ruleconvert::{convert_ruleset, ruleset_to_ini::IniDialect};
use crate::models::ruleset::{split_ruleset_reference, RulesetContent, RulesetType};
use crate::models::RulesetConfig;
use crate::resources::{load_text, ResourceLoadOptions};
use crate::utils::http::{parse_proxy, ProxyConfig};
use crate::utils::memory_cache;
use crate::Settings;

/// Filter a normalized copy; cached upstream content remains available to
/// profiles which do not opt into exclusions.
fn apply_rule_exclusions(
    content: String,
    rule_type: RulesetType,
    exclude_rules: &[String],
) -> (String, RulesetType) {
    if exclude_rules.is_empty() {
        return (content, rule_type);
    }
    let normalize = |line: &str| {
        line.split("//")
            .next()
            .unwrap_or("")
            .split(',')
            .map(str::trim)
            .collect::<Vec<_>>()
            .join(",")
    };
    let exclusions: std::collections::HashSet<_> =
        exclude_rules.iter().map(|rule| normalize(rule)).collect();
    let normalized = convert_ruleset(&content, rule_type);
    let filtered = normalized
        .lines()
        .filter(|line| !exclusions.contains(&normalize(line)))
        .collect::<Vec<_>>()
        .join("\n");
    (filtered, RulesetType::Surge)
}

#[derive(Debug, Default, Clone)]
pub struct RulesetRefreshReport {
    pub total: usize,
    pub inline: usize,
    pub fetch_ok: usize,
    pub fetch_fail: usize,
    pub failed_urls: Vec<String>,
}

/// Fetch ruleset content from file or URL with async operations
pub async fn fetch_ruleset(
    url: &str,
    proxy: &ProxyConfig,
    cache_timeout: u32,
    _async_fetch: bool,
) -> Result<String, String> {
    debug!("Requesting ruleset from: {}", url);

    if cache_timeout > 0 {
        if let Some(content) = memory_cache::get_if_valid(url, cache_timeout) {
            debug!("Using cached ruleset for URL: {}", url);
            return Ok(content);
        }
    }

    let options = ResourceLoadOptions {
        proxy: Some(proxy),
        scope_base_path: None,
    };
    let content = load_text(url, &options)
        .await
        .map_err(|error| format!("Failed to load ruleset {url}: {error}"))?;
    let payload = content.trim_start_matches('\u{feff}').trim_start();
    if payload.is_empty() || payload.starts_with('<') {
        return Err(format!("Invalid ruleset content for {url}"));
    }
    info!("Loaded ruleset from {}", url);
    if cache_timeout > 0 {
        if let Err(error) = memory_cache::store(url, &content) {
            warn!("Failed to store ruleset in cache: {}", error);
        }
    }
    Ok(content)
}

pub async fn refresh_rulesets(
    ruleset_list: &[RulesetConfig],
    ruleset_content_array: &mut Vec<RulesetContent>,
) -> RulesetRefreshReport {
    prepare_rulesets(ruleset_list, ruleset_content_array, None).await
}

pub(crate) async fn prepare_rulesets(
    ruleset_list: &[RulesetConfig],
    ruleset_content_array: &mut Vec<RulesetContent>,
    dialect: Option<IniDialect>,
) -> RulesetRefreshReport {
    ruleset_content_array.clear();
    let mut report = RulesetRefreshReport {
        total: ruleset_list.len(),
        ..RulesetRefreshReport::default()
    };
    let settings = Settings::current();
    let proxy = parse_proxy(&settings.proxy_ruleset);
    let pending = ruleset_list
        .iter()
        .map(|config| prepare_ruleset(config, dialect, &proxy, &settings));

    #[cfg(not(target_arch = "wasm32"))]
    let results = join_all(pending).await;
    #[cfg(target_arch = "wasm32")]
    let results = {
        let mut results = Vec::with_capacity(ruleset_list.len());
        for preparation in pending {
            results.push(preparation.await);
        }
        results
    };

    for (config, result) in ruleset_list.iter().zip(results) {
        match result {
            Ok(ruleset) => {
                if ruleset.rule_path.is_empty() {
                    report.inline += 1;
                } else if !ruleset.forward_to_client {
                    report.fetch_ok += 1;
                }
                ruleset_content_array.push(ruleset);
            }
            Err(error) => {
                warn!(
                    "Failed to prepare ruleset for group {:?}: {}",
                    config.group, error
                );
                report.fetch_fail += 1;
                report.failed_urls.push(config.url.clone());
            }
        }
    }
    report
}

async fn prepare_ruleset(
    config: &RulesetConfig,
    dialect: Option<IniDialect>,
    proxy: &ProxyConfig,
    settings: &Settings,
) -> Result<RulesetContent, String> {
    if config.url.starts_with("[]") {
        let mut ruleset = RulesetContent::new("", &config.group);
        ruleset.set_rule_content(&config.url);
        return Ok(ruleset);
    }

    let (path, rule_type) =
        split_ruleset_reference(&config.url).unwrap_or((&config.url, RulesetType::default()));
    let mut ruleset = RulesetContent::new(path, &config.group);
    ruleset.rule_path_typed = config.url.clone();
    ruleset.rule_type = rule_type;
    ruleset.update_interval = config.interval;
    ruleset.has_exclusions = !config.exclude_rules.is_empty();

    if dialect.is_some_and(|dialect| dialect.can_forward_ruleset(&ruleset)) {
        ruleset.forward_to_client = true;
        return Ok(ruleset);
    }

    let content = fetch_ruleset(
        path,
        proxy,
        settings.cache_ruleset,
        settings.async_fetch_ruleset,
    )
    .await?;
    let (content, rule_type) = apply_rule_exclusions(content, rule_type, &config.exclude_rules);
    ruleset.rule_type = rule_type;
    ruleset.set_rule_content(&content);
    Ok(ruleset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::http::parse_proxy;
    use std::time::Duration;

    // Create a test proxy
    fn create_test_proxy() -> ProxyConfig {
        parse_proxy("NONE")
    }

    #[test]
    fn exclusions_remove_only_exact_rules_after_source_conversion() {
        let rules = "DOMAIN-SUFFIX, akamaized.net // shared CDN\n\
                     DOMAIN,audio4-ak-spotify-com.akamaized.net\n\
                     DOMAIN-SUFFIX,spotify-com.akamaized.net\n\
                     DOMAIN,akamaized.net\n\
                     IP-CIDR,192.0.2.0/24,no-resolve\n";
        let exclusions = vec!["DOMAIN-SUFFIX,akamaized.net".into()];
        for (content, rule_type) in [
            (rules.to_string(), RulesetType::Surge),
            (
                format!(
                    "payload:\n{}",
                    rules
                        .lines()
                        .map(|line| format!("  - '{line}'\n"))
                        .collect::<String>()
                ),
                RulesetType::ClashClassical,
            ),
        ] {
            let (filtered, filtered_type) = apply_rule_exclusions(content, rule_type, &exclusions);
            assert_eq!(filtered_type, RulesetType::Surge);
            assert!(!filtered.contains("shared CDN"));
            for retained in rules.lines().skip(1) {
                assert!(filtered.contains(retained), "{retained}");
            }
        }

        let (filtered, _) = apply_rule_exclusions(
            "IP-CIDR,192.0.2.0/24\nIP-CIDR,192.0.2.0/24,no-resolve".into(),
            RulesetType::Surge,
            &["IP-CIDR,192.0.2.0/24".into()],
        );
        assert_eq!(filtered, "IP-CIDR,192.0.2.0/24,no-resolve");
    }

    #[tokio::test]
    async fn refresh_preserves_input_order_and_does_not_filter_shared_cache() {
        use crate::generator::ruleconvert::ruleset_to_yaml::{ruleset_to_yaml, YamlRuleDialect};

        let source = "embedded://base/rules/clash/domestic.list";
        let configs = vec![
            RulesetConfig {
                group: "Filtered".into(),
                url: source.into(),
                exclude_rules: vec!["DOMAIN,download.microsoft.com".into()],
                ..Default::default()
            },
            RulesetConfig {
                group: "Inline".into(),
                url: "[]DOMAIN,inline.example.com".into(),
                ..Default::default()
            },
            RulesetConfig {
                group: "Unfiltered".into(),
                url: source.into(),
                ..Default::default()
            },
            RulesetConfig {
                group: "Default".into(),
                url: "[]FINAL".into(),
                ..Default::default()
            },
        ];
        let mut content = Vec::new();
        let report = refresh_rulesets(&configs, &mut content).await;
        assert_eq!(report.fetch_ok, 2);
        assert_eq!(report.inline, 2);
        assert_eq!(report.fetch_fail, 0);
        let groups: Vec<_> = content
            .iter()
            .map(|ruleset| ruleset.group.as_str())
            .collect();
        assert_eq!(groups, ["Filtered", "Inline", "Unfiltered", "Default"]);
        assert!(content[0].has_exclusions);
        assert!(!content[2].has_exclusions);
        let rules = ruleset_to_yaml(
            &serde_yaml::Value::Null,
            &content,
            true,
            "rules",
            YamlRuleDialect::Clash,
        );
        let output = rules.join("\n");
        assert!(!output.contains("DOMAIN,download.microsoft.com,Filtered"));
        assert!(output.contains("DOMAIN,download.microsoft.com,Unfiltered"));
        assert!(output.contains("DOMAIN,officecdn.microsoft.com,Filtered"));
        assert_eq!(rules.last().unwrap(), "MATCH,Default");

        let raw = fetch_ruleset(source, &create_test_proxy(), 3600, false)
            .await
            .unwrap();
        assert!(raw.contains("DOMAIN,download.microsoft.com"));
    }

    #[test]
    fn test_fetch_ruleset_cache() {
        // Create a runtime for async tests
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        rt.block_on(async {
            // Setup test
            let test_url = "https://example.com/test_ruleset.conf";
            let proxy = &create_test_proxy();

            // Create a mock ruleset content
            let cache_content = "# Test ruleset\nRULE-SET,https://example.com/ruleset2.conf,DIRECT";

            // Store in memory cache
            memory_cache::store(test_url, cache_content).unwrap();

            // Test memory cache hit
            let result1 = fetch_ruleset(test_url, proxy, 3600, false).await;
            assert!(result1.is_ok());
            if let Ok(content) = result1 {
                assert_eq!(content, cache_content);
            }

            // Allow some time to pass
            std::thread::sleep(Duration::from_secs(1));

            // Modify the cache content
            let updated_content =
                "# Updated ruleset\nRULE-SET,https://example.com/ruleset3.conf,REJECT";
            memory_cache::store(test_url, updated_content).unwrap();

            // Test cache hit with updated content
            let result2 = fetch_ruleset(test_url, proxy, 3600, false).await;
            assert!(result2.is_ok());
            if let Ok(content) = result2 {
                assert_eq!(content, updated_content);
            }

            // Clean up
            memory_cache::remove(test_url);
        });
    }

    #[tokio::test]
    async fn fetch_ruleset_bypasses_cache_when_disabled() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("ruleset.list");
        let source = path.to_str().unwrap();
        let source_content = "DOMAIN,source.example\n";
        let cached_content = "DOMAIN,cached.example\n";
        std::fs::write(&path, source_content).unwrap();
        memory_cache::store(source, cached_content).unwrap();

        let result = fetch_ruleset(source, &create_test_proxy(), 0, false).await;
        let cached_after_fetch = memory_cache::get(source);
        memory_cache::remove(source);

        assert_eq!(result.unwrap(), source_content);
        assert_eq!(cached_after_fetch.as_deref(), Some(cached_content));
    }
}
