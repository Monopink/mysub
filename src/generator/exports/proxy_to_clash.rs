use crate::generator::config::group::group_generate;
use crate::generator::config::remark::process_remark;
use crate::generator::ruleconvert::ruleset_to_yaml::{ruleset_to_yaml, YamlRuleDialect};
use crate::generator::yaml::clash::clash_output::ClashProxyOutput;
use crate::generator::yaml::proxy_group_output::convert_proxy_groups;
use crate::models::{ExtraSettings, Proxy, ProxyGroupConfigs, ProxyType, RulesetContent};
use serde_yaml::{self, Mapping, Sequence, Value as YamlValue};
use std::collections::{HashMap, HashSet};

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
    );

    // If nodelist mode is enabled, just return the YAML node
    if ext.nodelist {
        return serde_yaml::to_string(&yaml_node).map_err(|err| err.to_string());
    }
    validate_dns(&mut yaml_node, ext.clash_new_field_name)?;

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
    yaml_node[field] = serde_yaml::to_value(ruleset_to_yaml(
        &yaml_node,
        ruleset_content_array,
        ext.overwrite_original_rules,
        field,
        YamlRuleDialect::Clash,
    ))
    .map_err(|err| err.to_string())?;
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
    _ruleset_content_array: &Vec<RulesetContent>,
    extra_proxy_group: &ProxyGroupConfigs,
    clash_r: bool,
    ext: &mut ExtraSettings,
) {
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
        remarks_list.push(remark.clone());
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
            ProxyType::Unknown | ProxyType::HTTPS => true,

            // Process all other types
            _ => false,
        };

        if should_skip {
            continue;
        }

        // 创建代理副本，并应用所有必要的属性设置
        let proxy_copy = node.clone().set_remark(remark).apply_default_values(
            ext.udp,
            ext.tfo,
            ext.skip_cert_verify,
        );

        // 使用 From trait 自动转换为 ClashProxyOutput
        let clash_proxy = ClashProxyOutput::from(proxy_copy);

        // 添加到代理列表
        proxies_json.push(clash_proxy);
    }

    if ext.nodelist {
        let mut provider = YamlValue::Mapping(Mapping::new());
        provider["proxies"] =
            serde_yaml::to_value(&proxies_json).unwrap_or(YamlValue::Sequence(Vec::new()));
        *yaml_node = provider;
        return;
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

        // Build filtered nodes map for each group
        let mut filtered_nodes_map = HashMap::new();
        for group in extra_proxy_group {
            let mut filtered_nodes = Vec::new();
            for proxy_name in &group.proxies {
                group_generate(proxy_name, nodes, &mut filtered_nodes, true, ext);
            }

            // Protected templates must never silently replace an empty group with DIRECT.
            if filtered_nodes.is_empty() && group.using_provider.is_empty() {
                filtered_nodes.push(if dns_guard { "REJECT" } else { "DIRECT" }.to_string());
            }

            filtered_nodes_map.insert(group.name.clone(), filtered_nodes);
        }

        // Convert proxy groups using the new serialization
        let clash_proxy_groups = convert_proxy_groups(extra_proxy_group, Some(&filtered_nodes_map));

        // Merge with existing groups
        for group in clash_proxy_groups {
            // Check if this group should replace an existing one with the same name
            let mut replaced = false;
            for i in 0..original_groups.len() {
                if let Some(YamlValue::Mapping(map)) = original_groups.get(i) {
                    if let Some(YamlValue::String(name)) =
                        map.get(&YamlValue::String("name".to_string()))
                    {
                        if name == &group.name {
                            if let Some(elem) = original_groups.get_mut(i) {
                                // Convert the group to YAML and replace
                                if let Ok(group_yaml) = serde_yaml::to_value(&group) {
                                    *elem = group_yaml;
                                    replaced = true;
                                    break;
                                }
                            }
                        }
                    }
                }
            }

            // If not replaced, add to the list
            if !replaced {
                if let Ok(group_yaml) = serde_yaml::to_value(&group) {
                    original_groups.push(group_yaml);
                }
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ProxyGroupConfig, ProxyGroupType};
    use crate::settings::ini_bindings::FromIni;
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

    static BEGINNER: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        let mut args = TemplateArgs::default();
        args.local_vars
            .insert("dns_proxy_group".into(), "节点选择".into());
        render_template(include_str!("../../../base/base/clash.yaml"), &args, "").unwrap()
    });

    #[test]
    fn dns_guard_rejects_missing_or_empty_outbounds() {
        let err = convert(&BEGINNER, vec![node()], vec![group("Wrong", &[".*"])]).unwrap_err();
        assert!(err.contains("missing proxy or group '节点选择'"), "{err}");

        let err = convert(
            &BEGINNER,
            vec![node()],
            vec![group("节点选择", &["does-not-match"])],
        )
        .unwrap_err();
        assert!(err.contains("has no proxy nodes"), "{err}");
    }

    #[test]
    fn dns_guard_checks_nested_groups_and_rejects_cycles() {
        let err = convert(
            &BEGINNER,
            vec![node()],
            vec![group("节点选择", &[".*", "[]Missing"])],
        )
        .unwrap_err();
        assert!(err.contains("missing proxy or group 'Missing'"), "{err}");
        let policy = format!(
            "{}\n  nameserver-policy:\n    example.com: 'https://1.1.1.1/dns-query#Missing'",
            BEGINNER.trim_end()
        );
        let err = convert(&policy, vec![node()], vec![group("节点选择", &[".*"])]).unwrap_err();
        assert!(err.contains("missing proxy or group 'Missing'"), "{err}");

        let err = convert(
            &BEGINNER,
            vec![node()],
            vec![
                group("节点选择", &["[]Nested"]),
                group("Nested", &["[]节点选择"]),
            ],
        )
        .unwrap_err();
        assert!(err.contains("group cycle"), "{err}");
    }

    #[test]
    fn dns_guard_uses_reject_for_empty_branches_and_keeps_explicit_direct() {
        let output = convert(
            &BEGINNER,
            vec![node()],
            vec![
                group("节点选择", &["[]Empty", "[]Available", "[]DIRECT"]),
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
            let base = BEGINNER.replace("fallback: []", replacement);
            assert!(convert(&base, vec![node()], vec![group("节点选择", &[".*"])]).is_err());
        }
        for base in [
            BEGINNER.replace("dns-guard: true", "dns-guard: 'true'"),
            BEGINNER.replace("enable: true", "enable: false"),
            BEGINNER.replace(
                "https://223.5.5.5/dns-query",
                "https://dns.alidns.com/dns-query",
            ),
        ] {
            assert!(convert(&base, vec![node()], vec![group("节点选择", &[".*"])]).is_err());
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
            &BEGINNER,
            &mut Vec::new(),
            &vec![group("节点选择", &[".*"])],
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
            &BEGINNER,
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

    #[tokio::test]
    async fn shipped_profiles_export_encrypted_dns_with_existing_outbounds() {
        use crate::resources::{load_text, ResourceLoadOptions};
        use crate::settings::external::ini_external::IniExternalSettings;

        for name in [
            "beginner",
            "office",
            "universal",
            "main",
            "main-backup",
            "apple-tv",
        ] {
            let profile = load_text(
                &format!("embedded://base/config/{}.ini", name),
                &ResourceLoadOptions::default(),
            )
            .await
            .unwrap();
            let mut ini = IniExternalSettings::new();
            ini.load_from_ini(&profile).unwrap();
            let base = load_text(&ini.clash_rule_base, &ResourceLoadOptions::default())
                .await
                .unwrap();
            let mut args = TemplateArgs::default();
            args.local_vars = ini.tpl_args.unwrap_or_default();
            let base = render_template(&base, &args, "").unwrap();
            let groups = ProxyGroupConfigs::from_ini(&ini.custom_proxy_groups);
            let output = convert(&base, vec![node()], groups)
                .unwrap_or_else(|err| panic!("{}: {}", name, err));
            assert_eq!(output["dns"]["enable"], true, "{name}");
            assert_eq!(output["ipv6"], false, "{name}");
            assert_eq!(output["dns"]["fallback"].as_sequence().unwrap().len(), 0);
            assert!(output.get("x-subconverter").is_none(), "{name}");
            assert!(
                !serde_yaml::to_string(&output).unwrap().contains("#PROXY"),
                "{name}"
            );
        }
    }
}
