use mysub::generator::config::formats::quanx::proxy_to_quanx;
use mysub::models::{ExtraSettings, ProxyGroupConfig, ProxyGroupType, QuanxNodeDelivery};
use mysub::{Proxy, ProxyType};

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
    [server_local]\n\
    [filter_local]\nhost, local.example, direct\nfinal, Select\n";

#[tokio::test]
async fn native_resources_and_policies_survive_without_static_node_duplication() {
    let output = proxy_to_quanx(
        &mut nodes(),
        NATIVE,
        &mut vec![],
        &vec![],
        &mut ExtraSettings {
            quanx_node_delivery: QuanxNodeDelivery::Remote,
            ..Default::default()
        },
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
    assert!(output.contains("[server_local]\n\n[filter_local]"));
    assert!(!output.contains("[rewrite_local]"));
    assert!(!output.contains("node.example"));
    let inline = proxy_to_quanx(
        &mut nodes(),
        NATIVE,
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
async fn native_policy_exclusions_remove_only_explicit_references() {
    let base = "\
[policy]\n\
static=Keep, direct, Drop Me, Other, img-url=https://example.com/Icon.png\n\
static=Drop Me, direct\n\
static=Other, proxy\n\
[filter_local]\n\
host, remove.example, Drop Me\n\
host, keep.example, Other\n\
final, Keep\n\
[filter_remote]\n\
https://rules.example/forced, force-policy=Drop Me, opt-parser=false, enabled=true\n\
https://rules.example/parser#policy=Drop%20Me, opt-parser=true, enabled=false\n\
https://rules.example/mapped#pset=^IP$@Drop%20Me, opt-parser=true, enabled=false\n\
https://rules.example/retained#policy=Other, opt-parser=true, enabled=false\n\
";
    let mut extra = ExtraSettings {
        quanx_excluded_proxy_groups: ["Drop Me".to_string()].into(),
        ..Default::default()
    };
    let output = proxy_to_quanx(&mut nodes(), base, &mut vec![], &vec![], &mut extra)
        .await
        .unwrap();
    assert!(output.contains("static=Keep, direct, Other, img-url=https://example.com/Icon.png"));
    assert!(output.contains("host, keep.example, Other\nfinal, Keep"));
    assert!(output
        .contains("https://rules.example/retained#policy=Other, opt-parser=true, enabled=false"));
    for removed in ["Drop Me", "remove.example", "/forced", "/parser", "/mapped"] {
        assert!(!output.contains(removed), "{removed}");
    }

    let mixed = format!(
        "{base}https://rules.example/mixed#pset=^IP$@Drop%20Me+^Other$@Other, opt-parser=true\n"
    );
    assert!(
        proxy_to_quanx(&mut nodes(), &mixed, &mut vec![], &vec![], &mut extra)
            .await
            .unwrap_err()
            .contains("both excluded and retained")
    );
    let invalid_final = base.replace("final, Keep", "final, Drop Me");
    assert!(proxy_to_quanx(
        &mut nodes(),
        &invalid_final,
        &mut vec![],
        &vec![],
        &mut extra
    )
    .await
    .unwrap_err()
    .contains("Cannot exclude the Quantumult X final policy"));
}

#[tokio::test]
async fn native_policies_are_preserved_without_generated_group_overrides() {
    let groups = vec![ProxyGroupConfig {
        name: "Select".into(),
        group_type: ProxyGroupType::Select,
        proxies: vec![".*".into()],
        ..Default::default()
    }];
    let output = proxy_to_quanx(
        &mut nodes(),
        NATIVE,
        &mut vec![],
        &groups,
        &mut ExtraSettings::default(),
    )
    .await
    .unwrap();
    assert!(output.contains(
        "static=Select, resource-tag-regex=^Nodes$, img-url=https://icons.example/select.png"
    ));
    assert!(output.contains("static=Native Only, Select"));
    assert!(!output.contains("static=Select, HK fixture"));
}

#[tokio::test]
async fn node_list_skips_full_template_and_reports_empty_unsupported_output() {
    let mut extra = ExtraSettings {
        nodelist: true,
        quanx_node_delivery: QuanxNodeDelivery::Remote,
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

    let mut remote = ExtraSettings {
        quanx_node_delivery: QuanxNodeDelivery::Remote,
        ..Default::default()
    };
    for (base, expected) in [
        (
            "[server_remote]\n[server_local]\n",
            "requires a [server_remote] URL",
        ),
        (
            "[server_remote]\nNone, tag=Nodes\n[server_local]\n",
            "requires an absolute HTTP(S) URL",
        ),
        (
            "[server_remote]\nhttps://sub.example/nodes\n",
            "requires a [server_local] section",
        ),
    ] {
        let error = proxy_to_quanx(&mut nodes(), base, &mut vec![], &vec![], &mut remote)
            .await
            .unwrap_err();
        assert!(error.contains(expected), "{error}");
    }
}
