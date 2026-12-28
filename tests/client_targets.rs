use base64::{engine::general_purpose::STANDARD, Engine};
use mysub::api::sub::{sub_process, SubconverterQuery};
use mysub::Settings;

// Sequential because Settings is process-global; all inputs are local.
#[tokio::test]
async fn shadowrocket_auto_uses_the_standard_clash_pipeline() {
    let _ = env_logger::builder().is_test(true).try_init();

    let yaml_defaults = Settings::load_from_content("common: {}\n", "pref.yaml")
        .await
        .unwrap();
    let toml_defaults = Settings::load_from_content("", "pref.toml").await.unwrap();
    let ini_defaults = Settings::load_from_content("", "pref.ini").await.unwrap();
    for settings in [&yaml_defaults, &toml_defaults, &ini_defaults] {
        assert!(!settings.enable_insert);
        assert!(!settings.prepend_insert);
        assert!(!settings.write_managed_config);
        assert!(!settings.surge_resolve_hostname);
        assert!(!settings.remove_emoji);
        assert!(settings.filter_deprecated);
        assert!(settings.append_userinfo);
        assert!(settings.clash_use_new_field);
        assert!(!settings.script_clean_context);
        assert_eq!(settings.max_concur_threads, 4);
        assert_eq!(settings.listen_address, "127.0.0.1");
        assert_eq!(settings.listen_port, 25500);
        assert_eq!(settings.update_interval, 86400);
        assert_eq!(settings.proxy_config, "SYSTEM");
        assert_eq!(settings.proxy_ruleset, "SYSTEM");
        assert_eq!(settings.proxy_subscription, "NONE");
    }

    for (path, content) in [
        (
            "pref.yaml",
            "common: {}\nadvanced:\n  max_concurrent_threads: 0\n",
        ),
        ("pref.toml", "[advanced]\nmax_concurrent_threads = 0\n"),
        ("pref.ini", "[advanced]\nmax_concurrent_threads=0\n"),
    ] {
        let error = Settings::load_from_content(content, path)
            .await
            .expect_err(path);
        assert!(
            error.to_string().contains("max_concurrent_threads"),
            "{path}: {error}"
        );
    }
    for (path, content) in [
        (
            "pref.yaml",
            "common: {}\nadvanced:\n  max_concurrent_threads: invalid\n",
        ),
        (
            "pref.toml",
            "[advanced]\nmax_concurrent_threads = \"invalid\"\n",
        ),
        ("pref.ini", "[advanced]\nmax_concurrent_threads=invalid\n"),
    ] {
        let error = Settings::load_from_content(content, path)
            .await
            .expect_err(path);
        assert!(
            error.to_string().contains("max_concurrent_threads"),
            "{path}: {error}"
        );
    }
    let configured_ini =
        Settings::load_from_content("[advanced]\nmax_concurrent_threads=7\n", "pref.ini")
            .await
            .unwrap();
    assert_eq!(configured_ini.max_concur_threads, 7);
    let shipped_ini = Settings::load_from_content(
        include_str!("../base/config/my-sub-pref.ini"),
        "my-sub-pref.ini",
    )
    .await
    .unwrap();
    assert!(shipped_ini.append_userinfo);
    assert!(!shipped_ini.filter_deprecated);
    assert!(shipped_ini.clash_use_new_field);
    assert!(shipped_ini.singbox_add_clash_modes);
    assert_eq!(shipped_ini.max_concur_threads, 4);

    mysub::update_settings_from_content(include_str!("../base/config/my-sub-pref.ini"))
        .await
        .unwrap();
    let directory = tempfile::tempdir().unwrap();
    {
        let mut global = Settings::current_mut();
        let settings = std::sync::Arc::make_mut(&mut *global);
        settings.pref_path = "test-in-memory".into();
        settings.reload_conf_on_request = false;
        settings.base_path = directory.path().to_str().unwrap().into();
        settings.clash_base = "embedded://base/base/clash.yaml".into();
        settings.clash_use_new_field = true;
    }
    let external = directory.path().join("external.ini");
    let rules = "[custom]\nenable_rule_generator=true\noverwrite_original_rules=true\n\
        custom_proxy_group=Office`select`.*\nruleset=Office,[]DOMAIN,google.com\n\
        ruleset=DIRECT,[]FINAL\n\n[template]\ndns_proxy_group=Office\n";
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
        target: Some("clash".into()),
        url: Some(source),
        config: Some(external.to_str().unwrap().into()),
        new_name: Some(true),
        ..Default::default()
    };

    let fixed = sub_process(None, query.clone()).await.unwrap();
    assert_eq!(fixed.status_code, 200, "{}", fixed.content);
    let yaml: serde_yaml::Value = serde_yaml::from_str(&fixed.content).unwrap();
    assert_eq!(yaml["mode"], "rule");
    assert_eq!(
        yaml["dns"]["nameserver"][0],
        "https://1.1.1.1/dns-query#Office"
    );
    assert_eq!(yaml["proxies"][0]["type"], "vmess");
    assert!(yaml["proxies"][0].get("ws-opts").is_some());
    assert_eq!(yaml["proxies"][0]["server"], "node.example");
    assert_eq!(yaml["proxies"][0]["tls"], true);
    assert_eq!(
        yaml["proxies"][0]["ws-opts"]["headers"]["Host"],
        "ws.example"
    );
    assert_eq!(yaml["proxies"][0]["ws-opts"]["path"], "/socket");
    assert_eq!(
        yaml["proxy-groups"][0]["proxies"][0],
        yaml["proxies"][0]["name"]
    );
    assert_eq!(yaml["rules"][0], "DOMAIN,google.com,Office");
    assert_eq!(yaml["rules"][1], "MATCH,DIRECT");

    // Shadowrocket is a client identity, not a format. Auto resolves to Clash;
    // source-fetch headers must not replace the original downloading client's UA.
    query.target = Some("auto".into());
    query.request_user_agent =
        Some("Shadowrocket/3378 CFNetwork/3826.600.41.2.1 Darwin/24.6.0 iPhone11,8".into());
    query.request_headers = Some([("User-Agent".into(), "Clash/1.0".into())].into());
    let selection = serde_json::to_value(query.resolve_target().unwrap()).unwrap();
    assert_eq!(selection["target"], "clash");
    assert_eq!(selection["targetSource"], "user-agent");
    assert_eq!(selection["clientName"], "Shadowrocket");
    assert_eq!(selection["clientVersion"], "3378");
    assert!(selection["surgeVersion"].is_null());

    let automatic = sub_process(None, query.clone()).await.unwrap();
    assert_eq!(automatic.status_code, 200, "{}", automatic.content);
    assert_eq!(automatic.headers["x-sub-target"], "clash");
    assert_eq!(automatic.content_type, "application/yaml");
    assert_eq!(automatic.content, fixed.content);
    assert_eq!(automatic.headers["x-sub-ruleset-total"], "2");

    query.request_user_agent = Some("mihomo/1.19".into());
    let mihomo = sub_process(None, query.clone()).await.unwrap();
    assert_eq!(mihomo.status_code, 200, "{}", mihomo.content);
    assert_eq!(mihomo.headers["x-sub-target"], "clash");
    let mihomo_yaml: serde_yaml::Value = serde_yaml::from_str(&mihomo.content).unwrap();
    assert!(mihomo_yaml["proxies"][0].get("ws-opts").is_some());

    query.request_user_agent = Some("Stash/3.3.3 Clash/1.9.0".into());
    let stash = sub_process(None, query.clone()).await.unwrap();
    assert_eq!(stash.status_code, 200, "{}", stash.content);
    let stash_yaml: serde_yaml::Value = serde_yaml::from_str(&stash.content).unwrap();
    assert_eq!(
        stash_yaml["proxy-groups"][0]["proxies"][0],
        stash_yaml["proxies"][0]["name"]
    );

    // Template context sees the effective target, so configurations only need
    // the generic Clash branch.
    query.request_user_agent =
        Some("Shadowrocket/3378 CFNetwork/3826.600.41.2.1 Darwin/24.6.0 iPhone11,8".into());
    let conditional = "[custom]\nenable_rule_generator=true\noverwrite_original_rules=true\n\
        {% if request.target == \"clash\" %}\n\
        custom_proxy_group=Office`select`.*\n\
        ruleset=Office,[]DOMAIN,google.com\n{% endif %}\n\
        ruleset=DIRECT,[]FINAL\nrename=office-test@{{ request.target }}\n\n\
        [template]\ndns_proxy_group=Office\n";
    std::fs::write(&external, conditional).unwrap();
    let conditional = sub_process(None, query.clone()).await.unwrap();
    assert_eq!(conditional.status_code, 200, "{}", conditional.content);
    assert_eq!(conditional.headers["x-sub-target"], "clash");
    let yaml: serde_yaml::Value = serde_yaml::from_str(&conditional.content).unwrap();
    assert_eq!(yaml["proxy-groups"][0]["name"], "Office");
    assert_eq!(yaml["rules"][0], "DOMAIN,google.com,Office");
    assert_eq!(yaml["proxies"][0]["name"], "clash");

    // The removed dedicated target is rejected instead of silently selecting a
    // second exporter.
    query.target = Some("shadowrocket".into());
    assert_eq!(
        sub_process(None, query.clone()).await.unwrap().status_code,
        400
    );

    // Node-list mode remains a complete, explicit Clash mode and skips bases
    // and rule generation.
    query.target = Some("auto".into());
    query.list = Some(true);
    let list = sub_process(None, query).await.unwrap();
    assert_eq!(list.status_code, 200, "{}", list.content);
    let list_yaml: serde_yaml::Value = serde_yaml::from_str(&list.content).unwrap();
    assert_eq!(list_yaml.as_mapping().unwrap().len(), 1);
    assert_eq!(list_yaml["proxies"][0]["type"], "vmess");
    assert!(!list.headers.contains_key("x-sub-ruleset-total"));
}
