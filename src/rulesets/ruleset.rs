#[cfg(not(target_arch = "wasm32"))]
use futures::future::join_all;
use log::{debug, info, warn};

use crate::generator::ruleconvert::ruleset_to_ini::IniDialect;
use crate::models::ruleset::{split_ruleset_reference, RulesetContent, RulesetType};
use crate::models::RulesetConfig;
use crate::resources::{load_text, ResourceLoadOptions};
use crate::utils::http::{parse_proxy, ProxyConfig};
use crate::utils::memory_cache;
use crate::Settings;

fn safe_ruleset_reference(reference: &str) -> String {
    if let Ok(url) = url::Url::parse(reference) {
        if matches!(url.scheme(), "http" | "https") && url.host().is_some() {
            return url.origin().ascii_serialization();
        }
    }
    "local ruleset".to_owned()
}

#[derive(Clone, Copy)]
pub(crate) enum RulesetDelivery {
    Inline,
    Ini(IniDialect),
    Clash,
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
    debug!("Requesting ruleset");

    if cache_timeout > 0 {
        if let Some(content) = memory_cache::get_if_valid(url, cache_timeout) {
            debug!("Using cached ruleset");
            return Ok(content);
        }
    }

    let options = ResourceLoadOptions {
        proxy: Some(proxy),
        scope_base_path: None,
    };
    let content = load_text(url, &options)
        .await
        .map_err(|_| format!("Failed to load ruleset from {}", safe_ruleset_reference(url)))?;
    let payload = content.trim_start_matches('\u{feff}').trim_start();
    if payload.is_empty() || payload.starts_with('<') {
        return Err(format!("Invalid ruleset content from {}", safe_ruleset_reference(url)));
    }
    info!("Loaded ruleset from {}", safe_ruleset_reference(url));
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
    prepare_rulesets(
        ruleset_list,
        ruleset_content_array,
        RulesetDelivery::Inline,
    )
    .await
}

pub(crate) async fn prepare_rulesets(
    ruleset_list: &[RulesetConfig],
    ruleset_content_array: &mut Vec<RulesetContent>,
    delivery: RulesetDelivery,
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
        .map(|config| prepare_ruleset(config, delivery, &proxy, &settings));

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
            Err(_) => {
                warn!("Failed to prepare ruleset {}", report.fetch_fail + 1);
                report.fetch_fail += 1;
                report.failed_urls.push(safe_ruleset_reference(&config.url));
            }
        }
    }
    report
}

async fn prepare_ruleset(
    config: &RulesetConfig,
    delivery: RulesetDelivery,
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

    let can_forward = match delivery {
        RulesetDelivery::Inline => false,
        RulesetDelivery::Ini(dialect) => dialect.can_forward_ruleset(&ruleset),
        RulesetDelivery::Clash => {
            crate::resources::is_url_reference(&ruleset.rule_path)
                && matches!(
                    ruleset.rule_type,
                    RulesetType::Surge | RulesetType::ClashClassical
                )
        }
    };
    if can_forward {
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
    fn safe_ruleset_reference_removes_url_secrets() {
        let reference =
            "https://user@example.test/PATH_SECRET/rules.list?token=RULE_SENTINEL#section";

        assert_eq!(
            safe_ruleset_reference(reference),
            "https://example.test"
        );
    }

    #[tokio::test]
    async fn failed_ruleset_report_does_not_include_url_query() {
        let config = RulesetConfig {
            group: "Synthetic".into(),
            url: "http://127.0.0.1:1/rules.list?token=RULE_SENTINEL".into(),
            ..Default::default()
        };
        let mut content = Vec::new();

        let report = refresh_rulesets(&[config], &mut content).await;

        assert_eq!(report.fetch_fail, 1);
        assert_eq!(report.failed_urls, ["http://127.0.0.1:1"]);
        assert!(!report.failed_urls.join("\n").contains("RULE_SENTINEL"));
    }

    #[tokio::test]
    async fn refresh_preserves_input_order_and_shared_source_content() {
        use crate::generator::ruleconvert::ruleset_to_yaml::ruleset_to_yaml;

        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("domestic.list");
        std::fs::write(
            &path,
            "DOMAIN,download.microsoft.com\nDOMAIN,officecdn.microsoft.com\n",
        )
        .unwrap();
        let source = path.to_str().unwrap();
        let configs = vec![
            RulesetConfig {
                group: "Filtered".into(),
                url: source.into(),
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
        let mut base = serde_yaml::Value::Null;
        let rules = ruleset_to_yaml(&mut base, &content, true, "rules");
        let output = rules.join("\n");
        assert!(output.contains("DOMAIN,download.microsoft.com,Filtered"));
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
