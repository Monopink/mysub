use libsubconverter::generator::config::formats::{
    loon::proxy_to_loon, quanx::proxy_to_quanx, shadowrocket::proxy_to_shadowrocket,
    surge::proxy_to_surge,
};
use libsubconverter::generator::exports::proxy_to_clash::proxy_to_clash;
use libsubconverter::generator::ruleconvert::ruleset_to_ini::IniDialect;
use libsubconverter::interfaces::subconverter::RuleBases;
use libsubconverter::models::{ExtraSettings, RulesetContent};
use libsubconverter::rulesets::ruleset::refresh_rulesets;
use libsubconverter::settings::external::external_struct::ExternalSettings;
use libsubconverter::{Proxy, ProxyType, SubconverterTarget, TemplateArgs};
use serde_yaml::Value;

mod support;

fn node() -> Proxy {
    Proxy {
        remark: "香港 - fixture".into(),
        hostname: "node.example".into(),
        port: 443,
        proxy_type: ProxyType::Shadowsocks,
        encrypt_method: Some("aes-128-gcm".into()),
        password: Some("test-only".into()),
        ..Default::default()
    }
}

async fn export(
    profile: &ExternalSettings,
    content: &[RulesetContent],
    target: &SubconverterTarget,
) -> String {
    let mut bases = RuleBases::default();
    bases.apply_external_bases(profile, "base").await;
    let mut args = TemplateArgs::default();
    args.request_params.target = Some(target.to_str());
    args.local_vars = profile.tpl_args.clone().unwrap_or_default();
    let base = bases.get_base_content(target, Some(&args)).await.unwrap();
    assert!(!base.is_empty(), "missing {} template", target.to_str());
    let mut nodes = vec![node()];
    let mut content = content.to_vec();
    let mut extra = ExtraSettings {
        enable_rule_generator: true,
        overwrite_original_rules: true,
        clash_new_field_name: true,
        ..Default::default()
    };
    let groups = &profile.custom_proxy_groups;
    match target {
        SubconverterTarget::Clash => {
            proxy_to_clash(&mut nodes, &base, &mut content, groups, false, &mut extra).unwrap()
        }
        SubconverterTarget::Shadowrocket => {
            proxy_to_shadowrocket(&mut nodes, &base, &mut content, groups, &mut extra).unwrap()
        }
        SubconverterTarget::Surge(version) => proxy_to_surge(
            &mut nodes,
            &base,
            &mut content,
            groups,
            IniDialect::Surge(*version),
            &mut extra,
        )
        .await
        .unwrap(),
        SubconverterTarget::Surfboard => proxy_to_surge(
            &mut nodes,
            &base,
            &mut content,
            groups,
            IniDialect::Surfboard,
            &mut extra,
        )
        .await
        .unwrap(),
        SubconverterTarget::Loon => {
            proxy_to_loon(&mut nodes, &base, &mut content, groups, &mut extra).await
        }
        SubconverterTarget::QuantumultX => {
            proxy_to_quanx(&mut nodes, &base, &mut content, groups, &mut extra).await
        }
        _ => unreachable!(),
    }
}

fn section<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let header = format!("[{name}]");
    text.lines()
        .skip_while(|line| *line != header)
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
}

fn policy<'a>(rules: &'a [String], host: &str) -> &'a str {
    for line in rules {
        let fields: Vec<_> = line.split(',').collect();
        let matches = match fields[0] {
            "DOMAIN" | "host" => host == fields[1],
            "DOMAIN-SUFFIX" | "host-suffix" => {
                host == fields[1] || host.ends_with(&format!(".{}", fields[1]))
            }
            "DOMAIN-KEYWORD" | "host-keyword" => host.contains(fields[1]),
            "MATCH" | "FINAL" | "final" => return fields[1],
            _ => false,
        };
        if matches {
            return fields[2];
        }
    }
    panic!("no final rule for {host}")
}

