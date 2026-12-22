use mysub::generator::exports::proxy_to_clash::proxy_to_clash;
use mysub::interfaces::subconverter::RuleBases;
use mysub::models::ExtraSettings;
use mysub::rulesets::ruleset::refresh_rulesets;
use mysub::settings::external::external_struct::ExternalSettings;
use mysub::{Proxy, ProxyType, SubconverterTarget, TemplateArgs};
use serde_yaml::Value;

fn domain_group<'a>(rules: &[&'a str], host: &str) -> &'a str {
    for rule in rules {
        let parts: Vec<_> = rule.split(',').collect();
        let matched = match parts[0] {
            "DOMAIN" => host == parts[1],
            "DOMAIN-SUFFIX" => host == parts[1] || host.ends_with(&format!(".{}", parts[1])),
            "DOMAIN-KEYWORD" => host.contains(parts[1]),
            "MATCH" => return parts[1],
            _ => false,
        };
        if matched {
            return parts[2];
        }
    }
    panic!("No fallback for {host}")
}

#[tokio::test]
async fn office_routes_business_and_domestic_traffic_before_proxy_fallback() {
    let mut args = TemplateArgs::default();
    args.request_params.target = Some("clash".into());
    let profile = ExternalSettings::load_from_file("embedded://base/config/office.ini", &args)
        .await
        .unwrap();
    assert_eq!(profile.enable_rule_generator, Some(true));
    assert_eq!(profile.overwrite_original_rules, Some(true));
    assert_eq!(profile.add_emoji, Some(false));
    assert_eq!(profile.remove_old_emoji, Some(false));
    assert!(profile
        .custom_rulesets
        .iter()
        .all(|ruleset| ruleset.url.starts_with("embedded://") || ruleset.url.starts_with("[]")));
    assert!(!profile
        .custom_rulesets
        .iter()
        .any(|ruleset| ruleset.url.contains("icloud")));
    let mut content = Vec::new();
    let report = refresh_rulesets(&profile.custom_rulesets, &mut content).await;
    assert_eq!(report.fetch_fail, 0, "{:?}", report.failed_urls);
    assert_eq!(
        report.fetch_ok + report.inline,
        profile.custom_rulesets.len()
    );
    args.local_vars = profile.tpl_args.unwrap_or_default();
    let base = RuleBases {
        clash_rule_base: profile.clash_rule_base,
        ..Default::default()
    }
    .get_base_content(&SubconverterTarget::Clash, Some(&args))
    .await
    .unwrap();
    let mut nodes: Vec<_> = ["香港 Emby", "新加坡 免流", "🇸🇬 免费", "德国 - test"]
        .into_iter()
        .map(|name| Proxy {
            remark: name.into(),
            hostname: "127.0.0.1".into(),
            port: 65534,
            proxy_type: ProxyType::Shadowsocks,
            encrypt_method: Some("aes-128-gcm".into()),
            password: Some("test-only".into()),
            ..Default::default()
        })
        .collect();
    let output = proxy_to_clash(
        &mut nodes,
        &base,
        &mut content,
        &profile.custom_proxy_groups,
        false,
        &mut ExtraSettings {
            enable_rule_generator: true,
            overwrite_original_rules: true,
            ..Default::default()
        },
    )
    .unwrap();
    let yaml: Value = serde_yaml::from_str(&output).unwrap();
    let rules: Vec<_> = yaml["rules"]
        .as_sequence()
        .unwrap()
        .iter()
        .map(|rule| rule.as_str().unwrap())
        .collect();
    assert!(rules.ends_with(&[
        "GEOSITE,geolocation-cn,墙内",
        "GEOIP,CN,墙内,no-resolve",
        "MATCH,墙外"
    ]));
    for (host, group) in [
        ("printer.lan", "DIRECT"),
        ("www.tiktok.com", "TikTok"),
        ("seller.tiktokshopglobalselling.com", "TikTokShop"),
        ("chatgpt.com", "AI 服务"),
        ("perplexity.ai", "AI 服务"),
        ("line.me", "社交平台"),
        ("zalo.me", "社交平台"),
        ("whatsapp.com", "社交平台"),
        ("download.microsoft.com", "墙内"),
        ("onedrive.live.com", "墙内"),
        ("spoprod-a.akamaihd.net", "墙内"),
        ("www.example.cn", "墙内"),
        ("ip.fm", "墙外"),
        ("t.me", "墙外"),
        ("youtube.com", "墙外"),
    ] {
        assert_eq!(domain_group(&rules, host), group, "{host}");
    }
    let groups = yaml["proxy-groups"].as_sequence().unwrap();
    let group = |name: &str| groups.iter().find(|group| group["name"] == name).unwrap();
    for (name, first) in [
        ("墙外", "主要轮换"),
        ("墙内", "DIRECT"),
        ("TikTok", "东亚轮换"),
        ("TikTokShop", "DIRECT"),
        ("社交平台", "墙外"),
        ("AI 服务", "东亚轮换"),
    ] {
        assert_eq!(group(name)["proxies"][0], first, "{name}");
    }
    assert_eq!(group("TikTokShop")["proxies"][1], "TikTok");
    assert!(group("AI 服务")["proxies"]
        .as_sequence()
        .unwrap()
        .iter()
        .any(|proxy| proxy.as_str() == Some("墙外")));
    assert!(group("AI 服务")["icon"]
        .as_str()
        .unwrap()
        .ends_with("/ChatGPT.png"));
    assert_eq!(
        group("TikTok")["proxies"],
        serde_yaml::to_value([
            "东亚轮换",
            "东亚测速",
            "主要轮换",
            "主要测速",
            "香港轮换",
            "香港测速",
            "新加坡轮换",
            "新加坡测速",
            "墙外",
            "墙内",
            "手动选择",
            "新加坡 免流",
            "🇸🇬 免费"
        ])
        .unwrap()
    );
    for region in ["主要", "香港", "东亚", "新加坡"] {
        assert_eq!(group(&format!("{region}测速"))["type"], "url-test");
        assert_eq!(group(&format!("{region}轮换"))["type"], "fallback");
    }
    assert_eq!(
        group("香港轮换")["proxies"],
        serde_yaml::to_value(["香港 Emby"]).unwrap()
    );
    assert_eq!(
        group("东亚轮换")["proxies"],
        serde_yaml::to_value(["新加坡 免流", "🇸🇬 免费"]).unwrap()
    );
    for region in ["日本", "台湾", "美国"] {
        for mode in ["测速", "轮换"] {
            let name = format!("{region}{mode}");
            assert!(groups.iter().all(|group| group["name"] != name.as_str()));
            assert!(group("墙外")["proxies"]
                .as_sequence()
                .unwrap()
                .iter()
                .all(|member| member != name.as_str()));
        }
    }
    assert!(groups.iter().all(|group| group["icon"].as_str().is_some()));
    assert_eq!(yaml["mode"], "rule");
    assert_eq!(yaml["dns"]["respect-rules"], true);
    assert_eq!(yaml["dns"]["enhanced-mode"], "fake-ip");
    assert_eq!(
        yaml["dns"]["direct-nameserver"][0],
        "https://223.5.5.5/dns-query#DIRECT"
    );
    assert_eq!(
        yaml["dns"]["nameserver"][0],
        "https://1.1.1.1/dns-query#墙外"
    );
    assert!(yaml.get("x-subconverter").is_none());
}
