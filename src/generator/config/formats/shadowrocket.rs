//! Shadowrocket YAML supports configuration and node import from the same URL.
use crate::generator::config::group::group_generate;
use crate::generator::config::remark::process_remark;
use crate::generator::ruleconvert::ruleset_to_yaml::{ruleset_to_yaml, YamlRuleDialect};
use crate::generator::yaml::clash::clash_output::ClashProxyOutput;
use crate::generator::yaml::proxy_group_output::convert_proxy_groups;
use crate::models::proxy_node::combined::CombinedProxy;
use crate::models::{
    ExtraSettings, Proxy, ProxyGroupConfigs, ProxyGroupType, ProxyType, RulesetContent,
};
use serde_yaml::{Mapping, Value};
use std::collections::HashMap;

pub fn proxy_to_shadowrocket(
    nodes: &[Proxy],
    base_conf: &str,
    rulesets: &[RulesetContent],
    groups: &ProxyGroupConfigs,
    ext: &ExtraSettings,
) -> Result<String, String> {
    let mut base = if ext.nodelist || base_conf.trim().is_empty() {
        Value::Mapping(Mapping::new())
    } else {
        serde_yaml::from_str::<Value>(base_conf)
            .map_err(|error| format!("Cannot parse Shadowrocket YAML base: {error}"))?
    };
    if !base.is_mapping() {
        return Err("Shadowrocket base must be a YAML mapping".into());
    }

    let mut names = vec!["PROXY".into(), "DIRECT".into(), "REJECT".into()];
    if !ext.nodelist {
        names.extend(groups.iter().map(|group| group.name.clone()));
    }
    let mut exported = Vec::with_capacity(nodes.len());
    let mut proxies = Vec::with_capacity(nodes.len());
    for node in nodes.iter() {
        validate_node(node)?;
        let mut saved = node
            .clone()
            .apply_default_values(ext.udp, ext.tfo, ext.skip_cert_verify);
        if ext.append_proxy_type {
            saved.remark = format!("[{}] {}", saved.proxy_type.to_string(), saved.remark);
        }
        process_remark(&mut saved.remark, &names, false);
        names.push(saved.remark.clone());
        proxies.push(ClashProxyOutput::from(saved.clone()));
        exported.push(saved);
    }
    base["proxies"] = serde_yaml::to_value(proxies).map_err(|error| error.to_string())?;
    if ext.nodelist {
        return serde_yaml::to_string(&base).map_err(|error| error.to_string());
    }

    let mut original_groups = match base.get("proxy-groups") {
        None => Vec::new(),
        Some(Value::Sequence(groups)) => groups.clone(),
        _ => return Err("Shadowrocket proxy-groups must be a YAML sequence".into()),
    };
    let mut members = HashMap::new();
    for group in groups {
        if group.group_type == ProxyGroupType::SSID {
            return Err(format!(
                "Shadowrocket YAML cannot represent SSID group '{}'",
                group.name
            ));
        }
        let mut filtered = Vec::new();
        for pattern in &group.proxies {
            group_generate(pattern, &exported, &mut filtered, true, ext);
        }
        // An unavailable regional group must not silently allow direct traffic.
        if filtered.is_empty() && group.using_provider.is_empty() {
            filtered.push("REJECT".into());
        }
        members.insert(group.name.clone(), filtered);
    }
    for group in convert_proxy_groups(groups, Some(&members)) {
        let value = serde_yaml::to_value(&group).map_err(|error| error.to_string())?;
        if let Some(existing) = original_groups
            .iter_mut()
            .find(|value| value["name"] == group.name)
        {
            *existing = value;
        } else {
            original_groups.push(value);
        }
    }
    if !original_groups.is_empty() {
        base["proxy-groups"] = Value::Sequence(original_groups);
    }
    if ext.enable_rule_generator {
        base["rules"] = serde_yaml::to_value(ruleset_to_yaml(
            &base,
            rulesets,
            ext.overwrite_original_rules,
            "rules",
            YamlRuleDialect::Shadowrocket,
        ))
        .map_err(|error| error.to_string())?;
    }
    serde_yaml::to_string(&base).map_err(|error| error.to_string())
}

