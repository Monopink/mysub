use libsubconverter::generator::exports::proxy_to_clash::proxy_to_clash;
use libsubconverter::interfaces::subconverter::RuleBases;
use libsubconverter::models::ExtraSettings;
use libsubconverter::rulesets::ruleset::refresh_rulesets;
use libsubconverter::settings::external::external_struct::ExternalSettings;
use libsubconverter::{Proxy, ProxyType, SubconverterTarget, TemplateArgs};
use serde_yaml::Value;

fn domain_group<'a>(rules: &'a [Value], host: &str) -> &'a str {
    for rule in rules {
        let parts: Vec<_> = rule.as_str().unwrap().split(',').collect();
        let matched = match parts[0] {
            "DOMAIN" => host == parts[1],
            "DOMAIN-SUFFIX" => host == parts[1] || host.ends_with(&format!(".{}", parts[1])),
            "IP-CIDR" => false,
            "MATCH" => return parts[1],
            other => panic!("Unexpected rule type {other}"),
        };
        if matched {
            return parts[2];
        }
    }
    panic!("No fallback for {host}")
}

#[tokio::test]
async fn office_proxies_only_explicit_services_and_defaults_to_direct() {
    let mut args = TemplateArgs::default();
    args.request_params.target = Some("clash".into());
    let profile = ExternalSettings::load_from_file("embedded://base/config/office.ini", &args)
        .await
        .unwrap();
    assert_eq!(profile.enable_rule_generator, Some(true));
    assert_eq!(profile.overwrite_original_rules, Some(true));
    assert_eq!(profile.add_emoji, Some(false));
    assert_eq!(profile.remove_old_emoji, Some(false));
    // Conversion must remain independent of remote ruleset availability.
    assert!(profile
        .custom_rulesets
        .iter()
        .all(|ruleset| ruleset.url.starts_with("embedded://") || ruleset.url.starts_with("[]")));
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
    extra.enable_rule_generator = profile.enable_rule_generator.unwrap();
    extra.overwrite_original_rules = profile.overwrite_original_rules.unwrap();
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
    assert_eq!(rules.last().unwrap(), "MATCH,DIRECT");
    for rule in &rules[..rules.len() - 1] {
        let parts: Vec<_> = rule.as_str().unwrap().split(',').collect();
        assert!(
            matches!(
                parts.as_slice(),
                ["DOMAIN" | "DOMAIN-SUFFIX", _, "Manual" | "DIRECT"]
                    | ["IP-CIDR", _, "DIRECT", "no-resolve"]
            ),
            "unexpected office rule {rule:?}"
        );
    }

    for host in [
        "ip.fm",
        "api.ip.fm",
        "ipv6.ip.fm",
        "ip.sb",
        "api.ip.sb",
        "ipinfo.io",
        "myip.ipip.net",
        "cip.cc",
        "ifconfig.me",
        "ifconfig.co",
        "ipv4.icanhazip.com",
        "api.ipify.org",
        "api64.ipify.org",
        "www.tiktok.com",
        "api16-normal-c-useast1a.tiktokv.com",
        "v16.tiktokcdn.com",
        "v16.tiktokcdn-us.com",
        "seller.tiktokshop.com",
        "seller.tiktokglobalshop.com",
        "lf16-tiktok-web.ibytedtos.com",
        "lf16-tiktok-common.ibytedtos.com",
        "p16-tiktokcdn-com.akamaized.net",
        "starling-oversea.byteoversea.com",
        "vmweb-sg.byteoversea.com",
        "sf16-short-sg.bytedapm.com",
        "lf16.ttwstatic.com",
        "api.isnssdk.com",
        "unrelated.byteoversea.com",
        "unrelated.ibytedtos.com",
        "unrelated.bytedapm.com",
        "unrelated.snssdk.com",
        "sub.lf16-tiktok-web.ibytedtos.com",
        "google.com",
        "www.google.com",
        "www.google.co.jp",
        "www.google.com.hk",
        "www.google.com.tw",
        "mail.google.com",
        "imap.gmail.com",
        "smtp.gmail.com",
        "smtp.googlemail.com",
        "gmail.googleapis.com",
        "mail-attachment.googleusercontent.com",
        "translate.google.com",
        "translate.googleapis.com",
        "translate-pa.googleapis.com",
        "translate.googleusercontent.com",
        "accounts.google.com",
        "oauth2.googleapis.com",
        "www.gstatic.com",
        "ssl.gstatic.com",
        "fonts.gstatic.com",
        "fonts.googleapis.com",
        "www.recaptcha.net",
        "chatgpt.com",
        "ws.chatgpt.com",
        "chat.openai.com",
        "auth.openai.com",
        "auth0.openai.com",
        "cdn.oaistatic.com",
        "files.oaiusercontent.com",
        "ab.oaistatsig.com",
        "cdn.openaimerge.com",
        "cdn.platform.openai.com",
        "cdn.workos.com",
        "forwarder.workos.com",
        "frontend-apps-multi-region.workos.com",
        "setup.workos.com",
        "images.workoscdn.com",
        "workos.imgix.net",
        "challenges.cloudflare.com",
    ] {
        assert_eq!(domain_group(rules, host), "Manual", "{host}");
    }
    for host in [
        "onedrive.live.com",
        "storage.live.com",
        "files.1drv.com",
        "public.dm.files.1drv.com",
        "onedrive.com",
        "example.sharepoint.com",
        "spoprod-a.akamaihd.net",
        "login.microsoftonline.com",
        "graph.microsoft.com",
        "outlook.office.com",
        "drive.google.com",
        "docs.google.com",
        "sheets.google.com",
        "photos.google.com",
        "gemini.google.com",
        "youtube.com",
        "www.youtube.com",
        "video.googlevideo.com",
        "i.ytimg.com",
        "www.google-analytics.com",
        "analytics.google.com",
        "analytics.googleapis.com",
        "www.googletagmanager.com",
        "pagead2.googlesyndication.com",
        "googleads.g.doubleclick.net",
        "ads.google.com",
        "adservice.google.com",
        "www.googleapis.com",
        "clients6.google.com",
        "lh3.googleusercontent.com",
        "unrelated.gstatic.com",
        "unrelated.googleapis.com",
        "unrelated.googleusercontent.com",
        "www.capcut.com",
        "www.trae.ai",
        "unrelated.akamaized.net",
        "unrelated.akamaihd.net",
        "unrelated.edgesuite.net",
        "api.openai.com",
        "platform.openai.com",
        "sora.com",
        "sora.openai.com",
        "claude.ai",
        "unrelated.workos.com",
        "unrelated.cloudflare.com",
        "mail.google.com.evil.example",
        "notchatgpt.com",
        "chatgpt.com.evil.example",
        "nottiktok.com",
        "tiktok.com.evil.example",
        "ip.fm.evil.example",
        "notip.fm",
        "ipify.org",
        "unrelated.ipify.org",
        "api.ipify.org.evil.example",
        "speedtest.net",
        "office.example",
        "printer.lan",
        "localhost",
        "192.168.1.1",
        "203.0.113.1",
    ] {
        assert_eq!(domain_group(rules, host), "DIRECT", "{host}");
    }
    for line in include_str!("../base/rules/clash/domestic.list").lines() {
        let parts: Vec<_> = line.split(',').collect();
        let expected = match parts.as_slice() {
            [kind @ ("DOMAIN" | "DOMAIN-SUFFIX"), host] => {
                assert_eq!(domain_group(rules, host), "DIRECT", "{line}");
                if *kind == "DOMAIN-SUFFIX" {
                    let child = format!("payload.{host}");
                    assert_eq!(domain_group(rules, &child), "DIRECT", "{child}");
                }
                format!("{kind},{host},DIRECT")
            }
            ["IP-CIDR", network, "no-resolve"] => format!("IP-CIDR,{network},DIRECT,no-resolve"),
            _ => continue,
        };
        assert!(
            rules
                .iter()
                .any(|rule| rule.as_str() == Some(expected.as_str())),
            "missing {expected}"
        );
    }

    let groups = yaml["proxy-groups"].as_sequence().unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0]["name"], "Manual");
    assert_eq!(groups[0]["type"], "select");
    assert_eq!(groups[0]["proxies"][0], "香港 - test");
    assert!(groups[0].get("url").is_none());
    assert!(groups[0].get("interval").is_none());
    assert_eq!(yaml["mode"], "rule");
    assert_eq!(yaml["dns"]["respect-rules"], true);
    assert_eq!(yaml["dns"]["enhanced-mode"], "fake-ip");
    assert_eq!(
        yaml["dns"]["direct-nameserver"][0],
        "https://223.5.5.5/dns-query#DIRECT"
    );
    assert_eq!(
        yaml["dns"]["nameserver"][0],
        "https://1.1.1.1/dns-query#Manual"
    );
    assert!(yaml.get("x-subconverter").is_none());
}
