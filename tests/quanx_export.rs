use libsubconverter::generator::config::formats::quanx::proxy_to_quanx;
use libsubconverter::models::{ExtraSettings, ProxyGroupConfig, ProxyGroupType};
use libsubconverter::{Proxy, ProxyType};

fn nodes() -> Vec<Proxy> {
    vec![Proxy {
        remark: "HK fixture".into(),
        hostname: "node.example".into(),
        port: 443,
        proxy_type: ProxyType::Shadowsocks,
        encrypt_method: Some("aes-128-gcm".into()),
        password: Some("test-only".into()),
        ..Default::default()
    }]
}

const NATIVE: &str = "[general]\nserver_check_timeout = 5000\n\
    [server_remote]\nhttps://sub.example/phone?target=quanx&list=true, tag=Nodes\n\
    [policy]\nstatic=Select, resource-tag-regex=^Nodes$, img-url=https://icons.example/select.png\n\
    static=Native Only, Select\n\
    [filter_remote]\nhttps://rules.example/list?format=quanx, force-policy=Select, enabled=true\n\
    FILTER_REGION, force-policy=direct, inserted-resource=false, enabled=true\n\
    [filter_local]\nhost, local.example, direct\nfinal, Select\n";

#[tokio::test]
async fn native_resources_and_policies_survive_without_static_node_duplication() {
    let output = proxy_to_quanx(
        &mut nodes(),
        NATIVE,
        &mut vec![],
        &vec![],
        &mut ExtraSettings::default(),
    )
    .await
    .unwrap();
    assert!(output.contains("static=Select, resource-tag-regex=^Nodes$"));
    assert!(output.contains("static=Native Only, Select"));
    assert!(output
        .contains("https://rules.example/list?format=quanx, force-policy=Select, enabled=true"));
    assert!(output
        .contains("FILTER_REGION, force-policy=direct, inserted-resource=false, enabled=true"));
    assert!(output.contains("final, Select"));
    assert!(!output.contains("[server_local]"));
    assert!(!output.contains("node.example"));
    let inline = proxy_to_quanx(
        &mut nodes(),
        &format!("{NATIVE}\n[server_local]\n"),
        &mut vec![],
        &vec![],
        &mut ExtraSettings::default(),
    )
    .await
    .unwrap();
    assert!(inline.contains("[server_local]"));
    assert!(inline.contains("shadowsocks = node.example:443"));
    assert!(inline.contains("[server_remote]"));
}

#[tokio::test]
async fn generated_groups_replace_native_policies_and_inherit_only_icons() {
    let groups = vec![ProxyGroupConfig {
        name: "Select".into(),
        group_type: ProxyGroupType::Select,
        proxies: vec![".*".into()],
        ..Default::default()
    }];
    let output = proxy_to_quanx(
        &mut nodes(),
        &format!("{NATIVE}\n[server_local]\n"),
        &mut vec![],
        &groups,
        &mut ExtraSettings::default(),
    )
    .await
    .unwrap();
    assert!(output.contains("static=Select, HK fixture, img-url=https://icons.example/select.png"));
    assert!(!output.contains("static=Native Only"));
    assert!(!output.contains("resource-tag-regex"));
}

#[tokio::test]
async fn node_list_skips_full_template_and_reports_empty_unsupported_output() {
    let mut extra = ExtraSettings {
        nodelist: true,
        ..Default::default()
    };
    let output = proxy_to_quanx(
        &mut nodes(),
        "not an INI base",
        &mut vec![],
        &vec![],
        &mut extra,
    )
    .await
    .unwrap();
    assert!(output.starts_with("shadowsocks = node.example:443"));
    assert!(!output.contains("["));
    let mut unsupported = vec![Proxy {
        proxy_type: ProxyType::WireGuard,
        ..Default::default()
    }];
    assert!(
        proxy_to_quanx(&mut unsupported, "", &mut vec![], &vec![], &mut extra,)
            .await
            .unwrap_err()
            .contains("No supported Quantumult X nodes")
    );
}

#[tokio::test]
async fn invalid_bases_and_node_resource_urls_fail_conversion() {
    for base in [
        "not an INI base",
        "[server_remote]\nNone, tag=Nodes\n",
        "[server_remote]\nfile:///nodes.txt, tag=Nodes\n",
    ] {
        assert!(
            proxy_to_quanx(
                &mut nodes(),
                base,
                &mut vec![],
                &vec![],
                &mut ExtraSettings::default(),
            )
            .await
            .is_err(),
            "{base}"
        );
    }
}
