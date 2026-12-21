#[cfg(not(target_arch = "wasm32"))]
use futures::future::{join_all, LocalBoxFuture};
use log::{debug, info, warn}; // Import for parallel execution

use crate::generator::ruleconvert::convert_ruleset;
use crate::models::ruleset::{get_ruleset_type_from_url, RulesetContent, RulesetType};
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

    // Check memory cache first if caching is enabled
    if cache_timeout > 0 {
        let cache_key = url;
        if let Some(content) = memory_cache::get_if_valid(cache_key, cache_timeout) {
            debug!("Using cached ruleset for URL: {}", url);
            return Ok(content);
        }
    }

    let options = ResourceLoadOptions {
        proxy: Some(proxy),
        scope_base_path: None,
    };
    match load_text(url, &options).await {
        Ok(content) => {
            let payload = content.trim_start_matches('\u{feff}').trim_start();
            if payload.is_empty() || payload.starts_with('<') {
                return Err(format!("Invalid ruleset content for {url}"));
            }
            info!("Loaded ruleset from {}", url);
            if cache_timeout > 0 {
                if let Err(e) = memory_cache::store(url, &content) {
                    warn!("Failed to store ruleset in cache: {}", e);
                }
            }
            Ok(content)
        }
        Err(err) => {
            // Keep a stable and easy-to-grep error prefix for operational debugging.
            Err(format!("Failed to load ruleset {}: {}", url, err))
        }
    }
}

