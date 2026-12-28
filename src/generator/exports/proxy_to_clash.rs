use crate::generator::config::group::resolve_proxy_groups;
use crate::generator::config::remark::process_remark;
use crate::generator::ruleconvert::ruleset_to_yaml::ruleset_to_yaml;
use crate::generator::yaml::clash::clash_output::ClashProxyOutput;
use crate::generator::yaml::proxy_group_output::ClashProxyGroup;
use crate::models::{ExtraSettings, Proxy, ProxyGroupConfigs, ProxyType, RulesetContent};
use serde_yaml::{self, Mapping, Sequence, Value as YamlValue};
use std::collections::HashSet;

use super::clash_dns::{dns_guard_enabled, validate_dns};

// Lists of supported protocols and encryption methods for filtering in ClashR
lazy_static::lazy_static! {
    static ref CLASH_SSR_CIPHERS: HashSet<&'static str> = {
        let mut ciphers = HashSet::new();
        ciphers.insert("aes-128-cfb");
        ciphers.insert("aes-192-cfb");
        ciphers.insert("aes-256-cfb");
        ciphers.insert("aes-128-ctr");
        ciphers.insert("aes-192-ctr");
        ciphers.insert("aes-256-ctr");
        ciphers.insert("aes-128-ofb");
        ciphers.insert("aes-192-ofb");
        ciphers.insert("aes-256-ofb");
        ciphers.insert("des-cfb");
        ciphers.insert("bf-cfb");
        ciphers.insert("cast5-cfb");
        ciphers.insert("rc4-md5");
        ciphers.insert("chacha20");
        ciphers.insert("chacha20-ietf");
        ciphers.insert("salsa20");
        ciphers.insert("camellia-128-cfb");
        ciphers.insert("camellia-192-cfb");
        ciphers.insert("camellia-256-cfb");
        ciphers.insert("idea-cfb");
        ciphers.insert("rc2-cfb");
        ciphers.insert("seed-cfb");
        ciphers
    };

    static ref CLASHR_PROTOCOLS: HashSet<&'static str> = {
        let mut protocols = HashSet::new();
        protocols.insert("origin");
        protocols.insert("auth_sha1_v4");
        protocols.insert("auth_aes128_md5");
        protocols.insert("auth_aes128_sha1");
        protocols.insert("auth_chain_a");
        protocols.insert("auth_chain_b");
        protocols
    };

    static ref CLASHR_OBFS: HashSet<&'static str> = {
        let mut obfs = HashSet::new();
        obfs.insert("plain");
        obfs.insert("http_simple");
        obfs.insert("http_post");
        obfs.insert("random_head");
        obfs.insert("tls1.2_ticket_auth");
        obfs.insert("tls1.2_ticket_fastauth");
        obfs
    };
}