#[tokio::test]
async fn primary_profiles_export_complete_configs_for_six_clients() {
    for name in ["beginner", "office", "main", "apple-tv"] {
        for target in [
            SubconverterTarget::Clash,
            SubconverterTarget::Shadowrocket,
            SubconverterTarget::Surge(3),
            SubconverterTarget::Loon,
            SubconverterTarget::QuantumultX,
            SubconverterTarget::Surfboard,
        ] {
            let mut args = TemplateArgs::default();
            args.request_params.target = Some(target.to_str());
            let profile = ExternalSettings::load_from_file(
                &format!("embedded://base/config/{name}.ini"),
                &args,
            )
            .await
            .unwrap();
            // Keep real embedded rules. Replace only remote sources with local,
            // representative payloads; this matrix must work without the network.
            let fixtures = tempfile::tempdir().unwrap();
            let mut configs = profile.custom_rulesets.clone();
            for (index, source) in configs.iter_mut().enumerate() {
                if !source.url.contains("https://") {
                    continue;
                }
                let path = fixtures.path().join(format!("{index}.list"));
                std::fs::write(&path, support::source_fixture(&source.url)).unwrap();
                let prefix = if source.url.starts_with("clash-classic:") {
                    "clash-classic:"
                } else {
                    ""
                };
                source.url = format!("{prefix}{}", path.display());
            }
            let mut content = Vec::new();
            let report = refresh_rulesets(&configs, &mut content).await;
            assert_eq!(report.fetch_fail, 0, "{name}: {:?}", report.failed_urls);
            assert_eq!(report.fetch_ok + report.inline, configs.len());

            let output = export(&profile, &content, &target).await;
            let home_selection =
                target == SubconverterTarget::Shadowrocket && matches!(name, "beginner" | "office");
            assert!(!output.is_empty(), "{name}/{}", target.to_str());
            assert!(!output.contains("{{"), "{output}");
            let rules: Vec<String>;
            let group_names: Vec<String>;
            if target.is_clash() || target == SubconverterTarget::Shadowrocket {
                let yaml: Value = serde_yaml::from_str(&output).unwrap();
                rules = yaml["rules"]
                    .as_sequence()
                    .unwrap()
                    .iter()
                    .map(|rule| rule.as_str().unwrap().to_string())
                    .collect();
                let empty_groups = Vec::new();
                let groups = yaml["proxy-groups"].as_sequence().unwrap_or(&empty_groups);
                group_names = groups
                    .iter()
                    .map(|group| group["name"].as_str().unwrap().to_string())
                    .collect();
                assert_eq!(yaml["proxies"][0]["name"], node().remark);
                assert_eq!(group_names.len(), profile.custom_proxy_groups.len());
                assert!(yaml.get("x-subconverter").is_none());
                if target == SubconverterTarget::Shadowrocket {
                    assert_eq!(yaml["dns"]["enable"], true);
                    assert_eq!(yaml["dns"]["nameserver"][0], "https://1.1.1.1/dns-query");
                    assert_eq!(yaml["dns"]["fallback"].as_sequence().unwrap().len(), 0);
                    assert_eq!(yaml["ipv6"], false);
                    assert_eq!(groups.is_empty(), home_selection);
                } else {
                    assert_eq!(yaml["dns"]["respect-rules"], true);
                    assert_eq!(yaml["allow-lan"], name == "main");
                    assert_eq!(yaml.get("external-controller").is_some(), name == "main");
                    let dns_group = if matches!(name, "beginner" | "office") {
                        "节点选择"
                    } else {
                        "🌐 墙外"
                    };
                    assert_eq!(
                        yaml["dns"]["nameserver"][0],
                        format!("https://1.1.1.1/dns-query#{dns_group}")
                    );
                }
                if name == "apple-tv" {
                    for group in groups {
                        match group["type"].as_str().unwrap() {
                            "url-test" | "fallback" | "load-balance" => {
                                assert!(group.get("lazy").is_none() || group["lazy"] == true);
                                let expected = if group["type"] == "fallback"
                                    || group["name"] == "📶 主要测速"
                                {
                                    300
                                } else {
                                    600
                                };
                                assert_eq!(group["interval"], expected);
                            }
                            _ => {}
                        }
                    }
                }
                for group in groups {
                    for entry in group["proxies"].as_sequence().unwrap() {
                        let entry = entry.as_str().unwrap();
                        assert!(
                            matches!(entry, "DIRECT" | "REJECT")
                                || entry == node().remark
                                || group_names.iter().any(|name| name == entry),
                            "undefined group member {entry}"
                        );
                    }
                }
            } else {
                let quanx = target == SubconverterTarget::QuantumultX;
                let rule_section = if quanx { "filter_local" } else { "Rule" };
                let group_section = if quanx { "policy" } else { "Proxy Group" };
                rules = section(&output, rule_section)
                    .into_iter()
                    .map(str::to_string)
                    .collect();
                let groups = section(&output, group_section);
                group_names = groups
                    .iter()
                    .map(|line| {
                        let (key, value) = line.split_once('=').unwrap();
                        if quanx {
                            value.split(',').next().unwrap().trim().to_string()
                        } else {
                            key.trim().to_string()
                        }
                    })
                    .chain(section(&output, "Proxy").into_iter().filter_map(|line| {
                        let (key, value) = line.split_once('=')?;
                        (key.trim() != "DIRECT" && matches!(value.trim(), "direct" | "reject"))
                            .then(|| key.trim().to_string())
                    }))
                    .collect();
                assert_eq!(group_names.len(), profile.custom_proxy_groups.len());
                let node_section = if quanx { "server_local" } else { "Proxy" };
                assert!(
                    section(&output, node_section)
                        .iter()
                        .any(|line| line.contains(&node().remark)),
                    "{name}/{}: missing node",
                    target.to_str()
                );
                for line in groups.iter().copied().chain(section(&output, node_section)) {
                    assert!(!line.ends_with('='), "malformed INI entry: {line}");
                }
                for line in &groups {
                    let members = line.split_once('=').unwrap().1.split(',').skip(1);
                    for member in members.map(str::trim).filter(|value| !value.contains('=')) {
                        assert!(
                            matches!(member, "DIRECT" | "REJECT" | "direct" | "reject")
                                || member == node().remark
                                || group_names.iter().any(|name| name == member),
                            "{name}/{}: undefined member {member}",
                            target.to_str()
                        );
                    }
                }
                let general = section(&output, if quanx { "general" } else { "General" });
                assert!(!general.is_empty());
                let dns_section = section(&output, "dns");
                let dns = if quanx { &dns_section } else { &general };
                assert!(dns.iter().any(|line| line.contains("https://")));
                for unwanted in ["MITM", "Script", "Remote Rewrite", "http_backend"] {
                    assert!(
                        section(&output, unwanted).is_empty(),
                        "{unwanted}: {output}"
                    );
                }
                let personal_quanx = name == "main" && quanx;
                for addon in ["mitm", "rewrite_remote", "task_local"] {
                    assert_eq!(
                        !section(&output, addon).is_empty(),
                        personal_quanx,
                        "{name}/{}: unexpected {addon} configuration",
                        target.to_str()
                    );
                }
                if personal_quanx {
                    let mitm = section(&output, "mitm");
                    assert!(mitm.contains(&"skip_validating_cert = false"));
                    assert!(!mitm.iter().any(|line| line.starts_with("p12")));
                    assert!(!mitm.iter().any(|line| line.starts_with("passphrase")));
                    assert!(dns.contains(&"no-system"));
                    assert!(dns.contains(&"no-ipv6"));
                    assert!(!dns.iter().any(|line| line.starts_with("server")));
                    assert!(!general
                        .iter()
                        .any(|line| line.starts_with("excluded_routes")));
                    assert!(groups.iter().any(|line| {
                        line.starts_with("static=🌐 墙外,") && line.contains("img-url=https://")
                    }));
                    assert!(section(&output, "filter_remote").is_empty());
                    for line in section(&output, "rewrite_remote") {
                        assert!(line.starts_with("https://"), "{line}");
                        assert!(line.ends_with("enabled=true"), "{line}");
                    }
                    let tasks = section(&output, "task_local");
                    assert_eq!(tasks.len(), 1);
                    assert!(tasks[0].starts_with("event-interaction https://"));
                    assert!(tasks[0].ends_with("enabled=true"));
                }
            }
            assert!(!rules.is_empty());
            let final_policy = if matches!(name, "beginner") {
                if home_selection {
                    "PROXY"
                } else {
                    "节点选择"
                }
            } else if name == "office" {
                if target == SubconverterTarget::QuantumultX {
                    "direct"
                } else {
                    "DIRECT"
                }
            } else {
                "🌐 墙外"
            };
            assert_eq!(policy(&rules, "unlisted.example"), final_policy);
            let direct = if target == SubconverterTarget::QuantumultX {
                "direct"
            } else {
                "DIRECT"
            };
            assert_eq!(policy(&rules, "printer.lan"), direct);
            if name == "beginner" {
                assert_eq!(policy(&rules, "www.example.cn"), direct);
            }
            for rule in &rules {
                let fields: Vec<_> = rule.split(',').collect();
                let destination = if matches!(fields[0], "MATCH" | "FINAL" | "final") {
                    fields[1]
                } else {
                    fields[2]
                };
                assert!(
                    matches!(destination, "DIRECT" | "REJECT" | "direct" | "reject")
                        || (home_selection && destination == "PROXY")
                        || group_names.iter().any(|name| name == destination),
                    "undefined rule policy: {rule}"
                );
            }
            if name == "office" {
                for host in [
                    "ip.fm",
                    "api.ip.sb",
                    "myip.ipip.net",
                    "api.ipify.org",
                    "chatgpt.com",
                ] {
                    assert_eq!(
                        policy(&rules, host),
                        if home_selection {
                            "PROXY"
                        } else {
                            "节点选择"
                        }
                    );
                }
                for host in ["onedrive.live.com", "youtube.com", "ip.fm.evil.example"] {
                    assert_eq!(policy(&rules, host), final_policy);
                }
                if home_selection {
                    assert!(group_names.is_empty());
                } else {
                    assert_eq!(group_names, ["节点选择"]);
                }
            }
            if name == "main" {
                assert_eq!(policy(&rules, "spoprod-a.akamaihd.net"), "🌩️ OneDrive");
                assert_eq!(policy(&rules, "download.microsoft.com"), "🌊 下载");
                assert_eq!(policy(&rules, "unrelated.edgesuite.net"), "🌐 墙外");
                assert!(rules.iter().any(|line| line.contains("t.me")));
            }
            if name == "apple-tv" {
                for (host, expected) in [
                    ("www.youtube.com", "📺 YouTube"),
                    ("accounts.spotify.com", "🥝 Spotify"),
                    ("stream.embyclub.net", "🐼 Maoxiong Emby"),
                    ("stream.bilivideo.com", "🧱 墙内"),
                    ("appleid.apple.com", "🍏 Apple"),
                ] {
                    assert_eq!(policy(&rules, host), expected);
                }
            }
        }
    }
}
