use base64::{engine::general_purpose::STANDARD, Engine};
use mysub::api::sub::{sub_process, sub_process_with_quanx_mitm, QuanxMitm, SubconverterQuery};
use mysub::parser::subparser::{FetchedSubscription, ManagedSource, SourceKind};
use mysub::Settings;

#[tokio::test]
async fn full_config_references_the_same_delivery_and_list_keeps_node_conversion() {
    mysub::update_settings_from_content(include_str!("../base/config/my-sub-pref.ini"))
        .await
        .unwrap();
    {
        let mut current = Settings::current_mut();
        let settings = std::sync::Arc::make_mut(&mut *current);
        settings.pref_path = "test-in-memory".into();
        settings.reload_conf_on_request = false;
        let mut group = mysub::models::ProxyGroupConfig::new(
            "Global fixture".into(),
            mysub::models::ProxyGroupType::Select,
        );
        group.proxies.push("[]DIRECT".into());
        settings.custom_proxy_groups.push(group);
    }
    let credentials = STANDARD.encode("aes-128-gcm:test-only");
    let source = format!(
        "ss://{credentials}@hk.example:443#HK-test|ss://{credentials}@jp.example:443#JP-test"
    );
    let query = SubconverterQuery {
        target: Some("auto".into()),
        request_user_agent: Some("Quantumult%20X/1.8.1".into()),
        managed_sources: vec![ManagedSource {
            id: "primary-fixture".into(),
            kind: SourceKind::Subscription,
            tags: vec!["primary".into()],
            input: String::new(),
            subscription: Some(FetchedSubscription { body: source.replace('|', "\n"), user_info: None }),
        }],
        config: Some("embedded://base/config/personal.ini".into()),
        include: Some("HK".into()),
        rename: Some("HK@Converted".into()),
        list: Some(false),
        ..Default::default()
    };
    // An alias link must contain the public alias, never internal source URLs.
    let full = sub_process(Some("https://sub.example/phone".into()), query.clone())
        .await
        .unwrap();
    assert_eq!(full.status_code, 200, "{}", full.content);
    assert_eq!(full.headers["x-sub-target"], "quanx");
    assert!(full
        .content
        .contains("https://sub.example/phone?resource=primary, tag=primary,"));
    assert!(!full.content.contains("hk.example"));
    assert!(!full.content.contains("jp.example"));
    assert!(!full.headers.contains_key("x-sub-ruleset-total"));
    assert!(full.content.contains("static=Global,"));
    assert!(!full.content.contains("Global fixture"));
    let apple_tv = sub_process(
        Some("https://sub.example/phone".into()),
        SubconverterQuery {
            config: Some("embedded://base/config/apple-tv.ini".into()),
            ..query.clone()
        },
    )
    .await
    .unwrap();
    assert_eq!(apple_tv.status_code, 200, "{}", apple_tv.content);
    assert!(apple_tv.content.contains("static=Apple Media,"));
    assert!(!apple_tv.content.contains("Global fixture"));
    let direct_config = tempfile::NamedTempFile::new().unwrap();
    let direct_url = "http://127.0.0.1:9/device-rules.list";
    for (target, prefix, output_prefix, output_suffix) in [
        ("quanx", "quanx:", "", ", tag=DIRECT"),
        ("surge", "surge:", "RULE-SET,", ",DIRECT"),
    ] {
        let direct_query = SubconverterQuery {
            target: Some(target.into()),
            config: Some(direct_config.path().display().to_string()),
            ver: Some(3),
            ..query.clone()
        };
        for url in [direct_url, "https:///device-rules.list"] {
            std::fs::write(
                direct_config.path(),
                format!("[custom]\nenable_rule_generator=true\nruleset=DIRECT,{prefix}{url}\n"),
            )
            .unwrap();
            let forwarded = sub_process(None, direct_query.clone()).await.unwrap();
            assert_eq!(forwarded.status_code, 200, "{}", forwarded.content);
            let expected = format!("{output_prefix}{url}{output_suffix}");
            assert!(
                forwarded.content.contains(&expected),
                "{}",
                forwarded.content
            );
            assert_eq!(forwarded.headers["x-sub-ruleset-total"], "1");
            assert_eq!(forwarded.headers["x-sub-ruleset-fetch-ok"], "0");
            assert_eq!(forwarded.headers["x-sub-ruleset-fetch-fail"], "0");
        }
    }
    let clash_query = SubconverterQuery {
        target: Some("clash".into()),
        ..query.clone()
    };
    let clash = sub_process(None, clash_query.clone()).await.unwrap();
    assert_eq!(clash.status_code, 200, "{}", clash.content);
    assert_eq!(clash.headers["x-sub-ruleset-fetch-fail"], "0");
    let invalid_config = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(
        invalid_config.path(),
        "[custom]\nenable_rule_generator=true\nruleset=DIRECT,embedded://base/rules/nonexistent.list\n",
    )
    .unwrap();
    let incomplete = sub_process(
        None,
        SubconverterQuery {
            config: Some(invalid_config.path().display().to_string()),
            ..clash_query
        },
    )
    .await
    .unwrap();
    assert_eq!(incomplete.status_code, 502, "{}", incomplete.content);
    assert_eq!(incomplete.headers["x-sub-ruleset-fetch-fail"], "1");
    let mitm = QuanxMitm {
        passphrase: " fixture=passphrase ".into(),
        p12: " opaque:p12+/= ".into(),
    };
    let managed = sub_process_with_quanx_mitm(
        Some("https://sub.example/phone".into()),
        query.clone(),
        Some(&mitm),
    )
    .await
    .unwrap();
    assert_eq!(managed.status_code, 200);
    assert!(managed
        .content
        .contains(&format!("passphrase={}\n", mitm.passphrase)));
    assert!(managed.content.contains(&format!("p12={}\n", mitm.p12)));
    assert!(managed.content.contains("skip_validating_cert = false"));
    assert!(!full.content.contains("passphrase="));
    let resource = full
        .content
        .lines()
        .find_map(|line| {
            let (resource, _) = line.split_once(", tag=primary,")?;
            Some(resource)
        })
        .unwrap();
    let resource_url = url::Url::parse(resource).unwrap();
    let params: std::collections::HashMap<_, _> = resource_url.query_pairs().collect();
    let list = SubconverterQuery {
        target: Some("quanx".into()),
        list: Some(true),
        quanx_resource: params.get("resource").map(ToString::to_string),
        request_user_agent: None,
        ..query.clone()
    };
    let invalid = sub_process_with_quanx_mitm(None, list.clone(), Some(&mitm))
        .await
        .unwrap();
    assert_eq!(invalid.status_code, 400);
    assert!(!invalid.content.contains("fixture=passphrase"));
    let nodes = sub_process(Some(resource_url.to_string()), list)
        .await
        .unwrap();
    assert_eq!(nodes.status_code, 200, "{}", nodes.content);
    assert!(nodes.content.contains("shadowsocks = hk.example:443"));
    assert!(nodes.content.contains("tag=Converted-test"));
    assert!(!nodes.content.contains("["));
    assert!(!nodes.headers.contains_key("x-sub-ruleset-total"));

    let mut universal = query.clone();
    universal.config = Some("embedded://base/config/shared.ini".into());
    let universal = sub_process(Some("https://sub.example/phone".into()), universal)
        .await
        .unwrap();
    assert_eq!(universal.status_code, 200, "{}", universal.content);
    assert_eq!(universal.headers["x-sub-target"], "quanx");
    assert!(universal
        .content
        .contains("https://sub.example/phone?resource=primary, tag=primary,"));
    assert!(universal.content.contains("final, 墙外"));
    assert!(!universal.content.contains("Global fixture"));
    for (main_only, localized) in [
        ("static=Restricted Sites,", "static=机场屏蔽,"),
        ("static=Taiwan,", "static=台湾网站,"),
        ("host-suffix, tw, Taiwan", "host-suffix, tw, 台湾网站"),
        (
            "provider-restricted-sites.list",
            "provider-restricted-sites.list",
        ),
        ("tag=BoxJS, path=^/", "tag=BoxJS, path=^/"),
    ] {
        assert!(full.content.contains(main_only), "{main_only}");
        assert!(!universal.content.contains(localized), "{localized}");
    }
    assert!(universal.content.contains("tag=IP Attribution"));

    assert!(universal.content.contains("[http_backend]"));

    let partitioned = SubconverterQuery {
        target: Some("quanx".into()),
        include: None,
        rename: None,
        managed_sources: vec![
            ManagedSource {
                id: "upstream".into(),
                kind: SourceKind::Subscription,
                tags: vec!["primary".into()],
                input: String::new(),
                subscription: Some(FetchedSubscription {
                    body: format!("ss://{credentials}@one.example:443#SharedName"),
                    user_info: None,
                }),
            },
            ManagedSource {
                id: "reserve".into(),
                kind: SourceKind::Subscription,
                tags: vec!["backup".into()],
                input: String::new(),
                subscription: Some(FetchedSubscription {
                    body: format!("ss://{credentials}@two.example:443#SharedName"),
                    user_info: None,
                }),
            },
            ManagedSource {
                id: "one-node".into(),
                kind: SourceKind::Node,
                tags: vec![],
                input: "http://solo.example:8080#Global".into(),
                subscription: None,
            },
        ],
        ..query.clone()
    };
    let full = sub_process(Some("https://sub.example/phone".into()), partitioned.clone())
        .await.unwrap();
    assert_eq!(full.status_code, 200, "{}", full.content);
    let ordinary = sub_process(None, SubconverterQuery {
        list: Some(true),
        ..partitioned.clone()
    }).await.unwrap();
    assert_eq!(ordinary.status_code, 200);
    let mut joined = Vec::new();
    for id in ["primary", "backup", "individual"] {
        assert!(full.content.contains(&format!("?resource={id}, tag={id},")));
        let part = sub_process(None, SubconverterQuery {
            list: Some(true),
            quanx_resource: Some(id.into()),
            ..partitioned.clone()
        }).await.unwrap();
        assert_eq!(part.status_code, 200);
        assert_eq!(part.content.lines().count(), 1);
        joined.push(part.content);
    }
    assert_eq!(joined.join("\n"), ordinary.content);
    assert!(joined[1].contains("tag=SharedName (2)"));
    assert!(joined[2].contains("tag=Global (2)"));
    assert_eq!(
        sub_process(None, SubconverterQuery {
            list: Some(true),
            quanx_resource: Some("unknown".into()),
            ..partitioned.clone()
        }).await.unwrap().status_code,
        404
    );
    let backup_only = SubconverterQuery {
        managed_sources: partitioned.managed_sources[1..].to_vec(),
        ..partitioned
    };
    assert_eq!(
        sub_process(Some("https://sub.example/phone".into()), backup_only)
            .await.unwrap().status_code,
        200
    );

    // The unsplit native template also supports standalone /sub calls.
    let query = SubconverterQuery {
        config: Some("embedded://base/config/apple-tv.ini".into()),
        url: Some(source.clone()),
        managed_sources: Vec::new(),
        ..query
    };
    let mut standalone = url::Url::parse("https://converter.example/sub#discard").unwrap();
    standalone
        .query_pairs_mut()
        .append_pair("target", "auto")
        .append_pair("list", "false")
        .append_pair("url", &source)
        .append_pair("config", query.config.as_deref().unwrap())
        .append_pair("include", "HK")
        .append_pair("rename", "HK@Converted");
    let full = sub_process(Some(standalone.to_string()), query.clone())
        .await
        .unwrap();
    assert_eq!(full.status_code, 200, "{}", full.content);
    let resource = full
        .content
        .lines()
        .find(|line| line.starts_with("https://converter.example/sub?"))
        .unwrap()
        .split(',')
        .next()
        .unwrap();
    let resource = url::Url::parse(resource).unwrap();
    let params: std::collections::HashMap<_, _> = resource.query_pairs().into_owned().collect();
    assert_eq!(params["target"], "quanx");
    assert_eq!(params["list"], "true");
    assert_eq!(params["url"], source);
    assert_eq!(params["config"], query.config.unwrap());
    assert_eq!(params["include"], "HK");
    assert_eq!(params["rename"], "HK@Converted");
    assert!(resource.fragment().is_none());
}