/// Refresh rulesets based on configuration (Parallel version for non-WASM)
#[cfg(not(target_arch = "wasm32"))]
pub async fn refresh_rulesets(
    ruleset_list: &[RulesetConfig],
    ruleset_content_array: &mut Vec<RulesetContent>,
) -> RulesetRefreshReport {
    // Clear existing ruleset content
    ruleset_content_array.clear();
    let mut report = RulesetRefreshReport {
        total: ruleset_list.len(),
        ..RulesetRefreshReport::default()
    };

    // Get global settings
    let settings = Settings::current();
    let proxy = parse_proxy(&settings.proxy_ruleset);

    // Create a vector of boxed futures for parallel ruleset fetching
    let mut fetch_futures: Vec<LocalBoxFuture<'static, FetchResult>> = Vec::new();
    let mut ordered_rulesets = Vec::new();

    // Prepare futures for all rulesets (inline handled separately later)
    for (index, ruleset_config) in ruleset_list.iter().enumerate() {
        let rule_group = ruleset_config.group.clone();
        let rule_url = ruleset_config.url.clone();
        let interval = ruleset_config.interval;
        let exclude_rules = ruleset_config.exclude_rules.clone();

        // Handle inline rules directly
        if let Some(pos) = rule_url.find("[]") {
            info!(
                "Adding inline rule '{}' with group '{}'",
                &rule_url[pos + 2..],
                &rule_group
            );
            let mut ruleset = RulesetContent::new("", &rule_group);
            ruleset.set_rule_content(&rule_url[pos..]); // Use original url with "[]" prefix
            ordered_rulesets.push((index, ruleset));
            report.inline += 1;
            continue; // Skip fetching for inline rules
        }

        // Determine ruleset type from URL for fetchable rules
        if let Some(detected_type) = get_ruleset_type_from_url(&rule_url) {
            // Find prefix length and trim it from the URL
            for (prefix, prefix_type) in crate::models::ruleset::RULESET_TYPES.iter() {
                if rule_url.starts_with(prefix) && *prefix_type == detected_type {
                    let rule_url_without_prefix = rule_url[prefix.len()..].to_string();

                    info!(
                        "Preparing {} ruleset URL '{}' with group '{}'",
                        prefix, rule_url_without_prefix, rule_group
                    );

                    // Clone needed values for the future closure
                    let proxy_clone = proxy.clone();
                    let cache_ruleset = settings.cache_ruleset;
                    let async_fetch = settings.async_fetch_ruleset; // Note: async_fetch flag from settings might not be relevant anymore with parallel fetching
                    let fetch_url = rule_url_without_prefix.clone();
                    let original_url_clone = rule_url.clone(); // Clone original URL

                    // Create the future and box it
                    let future = async move {
                        let content =
                            fetch_ruleset(&fetch_url, &proxy_clone, cache_ruleset, async_fetch)
                                .await;

                        FetchResult {
                            index,
                            exclude_rules,
                            url: fetch_url,
                            group: rule_group,
                            original_url: original_url_clone, // Use cloned original URL
                            url_type: detected_type,
                            interval,
                            content: content.ok(), // Convert Result to Option
                        }
                    };

                    fetch_futures.push(Box::pin(future));
                    break; // Found matching prefix, move to next ruleset_config
                }
            }
        } else {
            // No special prefix, use default type
            info!(
                "Preparing default ruleset URL '{}' with group '{}'",
                rule_url, rule_group
            );

            // Clone needed values for the future closure
            let proxy_clone = proxy.clone();
            let cache_ruleset = settings.cache_ruleset;
            let async_fetch = settings.async_fetch_ruleset;
            let fetch_url = rule_url.clone();
            let original_url_clone = rule_url.clone();

            // Create the future and box it
            let future = async move {
                let content =
                    fetch_ruleset(&fetch_url, &proxy_clone, cache_ruleset, async_fetch).await;

                FetchResult {
                    index,
                    exclude_rules,
                    url: fetch_url, // Use fetch_url (which is same as original_url here)
                    group: rule_group,
                    original_url: original_url_clone,
                    url_type: RulesetType::default(),
                    interval,
                    content: content.ok(),
                }
            };

            fetch_futures.push(Box::pin(future));
        }
    }

    // Execute all fetch futures in parallel and wait for results
    let results = join_all(fetch_futures).await;

    // Process results
    for result in results {
        if let Some(content) = result.content {
            let (content, rule_type) =
                apply_rule_exclusions(content, result.url_type, &result.exclude_rules);
            // Set ruleset properties
            let mut ruleset = RulesetContent::new(&result.url, &result.group); // Use the fetched URL (without prefix)
            ruleset.rule_path_typed = result.original_url; // Store the original URL with type prefix
            ruleset.rule_type = rule_type;
            ruleset.has_exclusions = !result.exclude_rules.is_empty();
            ruleset.update_interval = result.interval;

            // Set rule content
            ruleset.set_rule_content(&content);
            ordered_rulesets.push((result.index, ruleset));
            report.fetch_ok += 1;
        } else {
            // Log error if fetching failed
            warn!(
                "Failed to fetch ruleset content for original URL: {}",
                result.original_url
            );
            report.fetch_fail += 1;
            report.failed_urls.push(result.original_url);
        }
    }
    ordered_rulesets.sort_by_key(|(index, _)| *index);
    ruleset_content_array.extend(ordered_rulesets.into_iter().map(|(_, ruleset)| ruleset));
    report
}

