use base64::{engine::general_purpose::STANDARD, Engine};
use libsubconverter::api::sub::{sub_process, SubconverterQuery};
use libsubconverter::Settings;

// Sequential because Settings is process-global. No remote nodes or templates.
#[tokio::test]
async fn client_delivery_uses_upstream_selection_and_template_inheritance() {
    libsubconverter::update_settings_from_content(include_str!("../base/config/my-sub-pref.ini"))
        .await
        .unwrap();
    let directory = tempfile::tempdir().unwrap();
    let clash_base = directory.path().join("global-clash.yaml");
    let surge_base = directory.path().join("global-surge.conf");
    std::fs::write(&clash_base, "port: 7890\n").unwrap();
    std::fs::write(
        &surge_base,
        "[General]\nselection = {{ request.target }}/{{ request.ver }}\n",
    )
    .unwrap();
    {
        let mut global = Settings::current_mut();
        let settings = std::sync::Arc::make_mut(&mut *global);
        settings.pref_path = "test-in-memory".into();
        settings.reload_conf_on_request = false;
        settings.base_path = directory.path().to_str().unwrap().into();
        settings.clash_base = clash_base.to_str().unwrap().into();
        settings.surge_base = surge_base.to_str().unwrap().into();
        settings.shadowrocket_base = "embedded://base/base/shadowrocket.conf".into();
    }
    let external = directory.path().join("external.ini");
    let rules = "[custom]\nenable_rule_generator=true\noverwrite_original_rules=true\n\
        custom_proxy_group=Office`select`.*\nruleset=Office,[]DOMAIN,google.com\n\
        ruleset=DIRECT,[]FINAL\n";
    std::fs::write(&external, rules).unwrap();
    let source = format!(
        "vmess://{}",
        STANDARD.encode(
            serde_json::json!({
                "v": 2, "ps": "office-test", "add": "node.example", "port": 443,
                "id": "11111111-1111-1111-1111-111111111111", "aid": 0,
                "net": "ws", "tls": "tls", "host": "ws.example", "path": "/socket",
            })
            .to_string()
        )
    );
    let mut query = SubconverterQuery {
        target: Some("shadowrocket".into()),
        url: Some(source),
        config: Some(external.to_str().unwrap().into()),
        ..Default::default()
    };
    let native = sub_process(None, query.clone()).await.unwrap();
    assert_eq!(native.status_code, 200, "{}", native.content);
    for expected in [
        "[General]",
        "[Proxy]",
        "[Proxy Group]",
        "[Rule]",
        "dns-direct-system",
        "fallback-dns-server",
        "vmess, node.example, 443",
        "obfs=websocket",
        "DOMAIN,google.com,Office",
    ] {
        assert!(
            native.content.contains(expected),
            "{expected}: {}",
            native.content
        );
    }
    assert!(!native.content.contains("username="));

    // Auto Shadowrocket is mixed; the source UA cannot replace the request UA.
    // Unreachable rules and invalid bases must not be loaded for simple output.
    std::fs::write(
        &external,
        format!(
            "{rules}\nshadowrocket_rule_base=missing.conf\n\
        ruleset=Office,http://127.0.0.1:9/must-not-fetch\n"
        ),
    )
    .unwrap();
    query.target = Some("auto".into());
    query.request_user_agent = Some("Shadowrocket/2.2.80".into());
    query.request_headers = Some([("User-Agent".into(), "Clash/1.0".into())].into());
    let automatic = sub_process(None, query.clone()).await.unwrap();
    assert_eq!(automatic.status_code, 200, "{}", automatic.content);
    assert_eq!(automatic.headers["x-sub-target"], "mixed");
    let links = String::from_utf8(STANDARD.decode(automatic.content.trim()).unwrap()).unwrap();
    assert!(links.starts_with("vmess://"), "{links}");
    assert!(!links.contains("[General]"));
    assert!(!automatic.headers.contains_key("x-sub-ruleset-total"));
    query.request_user_agent = Some("unknown-client".into());
    let unknown = sub_process(None, query.clone()).await.unwrap();
    assert_eq!(unknown.status_code, 400);
    assert_eq!(unknown.content, "Invalid target!");
    std::fs::write(&external, rules).unwrap();
    query.target = Some("clash".into());
    let fixed = sub_process(None, query.clone()).await.unwrap();
    assert_eq!(fixed.status_code, 200, "{}", fixed.content);
    assert_eq!(fixed.headers["x-sub-target"], "clash");

    // Auto new_name overrides the request, including the old ClashR branch.
    query.target = Some("auto".into());
    for (ua, explicit, expected_target, key) in [
        ("ClashForAndroid/1.3.0R", true, "clashr", "Proxy"),
        ("ClashForAndroid/2.0", false, "clash", "proxies"),
    ] {
        query.new_name = Some(explicit);
        query.request_user_agent = Some(ua.into());
        let result = sub_process(None, query.clone()).await.unwrap();
        assert_eq!(result.status_code, 200, "{}", result.content);
        assert_eq!(result.headers["x-sub-target"], expected_target);
        let yaml: serde_yaml::Value = serde_yaml::from_str(&result.content).unwrap();
        assert!(yaml.get(key).is_some(), "{}", result.content);
    }
    query.request_user_agent = Some("Surge/1500".into());
    query.ver = Some(2);
    let surge = sub_process(None, query.clone()).await.unwrap();
    assert_eq!(surge.status_code, 200, "{}", surge.content);
    assert!(surge.content.contains("selection = surge/4"));
    assert!(surge.content.contains("username="));
    query.target = Some("surge".into());
    query.ver = None;
    let surge = sub_process(None, query.clone()).await.unwrap();
    assert_eq!(surge.status_code, 200, "{}", surge.content);
    assert!(surge.content.contains("selection = surge/3"));
    // Upstream Surge3 may omit unsupported nodes; no added strict capability gate.
    assert!(!surge.content.contains("vmess, node.example"));

    query.target = Some("shadowrocket".into());
    std::fs::write(
        &external,
        format!("{rules}\nshadowrocket_rule_base=missing.conf\n"),
    )
    .unwrap();
    let inherited = sub_process(None, query.clone()).await.unwrap();
    assert_eq!(inherited.status_code, 200, "{}", inherited.content);
    assert!(inherited.content.contains("dns-direct-system"));
    let override_base = directory.path().join("custom-shadowrocket.conf");
    std::fs::write(
        &override_base,
        "[General]\ndns-server = https://9.9.9.9/dns-query\n",
    )
    .unwrap();
    std::fs::write(
        &external,
        format!(
            "{rules}\nshadowrocket_rule_base={}\n",
            override_base.display()
        ),
    )
    .unwrap();
    query.ruleset = Some("DIRECT,[]DOMAIN,ignored-query.example".into());
    let overridden = sub_process(None, query.clone()).await.unwrap();
    assert_eq!(overridden.status_code, 200, "{}", overridden.content);
    assert!(overridden.content.contains("https://9.9.9.9/dns-query"));
    assert!(!overridden.content.contains("dns-direct-system"));
    assert!(overridden.content.contains("DOMAIN,google.com,Office"));
    assert!(!overridden.content.contains("ignored-query.example"));
    std::fs::write(&override_base, "{% broken-template %}").unwrap();
    assert_eq!(
        sub_process(None, query.clone()).await.unwrap().status_code,
        500
    );

    // An unloadable external config preserves global settings and chosen target.
    query.config = Some(directory.path().join("missing.ini").display().to_string());
    let global = sub_process(None, query.clone()).await.unwrap();
    assert_eq!(global.status_code, 200, "{}", global.content);
    assert_eq!(global.headers["x-sub-target"], "shadowrocket");
    assert!(global.content.contains("dns-direct-system"));
    {
        let mut global = Settings::current_mut();
        let settings = std::sync::Arc::make_mut(&mut *global);
        settings.clash_base = "embedded://base/missing.yaml".into();
        settings.surge_base = "embedded://base/missing.conf".into();
        settings.shadowrocket_base = "embedded://base/missing.conf".into();
    }
    query.list = Some(true);
    for target in ["shadowrocket", "surge", "clash"] {
        query.target = Some(target.into());
        let list = sub_process(None, query.clone()).await.unwrap();
        assert_eq!(list.status_code, 200, "{target}: {}", list.content);
        assert!(!list.content.contains("[General]"));
        assert!(!list.headers.contains_key("x-sub-ruleset-total"));
    }
    // SSSub is simple but still accepts optional JSON base defaults.
    let json_base = directory.path().join("sssub.json");
    std::fs::write(&json_base, r#"{"test-base":"external"}"#).unwrap();
    std::fs::write(
        &external,
        format!(
            "{rules}\nsssub_rule_base={}\nruleset=Office,http://127.0.0.1:9/must-not-fetch\n",
            json_base.display()
        ),
    )
    .unwrap();
    query.list = Some(false);
    query.target = Some("sssub".into());
    query.config = Some(external.to_str().unwrap().into());
    query.url = Some(format!(
        "ss://{}@node.example:443#ss-test",
        STANDARD.encode("aes-128-gcm:test")
    ));
    let sssub = sub_process(None, query).await.unwrap();
    assert_eq!(sssub.status_code, 200, "{}", sssub.content);
    let json: serde_json::Value = serde_json::from_str(&sssub.content).unwrap();
    assert_eq!(json[0]["test-base"], "external");
    assert!(!sssub.headers.contains_key("x-sub-ruleset-total"));
}
