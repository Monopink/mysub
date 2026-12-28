use base64::{engine::general_purpose::STANDARD, Engine};
use mysub::api::sub::{sub_process, SubconverterQuery};
use mysub::parser::subparser::{FetchedSubscription, ManagedSource, SourceKind};
use std::collections::{HashMap, HashSet};

fn subscription(id: &str, tags: &[&str], names: &[&str]) -> ManagedSource {
    let credentials = STANDARD.encode("aes-128-gcm:test-only");
    ManagedSource {
        id: id.into(),
        kind: SourceKind::Subscription,
        tags: tags.iter().map(|tag| (*tag).into()).collect(),
        input: String::new(),
        subscription: Some(FetchedSubscription {
            body: names.iter().enumerate().map(|(index, name)| {
                format!("ss://{credentials}@{id}-{index}.example:443#{}", urlencoding::encode(name))
            }).collect::<Vec<_>>().join("\n"),
            user_info: None,
        }),
    }
}

fn single_node() -> ManagedSource {
    ManagedSource {
        id: "single".into(),
        kind: SourceKind::Node,
        tags: vec!["primary".into(), "backup".into()],
        input: "http://single.example:8080#Single".into(),
        subscription: None,
    }
}

#[tokio::test]
async fn optional_source_tags_preserve_nodes_and_reachable_defaults() {
    mysub::update_settings_from_content(include_str!("../base/config/my-sub-pref.ini"))
        .await.unwrap();
    {
        let mut current = mysub::Settings::current_mut();
        let settings = std::sync::Arc::make_mut(&mut *current);
        settings.pref_path = "test-in-memory".into();
        settings.reload_conf_on_request = false;
    }

    let scenarios = vec![
        ("untagged", vec![subscription("plain", &[], &["Plain"])], None,
            vec![("unassigned", vec!["plain-0.example"])], false),
        ("backup", vec![subscription("backup", &["backup"], &["Backup"])], None,
            vec![("backup", vec!["backup-0.example"])], false),
        ("both", vec![subscription("both", &["primary", "backup"], &["Both"])], None,
            vec![("backup", vec!["both-0.example"])], false),
        ("single", vec![single_node()], None,
            vec![("individual", vec!["single.example"])], false),
        ("filtered-primary", vec![
            subscription("primary", &["primary"], &["Drop"]),
            subscription("backup", &["backup"], &["Keep"]),
        ], Some("Keep"), vec![("backup", vec!["backup-0.example"])], false),
        ("mixed", vec![
            subscription("primary", &["primary"], &["Main", "3x Costly", "到期时间"]),
            subscription("both", &["primary", "backup"], &["Both"]),
            subscription("plain", &[], &["Plain", "only emby"]),
            subscription("media", &["maoxiong"], &["only emby"]),
            single_node(),
        ], None, vec![
            ("primary", vec!["primary-0.example"]),
            ("backup", vec!["primary-1.example", "both-0.example"]),
            ("unassigned", vec!["plain-0.example"]),
            ("media-other", vec!["plain-1.example"]),
            ("media", vec!["media-0.example"]),
            ("individual", vec!["single.example"]),
        ], true),
    ];

    for (config, manual, global, overseas, primary) in [
        ("personal", "Manual", "Global", "Overseas", "Main Fallback"),
        ("shared", "手动选择", "墙外", "海外", "主要轮换"),
    ] {
        for (scenario, sources, include, expected, has_primary) in &scenarios {
            for (target, client) in [("clash", "Clash"), ("clash", "Shadowrocket"), ("quanx", "Quantumult X")] {
                let query = SubconverterQuery {
                    target: Some(target.into()),
                    request_user_agent: Some(format!("{client}/1.0")),
                    config: Some(format!("embedded://base/config/{config}.ini")),
                    managed_sources: sources.clone(),
                    include: include.map(str::to_owned),
                    ..Default::default()
                };
                let full = sub_process(Some("https://sub.example/phone".into()), query.clone())
                    .await.unwrap();
                assert_eq!(full.status_code, 200, "{config} {scenario} {client}: {}", full.content);
                let expected_hosts: HashSet<_> = expected.iter()
                    .flat_map(|(_, hosts)| hosts.iter().copied()).collect();
                if target == "clash" {
                    let yaml: serde_yaml::Value = serde_yaml::from_str(&full.content).unwrap();
                    let proxies = yaml["proxies"].as_sequence().unwrap();
                    let hosts: HashSet<_> = proxies.iter().map(|node| node["server"].as_str().unwrap()).collect();
                    assert_eq!(hosts, expected_hosts, "{config} {scenario}");
                    let groups = yaml["proxy-groups"].as_sequence().unwrap();
                    let group = |name: &str| groups.iter().find(|item| item["name"].as_str() == Some(name)).unwrap();
                    let node_names: HashSet<_> = proxies.iter().map(|node| node["name"].as_str().unwrap()).collect();
                    let choice = if client == "Shadowrocket" {
                        assert!(!full.content.contains(manual));
                        assert!(!groups.iter().any(|item| item["name"] == "PROXY"));
                        "PROXY"
                    } else {
                        let manual_members: HashSet<_> = group(manual)["proxies"].as_sequence().unwrap()
                            .iter().filter_map(serde_yaml::Value::as_str).filter(|name| node_names.contains(name)).collect();
                        assert_eq!(manual_members, node_names, "{config} {scenario}");
                        manual
                    };
                    let direct_hosts: HashSet<_> = expected.iter()
                        .filter(|(pool, _)| matches!(*pool, "individual" | "unassigned"))
                        .flat_map(|(_, hosts)| hosts.iter().copied()).collect();
                    for name in [global, overseas] {
                        let members = group(name)["proxies"].as_sequence().unwrap();
                        assert_eq!(members[0], if *has_primary { primary } else { choice }, "{config} {scenario} {name}");
                        assert_eq!(members.iter().filter(|member| *member == choice).count(), 1);
                        for node in proxies {
                            let direct = direct_hosts.contains(node["server"].as_str().unwrap());
                            assert_eq!(members.contains(&node["name"]), direct, "{config} {scenario} {name}");
                        }
                    }
                    assert!(yaml["rules"].as_sequence().unwrap().iter().any(|rule| {
                        rule.as_str().is_some_and(|rule| rule == format!("MATCH,{global}"))
                    }));
                } else {
                    let policy = |name: &str| full.content.lines()
                        .find(|line| line.starts_with(&format!("static={name},"))).unwrap();
                    for name in [global, overseas] {
                        let fields: Vec<_> = policy(name).split(',').map(str::trim).collect();
                        assert_eq!(fields[1], if *has_primary { primary } else { "proxy" }, "{config} {scenario} {name}");
                        assert!(fields.contains(&"resource-tag-regex=^(individual|unassigned)$"));
                        assert_eq!(fields.iter().filter(|field| **field == "proxy").count(), 1);
                    }
                    assert!(!full.content.contains(manual));
                    assert!(full.content.lines().any(|line| line.trim() == format!("final, {global}")));
                    let ordinary = sub_process(None, SubconverterQuery {
                        list: Some(true), ..query.clone()
                    }).await.unwrap();
                    assert_eq!(ordinary.status_code, 200, "{}", ordinary.content);
                    let ordinary_lines: HashSet<_> = ordinary.content.lines().collect();
                    let mut all_lines = HashSet::new();
                    let expected_by_id: HashMap<_, _> = expected.iter().cloned().collect();
                    let ids = ["primary", "backup", "individual", "media", "media-other", "unassigned"];
                    for id in ids {
                        let advertised = full.content.contains(&format!("?resource={id}, tag={id},"));
                        assert_eq!(advertised, expected_by_id.contains_key(id), "{config} {scenario} {id}");
                        if !advertised {
                            continue;
                        }
                        let part = sub_process(None, SubconverterQuery {
                            list: Some(true), quanx_resource: Some(id.into()), ..query.clone()
                        }).await.unwrap();
                        assert_eq!(part.status_code, 200, "{}", part.content);
                        let lines: Vec<_> = part.content.lines().map(str::to_owned).collect();
                        assert_eq!(lines.len(), expected_by_id[id].len(), "{config} {scenario} {id}");
                        for host in &expected_by_id[id] {
                            assert!(lines.iter().any(|line| line.contains(host)), "{config} {scenario} {id} {host}");
                        }
                        for line in lines {
                            assert!(all_lines.insert(line), "duplicate node in {config} {scenario}");
                        }
                    }
                    assert_eq!(all_lines.iter().map(String::as_str).collect::<HashSet<_>>(), ordinary_lines,
                        "{config} {scenario}");
                }
            }
        }
        for target in ["clash", "quanx"] {
            for (case, sources) in [
                ("excluded", vec![subscription("excluded", &[], &["到期时间"])]),
                ("invalid", vec![ManagedSource {
                    id: "invalid".into(),
                    kind: SourceKind::Node,
                    tags: vec![],
                    input: "not-a-node-link".into(),
                    subscription: None,
                }]),
            ] {
                let result = sub_process(Some("https://sub.example/phone".into()), SubconverterQuery {
                    target: Some(target.into()),
                    config: Some(format!("embedded://base/config/{config}.ini")),
                    managed_sources: sources,
                    ..Default::default()
                }).await.unwrap();
                assert_ne!(result.status_code, 200, "{config} {target} {case}: {}", result.content);
            }
        }
    }
}
