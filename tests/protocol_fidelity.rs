use mysub::generator::config::formats::quanx::proxy_to_quanx;
use mysub::generator::config::formats::singbox::proxy_to_singbox;
use mysub::generator::config::formats::surge::proxy_to_surge;
use mysub::generator::exports::proxy_to_clash::proxy_to_clash;
use mysub::generator::ruleconvert::ruleset_to_ini::IniDialect;
use mysub::models::ExtraSettings;
use mysub::parser::explodes::explode;
use mysub::parser::explodes::parse_single_node;
use mysub::parser::yaml::clash::parse_clash_yaml;
use mysub::{Proxy, ProxyType};

fn export_clash_node(node: Proxy) -> serde_yaml::Value {
    let mut extra = ExtraSettings::default();
    extra.nodelist = true;
    let output = proxy_to_clash(
        &mut vec![node],
        "{}",
        &mut vec![],
        &vec![],
        false,
        &mut extra,
    )
    .unwrap();
    serde_yaml::from_str(&output).unwrap()
}

#[test]
fn https_yaml_keeps_tls_auth_sni_and_certificate_policy_in_clash_output() {
    let nodes = parse_clash_yaml(
        r#"
proxies:
  - type: http
    name: secure
    server: proxy.example
    port: 8443
    username: account
    password: secret
    tls: true
    sni: tls.example
    skip-cert-verify: false
"#,
    )
    .unwrap();
    assert_eq!(nodes.len(), 1);
    let output = export_clash_node(nodes.into_iter().next().unwrap());
    let proxy = &output["proxies"][0];
    assert_eq!(proxy["type"], "http");
    assert_eq!(proxy["tls"], true);
    assert_eq!(proxy["username"], "account");
    assert_eq!(proxy["password"], "secret");
    assert_eq!(proxy["sni"], "tls.example");
    assert_eq!(proxy["skip-cert-verify"], false);

    for (uri, expected_type, expected_tls) in [
        ("http://account:pw@proxy.example:8080#plain", ProxyType::HTTP, false),
        ("https://account:pw@proxy.example:8443#secure", ProxyType::HTTPS, true),
    ] {
        let node = parse_single_node(uri).expect("standard HTTP proxy URI should parse");
        assert_eq!(node.proxy_type, expected_type);
        assert_eq!(node.tls_secure, expected_tls);
        assert_eq!(node.username.as_deref(), Some("account"));
        assert_eq!(node.password.as_deref(), Some("pw"));
        let output = export_clash_node(node);
        assert_eq!(output["proxies"][0]["tls"], expected_tls);
    }
}

#[test]
fn trojan_uri_keeps_sni_websocket_host_and_path_distinct() {
    let mut node = Proxy::default();
    assert!(explode(
        "trojan://secret@proxy.example:443?type=ws&host=ws.example&sni=tls.example&path=%2Fgateway&allowInsecure=0#node",
        &mut node,
    ));
    assert_eq!(node.proxy_type, ProxyType::Trojan);
    assert_eq!(node.sni.as_deref(), Some("tls.example"));
    assert_eq!(node.host.as_deref(), Some("ws.example"));
    assert_eq!(node.path.as_deref(), Some("/gateway"));

    let output = export_clash_node(node);
    let proxy = &output["proxies"][0];
    assert_eq!(proxy["sni"], "tls.example");
    assert_eq!(proxy["ws-opts"]["path"], "/gateway");
    assert_eq!(proxy["ws-opts"]["headers"]["Host"], "ws.example");
}

#[test]
fn trojan_yaml_keeps_extra_websocket_headers() {
    let nodes = parse_clash_yaml(
        r#"
proxies:
  - type: trojan
    name: secure-ws
    server: proxy.example
    port: 443
    password: secret
    sni: tls.example
    network: ws
    ws-opts:
      path: /gateway
      headers:
        Host: ws.example
        X-Route: edge-a
"#,
    )
    .unwrap();
    let node = nodes.into_iter().next().unwrap();
    assert_eq!(node.host.as_deref(), Some("ws.example"));
    assert_eq!(
        node.ws_headers.as_ref().and_then(|headers| headers.get("X-Route")),
        Some(&"edge-a".to_string())
    );

    let output = export_clash_node(node);
    let headers = &output["proxies"][0]["ws-opts"]["headers"];
    assert_eq!(headers["Host"], "ws.example");
    assert_eq!(headers["X-Route"], "edge-a");
}