/// Convert proxies to Clash format
///
/// This function converts a list of proxies to the Clash configuration format,
/// using a base configuration as a template and applying rules from ruleset_content_array.
///
/// # Arguments
/// * `nodes` - List of proxy nodes to convert
/// * `base_conf` - Base Clash configuration as a string
/// * `ruleset_content_array` - Array of ruleset contents to apply
/// * `extra_proxy_group` - Extra proxy group configurations
/// * `clash_r` - Whether to use ClashR format
/// * `ext` - Extra settings for conversion
pub fn proxy_to_clash(
    nodes: &mut Vec<Proxy>,
    base_conf: &str,
    ruleset_content_array: &mut Vec<RulesetContent>,
    extra_proxy_group: &ProxyGroupConfigs,
    clash_r: bool,
    ext: &mut ExtraSettings,
) -> Result<String, String> {
    // Parse the base configuration
    let mut yaml_node: YamlValue = serde_yaml::from_str(base_conf)
        .map_err(|err| format!("Failed to parse Clash rule base: {}", err))?;

    if yaml_node.is_null() {
        yaml_node = YamlValue::Mapping(Mapping::new());
    }
    if !yaml_node.is_mapping() {
        return Err("Clash rule base must be a YAML mapping".into());
    }

    // Apply conversion to the YAML node
    proxy_to_clash_yaml(
        nodes,
        &mut yaml_node,
        ruleset_content_array,
        extra_proxy_group,
        clash_r,
        ext,
    )?;

    // If nodelist mode is enabled, just return the YAML node
    if ext.nodelist {
        return serde_yaml::to_string(&yaml_node).map_err(|err| err.to_string());
    }
    validate_dns(&mut yaml_node, ext.clash_new_field_name, ext.native_proxy)?;

    // Handle rule generation if enabled
    if !ext.enable_rule_generator {
        return serde_yaml::to_string(&yaml_node).map_err(|err| err.to_string());
    }

    // Handle managed config and clash script
    if !ext.managed_config_prefix.is_empty() || ext.clash_script {
        // Set mode if it exists
        if yaml_node.get("mode").is_some() {
            if let Some(ref mut map) = yaml_node.as_mapping_mut() {
                map.insert(
                    YamlValue::String("mode".to_string()),
                    YamlValue::String(
                        if ext.clash_script {
                            if ext.clash_new_field_name {
                                "script"
                            } else {
                                "Script"
                            }
                        } else {
                            if ext.clash_new_field_name {
                                "rule"
                            } else {
                                "Rule"
                            }
                        }
                        .to_string(),
                    ),
                );
            }
        }

        // TODO: Implement renderClashScript
        // For now, just return the YAML
        return serde_yaml::to_string(&yaml_node).map_err(|err| err.to_string());
    }

    // Generate rules and return combined output
    let field = if ext.clash_new_field_name {
        "rules"
    } else {
        "Rule"
    };
    let rules = ruleset_to_yaml(
        &mut yaml_node,
        ruleset_content_array,
        ext.overwrite_original_rules,
        field,
    );
    yaml_node[field] = serde_yaml::to_value(rules).map_err(|err| err.to_string())?;
    serde_yaml::to_string(&yaml_node).map_err(|err| err.to_string())
}

