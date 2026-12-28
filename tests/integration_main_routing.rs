use mysub::interfaces::subconverter::{subconverter, RuleBases, SubconverterConfigBuilder};
use mysub::parser::subparser::{FetchedSubscription, ManagedSource, SourceKind};
use mysub::settings::external::external_struct::ExternalSettings;
use mysub::{SubconverterTarget, TemplateArgs};
use serde_yaml::Value;

// Remote provider payloads stay remote; only inline rules are evaluated here.
fn domain_group<'a>(rules: &'a [Value], host: &str) -> &'a str {
    for rule in rules {
        let parts: Vec<_> = rule.as_str().unwrap().split(',').collect();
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
    panic!("No rule matches {host}")
}

fn provider_rule_index(rules: &[Value], providers: &serde_yaml::Mapping, url: &str) -> usize {
    rules
        .iter()
        .position(|rule| {
            let Some(rule) = rule.as_str() else {
                return false;
            };
            let parts: Vec<_> = rule.split(',').collect();
            if parts.len() < 3 || parts[0] != "RULE-SET" {
                return false;
            }
            providers
                .get(Value::String(parts[1].to_owned()))
                .and_then(|provider| provider["url"].as_str())
                == Some(url)
        })
        .unwrap_or_else(|| panic!("No provider rule references {url}"))
}

#[tokio::test]
async fn personal_delivers_remote_providers_in_order_and_preserves_local_policy() {
    let mut args = TemplateArgs::default();
    args.request_params.target = Some("clash".into());
    let profile = ExternalSettings::load_from_file("embedded://base/config/personal.ini", &args)
        .await
        .unwrap();
    let remote_sources: Vec<_> = profile
        .custom_rulesets
        .iter()
        .filter_map(|source| {
            let url = source
                .url
                .strip_prefix("clash-classic:")
                .unwrap_or(&source.url);
            url.starts_with("https://")
                .then(|| (url.to_owned(), source.group.clone()))
        })
        .collect();
    args.local_vars = profile.tpl_args.clone().unwrap_or_default();
    let mut builder = SubconverterConfigBuilder::new();
    builder
        .target(SubconverterTarget::Clash)
        .node_policy(profile.node_policy.clone())
        .managed_sources(vec![ManagedSource {
            id: "personal-primary".into(),
            kind: SourceKind::Subscription,
            tags: vec!["primary".into()],
            input: String::new(),
            subscription: Some(FetchedSubscription {
                body: "ss://YWVzLTEyOC1nY206Zml4dHVyZQ@node.example:443#🇭🇰 fixture".into(),
                user_info: None,
            }),
        }])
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
    let rules = yaml["rules"].as_sequence().unwrap();
    let providers = yaml["rule-providers"].as_mapping().unwrap();
    assert_eq!(providers.len(), remote_sources.len());
    let provider_urls: std::collections::HashMap<_, _> = providers
        .iter()
        .filter_map(|(name, provider)| Some((name.as_str()?, provider["url"].as_str()?)))
        .collect();
    let delivered_sources: Vec<_> = rules
        .iter()
        .filter_map(|rule| {
            let parts: Vec<_> = rule.as_str()?.split(',').collect();
            if parts.len() < 3 || parts[0] != "RULE-SET" {
                return None;
            }
            let url = provider_urls.get(parts[1])?;
            Some(((*url).to_owned(), parts[2].to_owned()))
        })
        .collect();
    assert_eq!(delivered_sources, remote_sources);
    let microsoft_url = remote_sources
        .iter()
        .find(|(url, _)| url.ends_with("/public/rules/microsoft.list"))
        .map(|(url, _)| url)
        .unwrap();
    for suffix in [
        "GameDownload/GameDownload.list",
        "GameDownloadCN/GameDownloadCN.list",
    ] {
        let url = remote_sources
            .iter()
            .map(|(url, _)| url)
            .find(|url| url.ends_with(suffix))
            .unwrap();
        assert!(
            provider_rule_index(rules, providers, url)
                < provider_rule_index(rules, providers, microsoft_url),
            "{suffix}"
        );
    }
    for (suffix, expected) in [
        ("/public/rules/microsoft.list", "Microsoft"),
        ("/public/rules/domestic.list", "Domestic"),
        ("/public/rules/overseas.list", "Overseas"),
        ("/public/rules/tiktok-shop.list", "TikTok Shop"),
        ("/public/rules/global.list", "Global"),
        ("/rule/Clash/OneDrive/OneDrive.list", "OneDrive"),
    ] {
        assert!(
            remote_sources
                .iter()
                .any(|(url, group)| url.ends_with(suffix) && group.as_str() == expected),
            "missing {suffix} for {expected}"
        );
    }
    assert_eq!(
        domain_group(rules, "payment-website-pci.ol.epicgames.com"),
        "Overseas"
    );
    let domestic_fallback = rules.len() - 3;
    assert_eq!(
        rules[domestic_fallback..],
        [
            "GEOSITE,geolocation-cn,Domestic",
            "GEOIP,CN,Domestic,no-resolve",
            "MATCH,Global",
        ]
    );

    let groups = yaml["proxy-groups"].as_sequence().unwrap();
    assert!(groups.iter().all(|group| group["name"] != "Downloads"));
    assert_eq!(groups[0]["name"], "Global");
    assert_eq!(groups[0]["proxies"][0], "Main Fallback");
    for (name, filename) in [
        ("Global", "Global.png"),
        ("Main Auto", "Auto.png"),
        ("Main Fallback", "Available.png"),
        ("Main Balance", "Round_Robin.png"),
    ] {
        let group = groups.iter().find(|group| group["name"] == name).unwrap();
        let icon = group["icon"].as_str().unwrap();
        assert!(icon.ends_with(&format!("/IconSet/Color/{filename}")));
    }
    let domestic = groups
        .iter()
        .find(|group| group["name"] == "Domestic")
        .unwrap();
    assert_eq!(domestic["proxies"][0], "DIRECT");
    let google = groups
        .iter()
        .find(|group| group["name"] == "Google")
        .unwrap();
    assert_eq!(google["proxies"][0], "Overseas");
    for group in groups {
        match group["type"].as_str().unwrap() {
            "url-test" | "fallback" | "load-balance" => {
                assert!(group.get("lazy").is_none() || group["lazy"] == true);
                assert_eq!(group["timeout"], 5000);
                let expected_interval =
                    if group["type"] == "fallback" || group["name"] == "Main Auto" {
                        300
                    } else {
                        600
                    };
                assert_eq!(group["interval"], expected_interval, "{group:?}");
            }
            _ => {}
        }
    }
}
