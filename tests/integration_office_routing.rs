use mysub::interfaces::subconverter::{subconverter, RuleBases, SubconverterConfigBuilder};
use mysub::settings::external::external_struct::ExternalSettings;
use mysub::{SubconverterTarget, TemplateArgs};
use serde_yaml::Value;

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
    assert!(!profile
        .custom_rulesets
        .iter()
        .any(|ruleset| ruleset.url.contains("icloud")));
    args.local_vars = profile.tpl_args.unwrap_or_default();
    let mut builder = SubconverterConfigBuilder::new();
    builder
        .target(SubconverterTarget::Clash)
        .urls_from_str(
            "ss://YWVzLTEyOC1nY206Zml4dHVyZQ@hk.example:443#香港 Emby|\
             ss://YWVzLTEyOC1nY206Zml4dHVyZQ@sg.example:443#新加坡 免流|\
             ss://YWVzLTEyOC1nY206Zml4dHVyZQ@free.example:443#🇸🇬 免费|\
             ss://YWVzLTEyOC1nY206Zml4dHVyZQ@de.example:443#德国 - test",
        )
        .ruleset_configs(profile.custom_rulesets.clone())
        .proxy_groups(profile.custom_proxy_groups.clone())
        .enable_rule_generator(true)
        .overwrite_original_rules(true)
        .clash_new_field_name(true)
        .rule_bases(RuleBases {
            clash_rule_base: profile.clash_rule_base.clone(),
            ..Default::default()
        })
        .template_args(args)
        .append_info(false);
    let result = subconverter(builder.build().unwrap()).await.unwrap();
    let yaml: Value = serde_yaml::from_str(&result.content).unwrap();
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
    let providers = yaml["rule-providers"].as_mapping().unwrap();
    let provider_deliveries: Vec<_> = rules
        .iter()
        .filter_map(|rule| {
            let parts: Vec<_> = rule.split(',').collect();
            if parts.len() < 3 || parts[0] != "RULE-SET" {
                return None;
            }
            let provider = providers.get(Value::String(parts[1].to_owned()))?;
            Some((provider["url"].as_str()?, parts[2]))
        })
        .collect();
    let expected_remote: Vec<_> = profile
        .custom_rulesets
        .iter()
        .filter_map(|ruleset| {
            let url = ruleset
                .url
                .strip_prefix("clash-classic:")
                .unwrap_or(&ruleset.url);
            url.starts_with("https://")
                .then_some((url, ruleset.group.as_str()))
        })
        .collect();
    assert_eq!(provider_deliveries, expected_remote);
    for (url_suffix, policy) in [
        ("/OpenAI/OpenAI.list", "AI 服务"),
        ("/Gemini/Gemini.list", "AI 服务"),
        ("/Claude/Claude.list", "AI 服务"),
        ("/Zalo/Zalo.list", "社交平台"),
        ("/Line/Line.list", "社交平台"),
        ("/Whatsapp/Whatsapp.list", "社交平台"),
        ("/OneDrive/OneDrive.list", "墙内"),
        ("/China/China.list", "墙内"),
    ] {
        assert!(
            expected_remote
                .iter()
                .any(|(url, group)| url.ends_with(url_suffix) && *group == policy),
            "missing {url_suffix} for {policy}"
        );
    }
    for (url_suffix, policy) in [
        ("/public/rules/lan.list", "DIRECT"),
        ("/public/rules/tiktok.list", "TikTok"),
        ("/public/rules/tiktok-shop.list", "TikTokShop"),
        ("/public/rules/overseas.list", "AI 服务"),
        ("/public/rules/ip-check.list", "墙外"),
    ] {
        assert!(
            expected_remote
                .iter()
                .any(|(url, group)| url.ends_with(url_suffix) && *group == policy),
            "missing {url_suffix} for {policy}"
        );
    }
    assert_eq!(
        rules[rules.len() - 3..],
        [
            "GEOSITE,geolocation-cn,墙内",
            "GEOIP,CN,墙内,no-resolve",
            "MATCH,墙外"
        ]
    );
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