/// Convert proxies to Clash format with YAML node
///
/// This function modifies a YAML node in place to add Clash configuration
/// for the provided proxy nodes.
///
/// # Arguments
/// * `nodes` - List of proxy nodes to convert
/// * `yaml_node` - YAML node to modify
/// * `ruleset_content_array` - Array of ruleset contents to apply
/// * `extra_proxy_group` - Extra proxy group configurations
/// * `clash_r` - Whether to use ClashR format
/// * `ext` - Extra settings for conversion
pub fn proxy_to_clash_yaml(
    nodes: &mut Vec<Proxy>,
    yaml_node: &mut serde_yaml::Value,
    ruleset_content_array: &[RulesetContent],
    extra_proxy_group: &ProxyGroupConfigs,
    clash_r: bool,
    ext: &mut ExtraSettings,
) -> Result<(), String> {
    let dns_guard = dns_guard_enabled(yaml_node);
    // Style settings - in C++ this is used to set serialization style but in Rust we have less control
    // over the serialization format. We keep them for compatibility but their actual effect may differ.
    let _proxy_block = ext.clash_proxies_style == "block";
    let _proxy_compact = ext.clash_proxies_style == "compact";
    let _group_block = ext.clash_proxy_groups_style == "block";
    let _group_compact = ext.clash_proxy_groups_style == "compact";

    // Create JSON structure for the proxies
    let mut proxies_json = Vec::new();
    let mut remarks_list = Vec::new();
    let mut exported = Vec::new();

    // Process each node
    for node in nodes.iter_mut() {
        // Create a local copy of the node for processing
        let mut remark = node.remark.clone();

        // Add proxy type prefix if enabled
        if ext.append_proxy_type {
            remark = format!("[{}] {}", node.proxy_type.to_string(), remark);
        }

        // Process remark with optional remarks list
        process_remark(&mut remark, &remarks_list, false);
        // Check if this proxy type should be skipped
        let should_skip = match node.proxy_type {
            // Skip Snell v4+ if exists - exactly matching C++ behavior
            ProxyType::Snell if node.snell_version >= 4 => true,

            // Skip if not using ClashR or if using deprecated features with ShadowsocksR
            ProxyType::ShadowsocksR if !clash_r && ext.filter_deprecated => true,

            // Skip chacha20 encryption if filter_deprecated is enabled
            ProxyType::Shadowsocks
                if ext.filter_deprecated && node.encrypt_method.as_deref() == Some("chacha20") =>
            {
                true
            }

            // Skip ShadowsocksR with deprecated features if filter_deprecated is enabled
            ProxyType::ShadowsocksR if ext.filter_deprecated => {
                let encrypt_method = node.encrypt_method.as_deref().unwrap_or("");
                let protocol = node.protocol.as_deref().unwrap_or("");
                let obfs = node.obfs.as_deref().unwrap_or("");

                !CLASH_SSR_CIPHERS.contains(encrypt_method)
                    || !CLASHR_PROTOCOLS.contains(protocol)
                    || !CLASHR_OBFS.contains(obfs)
            }

            // Skip unsupported proxy types
            ProxyType::Unknown => true,

            // Process all other types
            _ => false,
        };

        if should_skip {
            ext.skip_unsupported("UNSUPPORTED_PROTOCOL")?;
            continue;
        }
        remarks_list.push(remark.clone());
        ext.report.record_export(node);

        // 创建代理副本，并应用所有必要的属性设置
        let proxy_copy = node.clone().set_remark(remark).apply_default_values(
            ext.udp,
            ext.tfo,
            ext.skip_cert_verify,
        );
        let mut proxy_copy = proxy_copy;
        proxy_copy.allow_insecure = ext.skip_cert_verify.or(proxy_copy.allow_insecure);

        // 使用 From trait 自动转换为 ClashProxyOutput
        if !ext.nodelist && !extra_proxy_group.is_empty() {
            exported.push(proxy_copy.clone());
        }
        let clash_proxy = ClashProxyOutput::from(proxy_copy);

        // 添加到代理列表
        proxies_json.push(clash_proxy);
    }

    if proxies_json.is_empty() {
        return Err("No supported Clash nodes".into());
    }
    if ext.nodelist {
        let mut provider = YamlValue::Mapping(Mapping::new());
        provider["proxies"] =
            serde_yaml::to_value(&proxies_json).unwrap_or(YamlValue::Sequence(Vec::new()));
        *yaml_node = provider;
        return Ok(());
    }

    // Update the YAML node with proxies
    if let Some(ref mut map) = yaml_node.as_mapping_mut() {
        // Convert JSON proxies array to YAML
        let proxies_yaml_value =
            serde_yaml::to_value(&proxies_json).unwrap_or(YamlValue::Sequence(Vec::new()));
        if ext.clash_new_field_name {
            map.insert(YamlValue::String("proxies".to_string()), proxies_yaml_value);
        } else {
            map.insert(YamlValue::String("Proxy".to_string()), proxies_yaml_value);
        }
    }

    // Add proxy groups if present
    let extra_proxy_group = resolve_proxy_groups(
        extra_proxy_group,
        &exported,
        ruleset_content_array,
        true,
        ext,
    )?;
    if !extra_proxy_group.is_empty() {
        // Get existing proxy groups if any
        let mut original_groups = if ext.clash_new_field_name {
            match yaml_node.get("proxy-groups") {
                Some(YamlValue::Sequence(seq)) => seq.clone(),
                _ => Sequence::new(),
            }
        } else {
            match yaml_node.get("Proxy Group") {
                Some(YamlValue::Sequence(seq)) => seq.clone(),
                _ => Sequence::new(),
            }
        };

        // Merge with existing groups
        for (config, mut members) in extra_proxy_group {
            if members.is_empty() && config.using_provider.is_empty() {
                members.push(if dns_guard { "REJECT" } else { "DIRECT" }.to_string());
            }
            let mut group = ClashProxyGroup::from(config);
            group.proxies = members;
            let Ok(mut group_yaml) = serde_yaml::to_value(&group) else {
                continue;
            };
            let original = original_groups.iter_mut().find(|original| {
                original.get("name").and_then(YamlValue::as_str) == Some(group.name.as_str())
            });
            if let Some(original) = original {
                if group.icon.is_none() {
                    if let Some(icon) = original.get("icon") {
                        group_yaml["icon"] = icon.clone();
                    }
                }
                *original = group_yaml;
            } else {
                original_groups.push(group_yaml);
            }
        }

        // Update the YAML node with proxy groups
        if let Some(ref mut map) = yaml_node.as_mapping_mut() {
            if ext.clash_new_field_name {
                map.insert(
                    YamlValue::String("proxy-groups".to_string()),
                    YamlValue::Sequence(original_groups),
                );
            } else {
                map.insert(
                    YamlValue::String("Proxy Group".to_string()),
                    YamlValue::Sequence(original_groups),
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ProxyGroupConfig, ProxyGroupType};
    use crate::template::{render_template, TemplateArgs};

    fn node() -> Proxy {
        Proxy {
            remark: "香港 01".into(),
            hostname: "node.example.com".into(),
            port: 443,
            proxy_type: ProxyType::Shadowsocks,
            encrypt_method: Some("aes-128-gcm".into()),
            password: Some("test-password".into()),
            ..Default::default()
        }
    }

    fn group(name: &str, rules: &[&str]) -> ProxyGroupConfig {
        let mut group = ProxyGroupConfig::new(name.into(), ProxyGroupType::Select);
        group.proxies = rules.iter().map(|rule| rule.to_string()).collect();
        group
    }

    fn convert(
        base: &str,
        mut nodes: Vec<Proxy>,
        groups: ProxyGroupConfigs,
    ) -> Result<YamlValue, String> {
        let mut extra = ExtraSettings::default();
        extra.enable_rule_generator = false;
        let output = proxy_to_clash(
            &mut nodes,
            base,
            &mut Vec::new(),
            &groups,
            false,
            &mut extra,
        )?;
        serde_yaml::from_str(&output).map_err(|err| err.to_string())
    }

    static DNS_GUARD_BASE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        let mut args = TemplateArgs::default();
        args.local_vars
            .insert("dns_proxy_group".into(), "Manual".into());
        render_template(include_str!("../../../base/base/clash.yaml"), &args, "").unwrap()
    });

    #[test]
    fn optional_groups_use_only_nodes_exported_for_the_target() {
        let mut skipped = node();
        skipped.remark = "Regional node".into();
        skipped.proxy_type = ProxyType::Unknown;
        let mut optional = group("Regional", &["^Regional"]);
        optional.omit_if_empty = true;
        let output = convert(
            "{}",
            vec![skipped, node()],
            vec![group("Select", &["[]Regional", ".+"]), optional],
        )
        .unwrap();
        assert_eq!(output["proxies"].as_sequence().unwrap().len(), 1);
        let groups = output["proxy-groups"].as_sequence().unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0]["proxies"], serde_yaml::to_value(["香港 01"]).unwrap());
    }

    #[test]
    fn dns_guard_rejects_missing_or_empty_outbounds() {
        let err =
            convert(&DNS_GUARD_BASE, vec![node()], vec![group("Wrong", &[".*"])]).unwrap_err();
        assert!(err.contains("missing proxy or group 'Manual'"), "{err}");

        let err = convert(
            &DNS_GUARD_BASE,
            vec![node()],
            vec![group("Manual", &["does-not-match"])],
        )
        .unwrap_err();
        assert!(err.contains("has no proxy nodes"), "{err}");
    }

    #[test]
    fn dns_guard_checks_nested_groups_and_rejects_cycles() {
        let err = convert(
            &DNS_GUARD_BASE,
            vec![node()],
            vec![group("Manual", &[".*", "[]Missing"])],
        )
        .unwrap_err();
        assert!(err.contains("missing proxy or group 'Missing'"), "{err}");
        let policy = format!(
            "{}\n  nameserver-policy:\n    example.com: 'https://1.1.1.1/dns-query#Missing'",
            DNS_GUARD_BASE.trim_end()
        );
        let err = convert(&policy, vec![node()], vec![group("Manual", &[".*"])]).unwrap_err();
        assert!(err.contains("missing proxy or group 'Missing'"), "{err}");

        let err = convert(
            &DNS_GUARD_BASE,
            vec![node()],
            vec![
                group("Manual", &["[]Nested"]),
                group("Nested", &["[]Manual"]),
            ],
        )
        .unwrap_err();
        assert!(err.contains("group cycle"), "{err}");
    }

    #[test]
    fn dns_guard_uses_reject_for_empty_branches_and_keeps_explicit_direct() {
        let output = convert(
            &DNS_GUARD_BASE,
            vec![node()],
            vec![
                group("Manual", &["[]Empty", "[]Available", "[]DIRECT"]),
                group("Empty", &["does-not-match"]),
                group("Available", &[".*"]),
            ],
        )
        .unwrap();
        assert!(output.get("x-subconverter").is_none());
        assert_eq!(output["proxy-groups"][1]["proxies"][0], "REJECT");
        assert_eq!(output["proxy-groups"][0]["proxies"][2], "DIRECT");
    }

    #[test]
    fn dns_guard_rejects_plaintext_and_system_fallbacks() {
        for replacement in [
            "fallback: [8.8.8.8]",
            "fallback: [system]",
            "fallback: ['https://1.1.1.1/dns-query']",
            "fallback: ['https://1.1.1.1/dns-query#DIRECT']",
        ] {
            let base = DNS_GUARD_BASE.replace("fallback: []", replacement);
            assert!(convert(&base, vec![node()], vec![group("Manual", &[".*"])]).is_err());
        }
        for base in [
            DNS_GUARD_BASE.replace("dns-guard: true", "dns-guard: 'true'"),
            DNS_GUARD_BASE.replace("enable: true", "enable: false"),
            DNS_GUARD_BASE.replace(
                "https://223.5.5.5/dns-query",
                "https://dns.alidns.com/dns-query",
            ),
        ] {
            assert!(convert(&base, vec![node()], vec![group("Manual", &[".*"])]).is_err());
        }
    }

    #[test]
    fn unguarded_templates_keep_interface_dns_and_legacy_empty_group_behavior() {
        let output = convert(
            "dns:\n  enable: true\n  nameserver: ['https://1.1.1.1/dns-query#eth0']",
            vec![node()],
            vec![group("Empty", &["does-not-match"])],
        )
        .unwrap();
        assert_eq!(output["proxy-groups"][0]["proxies"][0], "DIRECT");
    }

    #[test]
    fn dns_guard_validates_legacy_field_names_and_skips_provider_only_exports() {
        let mut extra = ExtraSettings::default();
        extra.enable_rule_generator = false;
        extra.clash_new_field_name = false;
        let output = proxy_to_clash(
            &mut vec![node()],
            &DNS_GUARD_BASE,
            &mut Vec::new(),
            &vec![group("Manual", &[".*"])],
            false,
            &mut extra,
        )
        .unwrap();
        let output: YamlValue = serde_yaml::from_str(&output).unwrap();
        assert!(output.get("Proxy Group").is_some());
        assert!(output.get("x-subconverter").is_none());

        extra.nodelist = true;
        let output = proxy_to_clash(
            &mut vec![node()],
            &DNS_GUARD_BASE,
            &mut Vec::new(),
            &Vec::new(),
            false,
            &mut extra,
        )
        .unwrap();
        let output: YamlValue = serde_yaml::from_str(&output).unwrap();
        assert!(output.get("dns").is_none());
        assert!(output.get("x-subconverter").is_none());
    }

}
