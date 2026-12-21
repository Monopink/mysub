use libsubconverter::generator::exports::proxy_to_clash::proxy_to_clash;
use libsubconverter::interfaces::subconverter::RuleBases;
use libsubconverter::models::ExtraSettings;
use libsubconverter::rulesets::ruleset::refresh_rulesets;
use libsubconverter::settings::external::external_struct::ExternalSettings;
use libsubconverter::{Proxy, ProxyType, SubconverterTarget, TemplateArgs};
use serde_yaml::Value;

mod support;
use support::source_fixture;

// Domain-only request: no destination IP has been supplied. Core configuration
// validation is separate; this assertion checks ordered hostname policy.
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

#[tokio::test]
async fn main_preserves_application_policy_and_prioritizes_download_payloads() {
    let mut args = TemplateArgs::default();
    args.request_params.target = Some("clash".into());
    let mut profile = ExternalSettings::load_from_file("embedded://base/config/main.ini", &args)
        .await
        .unwrap();
    let fixtures = tempfile::tempdir().unwrap();
    for (index, ruleset) in profile.custom_rulesets.iter_mut().enumerate() {
        if ruleset.url.starts_with("embedded://") || ruleset.url.starts_with("[]") {
            continue;
        }
        let path = fixtures.path().join(format!("{index}.list"));
        std::fs::write(&path, source_fixture(&ruleset.url)).unwrap();
        let prefix = if ruleset.url.starts_with("clash-classic:") {
            "clash-classic:"
        } else {
            ""
        };
        ruleset.url = format!("{prefix}{}", path.display());
    }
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
    let mut extra = ExtraSettings::default();
    extra.enable_rule_generator = true;
    extra.overwrite_original_rules = true;
    let output = proxy_to_clash(
        &mut vec![Proxy {
            remark: "香港 - test".into(),
            hostname: "127.0.0.1".into(),
            port: 65534,
            proxy_type: ProxyType::Shadowsocks,
            encrypt_method: Some("aes-128-gcm".into()),
            password: Some("test-only".into()),
            ..Default::default()
        }],
        &base,
        &mut content,
        &profile.custom_proxy_groups,
        false,
        &mut extra,
    )
    .unwrap();
    let yaml: Value = serde_yaml::from_str(&output).unwrap();
    let rules = yaml["rules"].as_sequence().unwrap();
    for host in [
        "steampipe.akamaized.net",
        "epicgames-download1.akamaized.net",
        "gog-cdn-lumen.secure2.footprint.net",
        "cdn-ali.content.steamchina.com",
        "epicgames-download1-1251447533.file.myqcloud.com",
        "dl.delivery.mp.microsoft.com",
        "tlu.dl.delivery.mp.microsoft.com",
        "download.microsoft.com",
        "officecdn.microsoft.com",
        "officecdn.microsoft.com.edgesuite.net",
        "officecdn-microsoft-com.akamaized.net",
        "download.jetbrains.com",
        "swcdn.apple.com",
        "swdownload.apple.com",
        "updates.cdn-apple.com",
        "updates-http.cdn-apple.com",
        "appldnld.apple.com",
        "appldnld.apple.com.edgesuite.net",
    ] {
        assert_eq!(domain_group(rules, host), "Domestic", "{host}");
    }
    for (host, expected) in [
        ("audio4-ak-spotify-com.akamaized.net", "Spotify"),
        ("spotify.com.edgesuite.net", "Spotify"),
        ("edge.audio-ak-spotify-com.akamaized.net", "Spotify"),
        ("accounts.spotify.com", "Spotify"),
        ("login.microsoft.com", "Microsoft"),
        ("graph.microsoft.com", "Microsoft"),
        ("img-prod-cms-rt-microsoft-com.akamaized.net", "Microsoft"),
        ("spoprod-a.akamaihd.net", "OneDrive"),
        ("appleid.apple.com", "Apple"),
        ("apple-events.akamaized.net", "Apple"),
        ("api.cdn-apple.com", "Apple"),
        ("seller.tiktokshopglobalselling.com", "TikTok Shop"),
        ("payment-website-pci.ol.epicgames.com", "Overseas"),
        ("sg.larksuite.com", "Global"),
        ("www.bilibili.tv", "Global"),
        ("www.bloomberg.cn", "Global"),
        ("steamcommunity-a.akamaihd.net", "Global"),
        ("www.larksuite.com", "Domestic"),
        ("dotsocr.xiaohongshu.com", "Domestic"),
        ("stream.bilivideo.com", "Domestic"),
        ("i0.biliimg.com", "Domestic"),
        ("upos-hz-mirrorakam.akamaized.net", "Domestic"),
        ("nydus.battle.net", "Domestic"),
        ("iir.blizzard.com", "Domestic"),
        ("battle.net", "Global"),
        ("blizzard.com", "Global"),
        ("www.ilanzou.com", "Domestic"),
        ("www.ip138.com", "Domestic"),
        ("www.nvidia.cn", "Domestic"),
        ("notebooklm.google.com", "Overseas"),
        ("lens.l.google.com", "Google"),
        ("www.google.co.jp", "Google"),
        ("t.me", "Telegram"),
        ("www.reddit.com", "Global"),
        ("unrelated.akamaized.net", "Global"),
        ("unrelated.edgesuite.net", "Global"),
        ("unrelated.akamaihd.net", "Global"),
    ] {
        assert_eq!(domain_group(rules, host), expected, "{host}");
    }
    let domestic_fallback = rules.len() - 3;
    for rule in [
        "IP-CIDR,91.108.0.0/16,Telegram,no-resolve",
        "IP-CIDR6,2001:67c:4e8::/48,Telegram,no-resolve",
    ] {
        assert!(rules[..domestic_fallback]
            .iter()
            .any(|entry| entry.as_str() == Some(rule)));
    }
    assert_eq!(
        rules[domestic_fallback..],
        [
            "GEOSITE,geolocation-cn,Domestic",
            "GEOIP,CN,Domestic,no-resolve",
            "MATCH,Global",
        ]
    );
    for root in ["akamaized.net", "edgesuite.net", "akamaihd.net"] {
        assert!(!rules.iter().any(|rule| rule
            .as_str()
            .unwrap()
            .starts_with(&format!("DOMAIN-SUFFIX,{root},"))));
    }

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