#[test]
fn hysteria2_uri_keeps_obfuscation_type_and_password() {
    let mut node = Proxy::default();
    assert!(explode(
        "hy2://credential@proxy.example:443?obfs=salamander&obfs-%70assword=obfs%2Fvalue",
        &mut node,
    ));
    assert_eq!(node.proxy_type, ProxyType::Hysteria2);
    assert_eq!(node.obfs.as_deref(), Some("salamander"));
    assert_eq!(node.obfs_param.as_deref(), Some("obfs/value"));

    let mut extra = ExtraSettings::default();
    extra.nodelist = true;
    let output = proxy_to_singbox(&mut vec![node], "", &mut vec![], &vec![], &mut extra).unwrap();
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(json["outbounds"][0]["obfs"]["type"], "salamander");
    assert_eq!(json["outbounds"][0]["obfs"]["password"], "obfs/value");
}

#[tokio::test]
async fn quantumult_x_preserves_default_and_explicit_https_verification() {
    let render = |allow_insecure| async move {
        let node = Proxy {
            remark: "https-node".into(),
            hostname: "proxy.example".into(),
            port: 443,
            proxy_type: ProxyType::HTTPS,
            tls_secure: true,
            allow_insecure,
            username: Some("account".into()),
            password: Some("secret".into()),
            server_name: Some("tls.example".into()),
            ..Default::default()
        };
        let mut extra = ExtraSettings::default();
        extra.nodelist = true;
        proxy_to_quanx(&mut vec![node], "", &mut vec![], &vec![], &mut extra)
            .await
            .unwrap()
    };

    let default = render(None).await;
    assert!(default.contains("tls-host=tls.example"));
    assert!(!default.contains("tls-verification="));

    let secure = render(Some(false)).await;
    assert!(secure.contains("tls-verification=true"));

    let insecure = render(Some(true)).await;
    assert!(insecure.contains("tls-verification=false"));
}

#[tokio::test]
async fn quantumult_x_rejects_unrepresentable_trojan_websocket_headers() {
    let node = Proxy {
        remark: "trojan-ws".into(),
        hostname: "proxy.example".into(),
        port: 443,
        proxy_type: ProxyType::Trojan,
        tls_secure: true,
        transfer_protocol: Some("ws".into()),
        host: Some("ws.example".into()),
        path: Some("/gateway".into()),
        ws_headers: Some([("X-Route".into(), "edge-a".into())].into()),
        password: Some("secret".into()),
        ..Default::default()
    };
    let mut extra = ExtraSettings::default();
    extra.nodelist = true;
    let error = proxy_to_quanx(&mut vec![node], "", &mut vec![], &vec![], &mut extra)
        .await
        .unwrap_err();
    assert_eq!(extra.report.skipped.get("TROJAN_WS_HEADERS"), Some(&1));
    assert!(error.contains("No supported Quantumult X nodes"));
}

#[tokio::test]
async fn quantumult_x_keeps_trojan_sni_websocket_host_and_path() {
    let node = Proxy {
        remark: "trojan-ws".into(),
        hostname: "proxy.example".into(),
        port: 443,
        proxy_type: ProxyType::Trojan,
        tls_secure: true,
        transfer_protocol: Some("ws".into()),
        host: Some("ws.example".into()),
        path: Some("/gateway".into()),
        sni: Some("tls.example".into()),
        password: Some("credential".into()),
        ..Default::default()
    };
    let mut extra = ExtraSettings::default();
    extra.nodelist = true;
    let output = proxy_to_quanx(&mut vec![node], "", &mut vec![], &vec![], &mut extra)
        .await
        .unwrap();
    assert!(output.contains("tls-host=tls.example"));
    assert!(output.contains("obfs-host=ws.example"));
    assert!(output.contains("obfs-uri=/gateway"));
}

#[tokio::test]
async fn native_export_skips_one_incompatible_node_or_fails_in_strict_mode() {
    for (dialect, incompatible, code) in [
        (IniDialect::Surfboard, "https://unsupported.example:443#Middle", "SURFBOARD_HTTPS_PROXY"),
        (IniDialect::Surge(3), "trojan://fixture@unsupported.example:443#Middle", "SURGE_LEGACY_TROJAN"),
    ] {
        let nodes = [
            "http://eligible.example:8080#First",
            incompatible,
            "http://eligible.example:8081#Last",
        ].map(|uri| parse_single_node(uri).unwrap());
        let mut settings = ExtraSettings::default();
        settings.nodelist = true;
        let output = proxy_to_surge(
            &mut nodes.to_vec(), "", &mut vec![], &vec![], dialect, &mut settings,
        ).await.unwrap();
        assert!(output.contains("First ="));
        assert!(output.contains("Last ="));
        assert!(!output.contains("Middle"));
        assert_eq!(settings.report.skipped.get(code), Some(&1));
        settings.strict_export = true;
        let error = proxy_to_surge(
            &mut nodes.to_vec(), "", &mut vec![], &vec![], dialect, &mut settings,
        ).await.unwrap_err();
        assert!(error.contains(code));
        assert!(!error.contains("unsupported.example"));
    }
}