/// Refresh rulesets based on configuration (Sequential version for WASM)
#[cfg(target_arch = "wasm32")]
pub async fn refresh_rulesets(
    ruleset_list: &[RulesetConfig],
    ruleset_content_array: &mut Vec<RulesetContent>,
) -> RulesetRefreshReport {
    // Clear existing ruleset content
    ruleset_content_array.clear();
    let mut report = RulesetRefreshReport {
        total: ruleset_list.len(),
        ..RulesetRefreshReport::default()
    };

    // Get global settings
    let settings = Settings::current();
    let proxy = parse_proxy(&settings.proxy_ruleset);

    // Process rulesets sequentially
    for ruleset_config in ruleset_list {
        let rule_group = ruleset_config.group.clone();
        let rule_url = ruleset_config.url.clone();
        let interval = ruleset_config.interval;

        // Handle inline rules directly
        if let Some(pos) = rule_url.find("[]") {
            info!(
                "Adding inline rule '{}' with group '{}'",
                &rule_url[pos + 2..],
                &rule_group
            );
            let mut ruleset = RulesetContent::new("", &rule_group);
            ruleset.set_rule_content(&rule_url[pos..]);
            ruleset_content_array.push(ruleset);
            report.inline += 1;
            continue; // Move to next ruleset config
        }

        // Prepare fetch for non-inline rules
        let mut fetch_url = rule_url.clone();
        let mut detected_type = RulesetType::default();
        let original_url = rule_url.clone(); // Keep original URL for FetchResult

        if let Some(dtype) = get_ruleset_type_from_url(&rule_url) {
            detected_type = dtype;
            // Find prefix and trim URL
            for (prefix, prefix_type) in crate::models::ruleset::RULESET_TYPES.iter() {
                if rule_url.starts_with(prefix) && *prefix_type == detected_type {
                    fetch_url = rule_url[prefix.len()..].to_string();
                    info!(
                        "Preparing {} ruleset URL '{}' with group '{}' (Sequential)",
                        prefix, fetch_url, rule_group
                    );
                    break;
                }
            }
        } else {
            info!(
                "Preparing default ruleset URL '{}' with group '{}' (Sequential)",
                fetch_url, rule_group
            );
        }

        // Fetch the ruleset content sequentially
        let proxy_clone = proxy.clone();
        let cache_ruleset = settings.cache_ruleset;
        let async_fetch = settings.async_fetch_ruleset; // This flag might be less relevant now, but kept for consistency

        let content_result =
            fetch_ruleset(&fetch_url, &proxy_clone, cache_ruleset, async_fetch).await;

        // Process the result
        match content_result {
            Ok(content) => {
                let (content, rule_type) =
                    apply_rule_exclusions(content, detected_type, &ruleset_config.exclude_rules);
                let mut ruleset = RulesetContent::new(&fetch_url, &rule_group); // Use fetched URL
                ruleset.rule_path_typed = original_url; // Store original URL
                ruleset.rule_type = rule_type;
                ruleset.has_exclusions = !ruleset_config.exclude_rules.is_empty();
                ruleset.update_interval = interval;
                ruleset.set_rule_content(&content);
                ruleset_content_array.push(ruleset);
                report.fetch_ok += 1;
            }
            Err(e) => {
                // Log error if fetching failed
                warn!(
                    "Failed to fetch ruleset content for original URL: {} - Error: {}",
                    original_url, e
                );
                report.fetch_fail += 1;
                report.failed_urls.push(original_url);
            }
        }
    }
    report
}

/// Helper struct to store fetch results and metadata
#[cfg(not(target_arch = "wasm32"))]
struct FetchResult {
    index: usize,
    exclude_rules: Vec<String>,
    url: String,
    group: String,
    original_url: String,
    url_type: RulesetType,
    interval: u32,
    content: Option<String>,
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

    #[test]
    fn test_fetch_ruleset_cache_expiration() {
        // Create a runtime for async tests
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        rt.block_on(async {
            // This test simulates cache expiration
            let test_url = "https://example.com/expiring_ruleset.conf";
            let proxy = &create_test_proxy();

            // Create a memory cache entry with expired content
            let cache_content =
                "# Expiring ruleset\nRULE-SET,https://example.com/expired.conf,DIRECT";
            memory_cache::store(test_url, cache_content).unwrap();

            // Force cache expiration by using zero cache_timeout
            let result_no_cache = fetch_ruleset(test_url, proxy, 0, false).await;

            // This will fail since we can't actually make HTTP requests in tests
            assert!(result_no_cache.is_err());
            assert!(result_no_cache
                .unwrap_err()
                .contains("Failed to load ruleset"));

            // Clean up
            memory_cache::remove(test_url);
        });
    }
}