fn validate_node(node: &Proxy) -> Result<(), String> {
    let reason = match node.proxy_type {
        ProxyType::Unknown => Some("unknown protocol"),
        ProxyType::Vless if !matches!(node.combined_proxy, Some(CombinedProxy::Vless(_))) => {
            Some("missing VLESS settings")
        }
        ProxyType::AnyTls if !matches!(node.combined_proxy, Some(CombinedProxy::AnyTls(_))) => {
            Some("missing AnyTLS settings")
        }
        ProxyType::VMess
            if !matches!(
                node.transfer_protocol.as_deref().unwrap_or("tcp"),
                "" | "tcp" | "ws" | "http" | "h2" | "grpc"
            ) =>
        {
            Some("unsupported VMess transport")
        }
        ProxyType::Trojan
            if !matches!(
                node.transfer_protocol.as_deref().unwrap_or("tcp"),
                "" | "tcp" | "ws" | "grpc"
            ) =>
        {
            Some("unsupported Trojan transport")
        }
        ProxyType::WireGuard
            if node
                .client_id
                .as_deref()
                .is_some_and(|value| !value.is_empty()) =>
        {
            Some("WireGuard client-id is not represented")
        }
        _ => None,
    };
    let reason = reason.or_else(|| {
        if node
            .underlying_proxy
            .as_deref()
            .is_some_and(|value| !value.is_empty())
        {
            Some("underlying-proxy is not represented")
        } else if !matches!(node.proxy_type, ProxyType::Hysteria | ProxyType::Hysteria2)
            && [&node.ca, &node.ca_str, &node.fingerprint]
                .iter()
                .any(|value| value.as_deref().is_some_and(|value| !value.is_empty()))
        {
            Some("certificate options are not represented for this protocol")
        } else if let Some(CombinedProxy::Vless(vless)) = &node.combined_proxy {
            (!matches!(
                vless.network.as_deref().unwrap_or("tcp"),
                "" | "tcp" | "ws" | "http" | "h2" | "grpc"
            ))
            .then_some("unsupported VLESS transport")
        } else {
            None
        }
    });
    match reason {
        Some(reason) => Err(format!(
            "Shadowrocket YAML cannot represent node '{}' ({}): {reason}; refusing to omit it",
            node.remark,
            node.proxy_type.to_string()
        )),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::proxy_node::anytls::AnyTlsProxy;
    use crate::models::proxy_node::vless::VlessProxy;
    use crate::models::ProxyGroupConfig;

    fn node() -> Proxy {
        Proxy {
            proxy_type: ProxyType::Shadowsocks,
            remark: "node".into(),
            hostname: "node.example".into(),
            port: 443,
            encrypt_method: Some("aes-128-gcm".into()),
            password: Some("test-password".into()),
            ..Default::default()
        }
    }

    fn export(
        nodes: Vec<Proxy>,
        base: &str,
        groups: ProxyGroupConfigs,
        ext: ExtraSettings,
    ) -> Value {
        let mut rule = RulesetContent::new("", "PROXY");
        rule.set_rule_content("[]DOMAIN,google.com");
        let mut final_rule = RulesetContent::new("", "DIRECT");
        final_rule.set_rule_content("[]FINAL");
        let output =
            proxy_to_shadowrocket(&nodes, base, &[rule, final_rule], &groups, &ext).unwrap();
        serde_yaml::from_str(&output).unwrap()
    }

    fn settings() -> ExtraSettings {
        ExtraSettings {
            enable_rule_generator: true,
            overwrite_original_rules: true,
            // Clash-only options must not alter Shadowrocket YAML.
            clash_new_field_name: false,
            clash_script: true,
            ..Default::default()
        }
    }

    #[test]
    fn home_selection_is_explicit_and_node_list_skips_the_base_and_rules() {
        let output = export(vec![node()], "mode: rule\n", vec![], settings());
        assert_eq!(output["proxies"][0]["type"], "ss");
        assert_eq!(output["rules"][0], "DOMAIN,google.com,PROXY");
        assert_eq!(output["rules"][1], "MATCH,DIRECT");
        assert!(output.get("proxy-groups").is_none());
        let output = export(
            vec![node()],
            "[invalid INI base]",
            vec![],
            ExtraSettings {
                nodelist: true,
                ..settings()
            },
        );
        assert_eq!(output.as_mapping().unwrap().len(), 1);
        assert_eq!(output["proxies"][0]["name"], "node");
    }

    #[test]
    fn groups_use_exported_names_and_empty_groups_reject() {
        let mut group = ProxyGroupConfig::new("Office".into(), ProxyGroupType::Select);
        group.proxies = vec![".*".into()];
        let mut empty = ProxyGroupConfig::new("Empty".into(), ProxyGroupType::URLTest);
        empty.proxies = vec!["missing".into()];
        let output = export(
            vec![node(), node()],
            "",
            vec![group, empty],
            ExtraSettings {
                append_proxy_type: true,
                ..settings()
            },
        );
        assert_eq!(output["proxies"][0]["name"], "[SS] node");
        assert_eq!(output["proxies"][1]["name"], "[SS] node 2");
        assert_eq!(output["proxy-groups"][0]["proxies"][0], "[SS] node");
        assert_eq!(output["proxy-groups"][0]["proxies"][1], "[SS] node 2");
        assert_eq!(output["proxy-groups"][1]["proxies"][0], "REJECT");
    }

    #[test]
    fn base_groups_and_rules_are_merged_once_and_yaml_scalars_are_escaped() {
        let output = export(vec![node()], "proxy-groups:\n  - name: Custom\n    type: select\n    proxies: [DIRECT]\nrules:\n  - 'DOMAIN,base.example,DIRECT'\n", vec![], ExtraSettings {
            overwrite_original_rules: false, ..settings()
        });
        assert_eq!(output["proxy-groups"][0]["name"], "Custom");
        assert_eq!(output["rules"].as_sequence().unwrap().len(), 3);
        assert_eq!(output["rules"][0], "DOMAIN,base.example,DIRECT");
        let unusual = Proxy {
            remark: "a: b # quoted".into(),
            ..node()
        };
        let output = export(vec![unusual], "", vec![], settings());
        assert_eq!(output["proxies"][0]["name"], "a: b # quoted");
    }

    #[test]
    fn yaml_preserves_tls_transports_auth_and_snell_versions() {
        let vmess = Proxy {
            proxy_type: ProxyType::VMess,
            user_id: Some("test-uuid".into()),
            tls_secure: true,
            server_name: Some("tls.example".into()),
            transfer_protocol: Some("grpc".into()),
            path: Some("grpc-service".into()),
            ..node()
        };
        let vless = Proxy {
            proxy_type: ProxyType::Vless,
            combined_proxy: Some(CombinedProxy::Vless(VlessProxy {
                uuid: "test-uuid".into(),
                tls: true,
                skip_cert_verify: Some(false),
                servername: Some("tls.example".into()),
                network: Some("grpc".into()),
                grpc_service_name: Some("vless-service".into()),
                flow: Some("xtls-rprx-vision".into()),
                reality_public_key: Some("public-key".into()),
                // Empty short IDs are valid; retain Reality even without one.
                ..Default::default()
            })),
            ..node()
        };
        let hy2 = Proxy {
            proxy_type: ProxyType::Hysteria2,
            obfs: Some("salamander".into()),
            obfs_param: Some("obfs-password".into()),
            ports: Some("443,8443".into()),
            hop_interval: 30,
            ..node()
        };
        let snell = Proxy {
            proxy_type: ProxyType::Snell,
            snell_version: 4,
            obfs: Some("http".into()),
            host: Some("obfs.example".into()),
            ..node()
        };
        let https = Proxy {
            proxy_type: ProxyType::HTTPS,
            ..node()
        };
        let output = export(
            vec![vmess, vless, hy2, snell, https],
            "",
            vec![],
            settings(),
        );
        let nodes = &output["proxies"];
        assert_eq!(nodes[0]["tls"], true);
        assert_eq!(nodes[0]["sni"], "tls.example");
        assert_eq!(nodes[0]["grpc-opts"]["grpc-service-name"], "grpc-service");
        assert_eq!(nodes[1]["tls"], true);
        assert_eq!(nodes[1]["skip-cert-verify"], false);
        assert_eq!(nodes[1]["flow"], "xtls-rprx-vision");
        assert_eq!(nodes[1]["reality-opts"]["public-key"], "public-key");
        assert_eq!(nodes[1]["grpc-opts"]["grpc-service-name"], "vless-service");
        assert_eq!(nodes[2]["password"], "test-password");
        assert_eq!(nodes[2]["obfs-password"], "obfs-password");
        assert_eq!(nodes[2]["ports"], "443,8443");
        assert_eq!(nodes[2]["hop-interval"], 30);
        assert_eq!(nodes[3]["version"], 4);
        assert_eq!(nodes[3]["psk"], "test-password");
        assert_eq!(nodes[3]["obfs-opts"]["mode"], "http");
        assert_eq!(nodes[3]["obfs-opts"]["host"], "obfs.example");
        assert_eq!(nodes[4]["type"], "http");
        assert_eq!(nodes[4]["tls"], true);
    }

    #[test]
    fn invalid_bases_and_unrepresentable_nodes_fail_with_identity() {
        for base in ["[General]\ndns-server = system", "[]", "null"] {
            assert!(
                proxy_to_shadowrocket(&mut vec![node()], base, &[], &vec![], &settings()).is_err()
            );
        }
        for kind in [ProxyType::Unknown, ProxyType::Vless, ProxyType::AnyTls] {
            let error = proxy_to_shadowrocket(
                &mut vec![Proxy {
                    proxy_type: kind,
                    ..node()
                }],
                "",
                &[],
                &vec![],
                &settings(),
            )
            .unwrap_err();
            assert!(error.contains("node"), "{error}");
            assert!(error.contains("refusing to omit"), "{error}");
        }
        for unsupported in [
            Proxy {
                proxy_type: ProxyType::VMess,
                transfer_protocol: Some("quic".into()),
                ..node()
            },
            Proxy {
                underlying_proxy: Some("Chained".into()),
                ..node()
            },
            Proxy {
                ca_str: Some("custom-ca".into()),
                ..node()
            },
        ] {
            let error =
                proxy_to_shadowrocket(&[unsupported], "", &[], &vec![], &settings()).unwrap_err();
            assert!(error.contains("node"), "{error}");
            assert!(error.contains("refusing to omit"), "{error}");
        }
    }

    #[test]
    fn anytls_emits_one_value_per_common_option_with_node_settings_taking_precedence() {
        let output = export(
            vec![Proxy {
                proxy_type: ProxyType::AnyTls,
                combined_proxy: Some(CombinedProxy::AnyTls(AnyTlsProxy {
                    password: "anytls-auth".into(),
                    sni: Some("tls.example".into()),
                    skip_cert_verify: Some(false),
                    udp: Some(false),
                    tfo: Some(false),
                    ..Default::default()
                })),
                ..node()
            }],
            "",
            vec![],
            ExtraSettings {
                skip_cert_verify: Some(true),
                udp: Some(true),
                tfo: Some(true),
                ..settings()
            },
        );
        let proxy = &output["proxies"][0];
        assert_eq!(proxy["type"], "anytls");
        assert_eq!(proxy["password"], "anytls-auth");
        assert_eq!(proxy["sni"], "tls.example");
        assert_eq!(proxy["skip-cert-verify"], false);
        assert_eq!(proxy["udp"], false);
        assert_eq!(proxy["tfo"], false);
    }
}
