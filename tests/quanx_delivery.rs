use base64::{engine::general_purpose::STANDARD, Engine};
use libsubconverter::api::sub::{sub_process, SubconverterQuery};
use libsubconverter::Settings;

#[tokio::test]
async fn full_config_references_the_same_delivery_and_list_keeps_node_conversion() {
    libsubconverter::update_settings_from_content(include_str!("../base/config/my-sub-pref.ini"))
        .await
        .unwrap();
    {
        let mut current = Settings::current_mut();
        let settings = std::sync::Arc::make_mut(&mut *current);
        settings.pref_path = "test-in-memory".into();
        settings.reload_conf_on_request = false;
    }
    let credentials = STANDARD.encode("aes-128-gcm:test-only");
    let source = format!(
        "ss://{credentials}@hk.example:443#HK-test|ss://{credentials}@jp.example:443#JP-test"
    );
    let query = SubconverterQuery {
        target: Some("auto".into()),
        request_user_agent: Some("Quantumult%20X/1.8.1".into()),
        url: Some(source.clone()),
        config: Some("embedded://base/config/main.ini".into()),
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
        .contains("https://sub.example/phone?target=quanx&list=true, tag=MySub Nodes"));
    assert!(!full.content.contains("hk.example"));
    assert!(!full.content.contains("jp.example"));
    assert!(!full.headers.contains_key("x-sub-ruleset-total"));
    let resource = full
        .content
        .lines()
        .find_map(|line| {
            let (resource, _) = line.split_once(", tag=MySub Nodes")?;
            Some(resource)
        })
        .unwrap();
    let resource_url = url::Url::parse(resource).unwrap();
    let params: std::collections::HashMap<_, _> = resource_url.query_pairs().collect();
    let list = SubconverterQuery {
        target: params.get("target").map(ToString::to_string),
        list: params.get("list").map(|value| value.parse().unwrap()),
        request_user_agent: None,
        ..query.clone()
    };
    let nodes = sub_process(Some(resource_url.to_string()), list)
        .await
        .unwrap();
    assert_eq!(nodes.status_code, 200, "{}", nodes.content);
    assert!(nodes.content.contains("shadowsocks = hk.example:443"));
    assert!(nodes.content.contains("tag=Converted-test"));
    assert!(!nodes.content.contains("["));
    assert!(!nodes.headers.contains_key("x-sub-ruleset-total"));

    let mut universal = query.clone();
    universal.config = Some("embedded://base/config/universal.ini".into());
    let universal = sub_process(Some("https://sub.example/phone".into()), universal)
        .await
        .unwrap();
    assert_eq!(universal.status_code, 200, "{}", universal.content);
    assert_eq!(universal.headers["x-sub-target"], "quanx");
    assert!(universal
        .content
        .contains("https://sub.example/phone?target=quanx&list=true, tag=MySub Nodes"));
    assert!(universal.content.contains("final, Global"));
    for personal in [
        "static=Audits,",
        "static=Taiwan,",
        "host-suffix, tw, Taiwan",
        "proxy_provider_block.list",
        "tag=IP Attribution",
        "tag=BoxJS, path=^/",
    ] {
        assert!(full.content.contains(personal), "{personal}");
        assert!(!universal.content.contains(personal), "{personal}");
    }

    assert!(universal.content.contains("[http_backend]"));

    // A standalone /sub URL must retain its source, Config and transformations.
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
