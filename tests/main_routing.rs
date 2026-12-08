use libsubconverter::generator::exports::proxy_to_clash::proxy_to_clash;
use libsubconverter::interfaces::subconverter::RuleBases;
use libsubconverter::models::ExtraSettings;
use libsubconverter::rulesets::ruleset::refresh_rulesets;
use libsubconverter::settings::external::external_struct::ExternalSettings;
use libsubconverter::{Proxy, ProxyType, SubconverterTarget, TemplateArgs};
use serde_yaml::Value;

// Representative upstream rules, including the shared-CDN conflicts. All other
// remote sources are replaced with empty local fixtures to keep this test offline.
fn source_fixture(source: &str) -> &'static str {
    match source.rsplit('/').next().unwrap() {
        "rule-set-direct.list" => {
            "DOMAIN-SUFFIX,akamaized.net\nDOMAIN-SUFFIX,bilivideo.com\n\
             DOMAIN,dotsocr.xiaohongshu.com"
        }
        "GameDownload.list" => {
            "DOMAIN,steampipe.akamaized.net\nDOMAIN,epicgames-download1.akamaized.net\n\
             DOMAIN,gog-cdn-lumen.secure2.footprint.net"
        }
        "GameDownloadCN.list" => {
            "DOMAIN,cdn-ali.content.steamchina.com\n\
             DOMAIN,epicgames-download1-1251447533.file.myqcloud.com\n\
             DOMAIN,dl.delivery.mp.microsoft.com\nDOMAIN,tlu.dl.delivery.mp.microsoft.com"
        }
        "Spotify.list" => {
            "DOMAIN,audio4-ak-spotify-com.akamaized.net\nDOMAIN,spotify.com.edgesuite.net\n\
             DOMAIN-SUFFIX,audio-ak-spotify-com.akamaized.net\nDOMAIN-SUFFIX,spotify.com"
        }
        "Microsoft.list" => {
            "DOMAIN-SUFFIX,edgesuite.net\nDOMAIN-SUFFIX,microsoft.com\n\
             DOMAIN-SUFFIX,officecdn-microsoft-com.akamaized.net\n\
             DOMAIN-SUFFIX,img-prod-cms-rt-microsoft-com.akamaized.net\n\
             DOMAIN-SUFFIX,spoprod-a.akamaihd.net"
        }
        "OneDrive.list" => "DOMAIN-SUFFIX,spoprod-a.akamaihd.net\nDOMAIN-SUFFIX,onedrive.com",
        "Apple.list" => {
            "DOMAIN-SUFFIX,apple.com\nDOMAIN-SUFFIX,cdn-apple.com\n\
             DOMAIN,apple-events.akamaized.net"
        }
        "Gog.list" => "DOMAIN-SUFFIX,gog.com",
        "Google.list" => "DOMAIN-SUFFIX,google.com\nDOMAIN-KEYWORD,google",
        "ProxyGFWlist.list" => {
            "DOMAIN-SUFFIX,akamaihd.net\nDOMAIN-SUFFIX,akamaized.net\nDOMAIN-SUFFIX,reddit.com"
        }
        "Nvidia.list" => "DOMAIN-SUFFIX,nvidia.cn",
        "China.list" => {
            "DOMAIN,download.microsoft.com\nDOMAIN,download.jetbrains.com\n\
             DOMAIN-SUFFIX,cn\nDOMAIN-SUFFIX,larksuite.com"
        }
        "Telegram.yaml" => "payload:\n  - DOMAIN-SUFFIX,t.me\n  - IP-CIDR,91.108.56.0/22\n",
        _ => "# No sample rules from this source\n",
    }
}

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
    let mut profile = ExternalSettings::load_from_file("embedded://base/config/main.ini")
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

    let mut args = TemplateArgs::default();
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
        assert_eq!(domain_group(rules, host), "🌊 下载", "{host}");
    }
    for (host, expected) in [
        ("audio4-ak-spotify-com.akamaized.net", "🥝 Spotify"),
        ("spotify.com.edgesuite.net", "🥝 Spotify"),
        ("edge.audio-ak-spotify-com.akamaized.net", "🥝 Spotify"),
        ("accounts.spotify.com", "🥝 Spotify"),
        ("login.microsoft.com", "🪟 Microsoft"),
        ("graph.microsoft.com", "🪟 Microsoft"),
        (
            "img-prod-cms-rt-microsoft-com.akamaized.net",
            "🪟 Microsoft",
        ),
        ("spoprod-a.akamaihd.net", "🌩️ OneDrive"),
        ("appleid.apple.com", "🍏 Apple"),
        ("apple-events.akamaized.net", "🍏 Apple"),
        ("api.cdn-apple.com", "🍏 Apple"),
        ("seller.tiktokshopglobalselling.com", "🛍️ TikTokShop"),
        ("payment-website-pci.ol.epicgames.com", "🛫 海外"),
        ("sg.larksuite.com", "🌐 墙外"),
        ("www.larksuite.com", "🧱 墙内"),
        ("dotsocr.xiaohongshu.com", "🧱 墙内"),
        ("stream.bilivideo.com", "🧱 墙内"),
        ("www.nvidia.cn", "🌐 墙外"),
        ("lens.l.google.com", "🔍 Google"),
        ("www.google.co.jp", "🔍 Google"),
        ("unrelated.akamaized.net", "🌐 墙外"),
        ("unrelated.edgesuite.net", "🌐 墙外"),
        ("unrelated.akamaihd.net", "🌐 墙外"),
    ] {
        assert_eq!(domain_group(rules, host), expected, "{host}");
    }
    assert_eq!(rules[rules.len() - 2], "GEOIP,CN,🧱 墙内,no-resolve");
    assert_eq!(rules.last().unwrap(), "MATCH,🌐 墙外");
    for root in ["akamaized.net", "edgesuite.net", "akamaihd.net"] {
        assert!(!rules.iter().any(|rule| rule
            .as_str()
            .unwrap()
            .starts_with(&format!("DOMAIN-SUFFIX,{root},"))));
    }

    let groups = yaml["proxy-groups"].as_sequence().unwrap();
    let download = groups
        .iter()
        .find(|group| group["name"] == "🌊 下载")
        .unwrap();
    assert_eq!(download["proxies"][0], "🧱 墙内");
    for group in groups {
        match group["type"].as_str().unwrap() {
            "url-test" | "fallback" | "load-balance" => {
                assert!(group.get("lazy").is_none() || group["lazy"] == true);
                assert_eq!(group["timeout"], 5000);
                let expected_interval =
                    if group["type"] == "fallback" || group["name"] == "📶 主要测速" {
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
