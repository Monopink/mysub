use mysub::generator::config::formats::{
    loon::proxy_to_loon, quanx::proxy_to_quanx, surge::proxy_to_surge,
};
use mysub::generator::config::group::group_generate;
use mysub::generator::exports::proxy_to_clash::proxy_to_clash;
use mysub::generator::ruleconvert::ruleset_to_ini::IniDialect;
use mysub::api::sub::{sub_process, SubconverterQuery};
use mysub::interfaces::subconverter::RuleBases;
use mysub::models::{ExtraSettings, RulesetConfig, RulesetContent, RulesetType};
use mysub::parser::subparser::{FetchedSubscription, ManagedSource, SourceIdentity, SourceKind};
use mysub::rulesets::ruleset::refresh_rulesets;
use mysub::settings::external::external_struct::ExternalSettings;
use mysub::{Proxy, ProxyType, SubconverterTarget, TemplateArgs};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_yaml::Value;

fn node() -> Proxy {
    Proxy {
        remark: "香港 - fixture".into(),
        hostname: "node.example".into(),
        port: 443,
        proxy_type: ProxyType::Shadowsocks,
        encrypt_method: Some("aes-128-gcm".into()),
        password: Some("test-only".into()),
        ..Default::default()
    }
}

fn remote_ruleset_fixture(url: &str) -> String {
    if let Some(filename) =
        url.strip_prefix("https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/")
    {
        return std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("public")
                .join("rules")
                .join(filename),
        )
        .unwrap();
    }
    if url.contains("/OpenAI/") {
        "DOMAIN-SUFFIX,chatgpt.com\n".to_owned()
    } else if url.contains("/Zalo/") {
        "DOMAIN-SUFFIX,zalo.me\n".to_owned()
    } else if url.contains("/Line/") {
        "DOMAIN-SUFFIX,line.me\n".to_owned()
    } else if url.contains("/Whatsapp/") {
        "DOMAIN-SUFFIX,whatsapp.com\n".to_owned()
    } else if url.contains("/OneDrive/") {
        "DOMAIN,spoprod-a.akamaihd.net\nDOMAIN-SUFFIX,live.com\n".to_owned()
    } else if url.contains("/Microsoft/") || url.ends_with("/microsoft.list") {
        "DOMAIN,download.microsoft.com\n".to_owned()
    } else if url.contains("/Telegram/") || url.contains("/telegram-") {
        "DOMAIN-SUFFIX,t.me\n".to_owned()
    } else if url.contains("/YouTube/") {
        "DOMAIN-SUFFIX,youtube.com\n".to_owned()
    } else if url.contains("/BiliBili/") {
        "DOMAIN-SUFFIX,bilibili.com\nDOMAIN-SUFFIX,bilivideo.com\n".to_owned()
    } else if url.contains("/Spotify/") {
        "DOMAIN,accounts.spotify.com\n".to_owned()
    } else if url.contains("/China/") {
        "DOMAIN,www.example.cn\n".to_owned()
    } else if url.contains("/iCloudPrivateRelay/") {
        "DOMAIN,mask.icloud.com\n".to_owned()
    } else {
        "DOMAIN,fixture.example\n".to_owned()
    }
}

async fn prepare_profile_rulesets(configs: &[RulesetConfig]) -> Vec<RulesetContent> {
    let mut prepared = Vec::with_capacity(configs.len());
    for config in configs {
        let source_url = [
            "surge:",
            "quanx:",
            "clash-domain:",
            "clash-ipcidr:",
            "clash-classical:",
            "clash-classic:",
        ]
        .iter()
        .find_map(|prefix| config.url.strip_prefix(prefix))
        .unwrap_or(&config.url);
        if source_url.starts_with("http://") || source_url.starts_with("https://") {
            let mut ruleset = RulesetContent::new(source_url, &config.group);
            ruleset.rule_path_typed = config.url.clone();
            ruleset.rule_type = RulesetType::Surge;
            ruleset.update_interval = config.interval;
            ruleset.set_rule_content(&remote_ruleset_fixture(source_url));
            prepared.push(ruleset);
        } else {
            let mut local = Vec::new();
            let report = refresh_rulesets(std::slice::from_ref(config), &mut local).await;
            assert_eq!(report.fetch_fail, 0, "{:?}", report.failed_urls);
            assert_eq!(report.fetch_ok + report.inline, 1);
            prepared.extend(local);
        }
    }
    prepared
}

async fn export(
    profile: &ExternalSettings,
    content: &[RulesetContent],
    target: &SubconverterTarget,
    with_base: bool,
) -> String {
    let mut bases = RuleBases::default();
    bases.apply_external_bases(profile, "base").await;
    let mut args = TemplateArgs::default();
    args.request_params.target = Some(target.to_str());
    args.local_vars = profile.tpl_args.clone().unwrap_or_default();
    args.node_list_url = Some("https://sub.example/phone?target=quanx&list=true".into());
    let base = bases.get_base_content(target, Some(&args)).await.unwrap();
    assert_eq!(!base.is_empty(), with_base, "{} template", target.to_str());
    let mut nodes = vec![node()];
    for proxy in &mut nodes {
        proxy.source = Some(SourceIdentity {
            id: "profile-fixture".into(),
            kind: SourceKind::Subscription,
            tags: vec!["primary".into()],
        });
        proxy.original_remark = Some(proxy.remark.clone());
    }
    profile.node_policy.apply(&mut nodes).unwrap();
    let mut content = content.to_vec();
    let mut extra = ExtraSettings {
        enable_rule_generator: profile.enable_rule_generator.unwrap_or(true),
        overwrite_original_rules: true,
        clash_new_field_name: true,
        quanx_node_delivery: profile.quanx_node_delivery,
        quanx_excluded_proxy_groups: if *target == SubconverterTarget::QuantumultX
            && profile.enable_rule_generator == Some(false)
        {
            profile.excluded_proxy_groups.clone()
        } else {
            Default::default()
        },
        ..Default::default()
    };
    let groups = &profile.custom_proxy_groups;
    match target {
        SubconverterTarget::Clash => {
            proxy_to_clash(&mut nodes, &base, &mut content, groups, false, &mut extra).unwrap()
        }
        SubconverterTarget::Surge(version) => proxy_to_surge(
            &mut nodes,
            &base,
            &mut content,
            groups,
            IniDialect::Surge(*version),
            &mut extra,
        )
        .await
        .unwrap(),
        SubconverterTarget::Surfboard => proxy_to_surge(
            &mut nodes,
            &base,
            &mut content,
            groups,
            IniDialect::Surfboard,
            &mut extra,
        )
        .await
        .unwrap(),
        SubconverterTarget::Loon => {
            proxy_to_loon(&mut nodes, &base, &mut content, groups, &mut extra)
                .await
                .unwrap()
        }
        SubconverterTarget::QuantumultX => {
            let output = proxy_to_quanx(&mut nodes, &base, &mut content, groups, &mut extra)
                .await
                .unwrap();
            if with_base {
                assert_quanx_structure(&output);
            }
            output
        }
        _ => unreachable!(),
    }
}

fn partitioned_quanx_sources(include_individual: bool) -> Vec<ManagedSource> {
    let credentials = STANDARD.encode("aes-128-gcm:test-only");
    let primary_nodes = [
        "香港 fixture",
        "韩国 fixture",
        "日本 fixture",
        "新加坡 fixture",
        "台湾 fixture",
        "美国 fixture",
    ]
    .into_iter()
    .enumerate()
    .map(|(index, name)| {
        format!(
            "ss://{credentials}@primary-{index}.example:443#{}",
            urlencoding::encode(name)
        )
    })
    .collect::<Vec<_>>()
    .join("\n");
    let mut sources = vec![
        (
            "primary",
            vec!["primary".to_owned()],
            SourceKind::Subscription,
            primary_nodes,
        ),
        (
            "backup",
            vec!["backup".to_owned()],
            SourceKind::Subscription,
            format!("ss://{credentials}@de.example:443#德国 | 专线"),
        ),
        (
            "media",
            vec!["primary".to_owned(), "maoxiong".to_owned()],
            SourceKind::Subscription,
            format!(
                "ss://{credentials}@node-a03.fixture.invalid:443#{}",
                urlencoding::encode("🇭🇰 直连-福利-V114-香港-0.1x-仅限emby")
            ),
        ),
    ];
    if include_individual {
        sources.push((
            "individual",
            Vec::new(),
            SourceKind::Node,
            "http://solo.example:8080#Individual fixture".to_owned(),
        ));
    }
    sources
    .into_iter()
    .map(|(id, tags, kind, body)| {
        let (input, subscription) = match kind {
            SourceKind::Node => (body, None),
            SourceKind::Subscription => (
                String::new(),
                Some(FetchedSubscription {
                    body,
                    user_info: None,
                }),
            ),
        };
        ManagedSource {
            id: format!("profile-{id}"),
            kind,
            tags,
            input,
            subscription,
        }
    })
    .collect()
}

async fn export_partitioned_quanx(profile_name: &str, include_individual: bool) -> String {
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| {
        let mut settings = mysub::Settings::current_mut();
        std::sync::Arc::make_mut(&mut settings).pref_path = "test-in-memory".into();
    });
    let query = SubconverterQuery {
        target: Some("quanx".into()),
        config: Some(format!("embedded://base/config/{profile_name}.ini")),
        list: Some(false),
        managed_sources: partitioned_quanx_sources(include_individual),
        ..Default::default()
    };
    let response = sub_process(Some("https://sub.example/phone".into()), query)
        .await
        .unwrap();
    assert_eq!(response.status_code, 200, "{}", response.content);
    assert_quanx_structure(&response.content);
    response.content
}

fn assert_quanx_structure(output: &str) {
    for name in [
        "general",
        "dns",
        "policy",
        "server_remote",
        "filter_remote",
        "rewrite_remote",
        "server_local",
        "filter_local",
        "rewrite_local",
        "task_local",
        "http_backend",
        "mitm",
    ] {
        let header = format!("[{name}]");
        assert_eq!(
            output.lines().filter(|line| *line == header).count(),
            1,
            "{header} must appear exactly once"
        );
    }
    let general = section(output, "general");
    let mut check_urls = general.iter().filter_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "server_check_url").then_some(value.trim())
    });
    let value = check_urls.next().expect("missing server_check_url");
    assert!(!value.contains(char::is_whitespace), "{value}");
    let url = url::Url::parse(value).expect("invalid server_check_url");
    assert!(matches!(url.scheme(), "http" | "https"));
    assert!(url.host_str().is_some());
    assert!(check_urls.next().is_none());
}

fn section<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let header = format!("[{name}]");
    text.lines()
        .skip_while(|line| *line != header)
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
}

fn policy<'a>(rules: &'a [String], host: &str) -> &'a str {
    for line in rules {
        let fields: Vec<_> = line.split(',').map(str::trim).collect();
        let matches = match fields[0] {
            "DOMAIN" | "host" => host == fields[1],
            "DOMAIN-SUFFIX" | "host-suffix" => {
                host == fields[1] || host.ends_with(&format!(".{}", fields[1]))
            }
            "DOMAIN-KEYWORD" | "host-keyword" => host.contains(fields[1]),
            "MATCH" | "FINAL" | "final" => return fields[1],
            _ => false,
        };
        if matches {
            return fields[2];
        }
    }
    panic!("no final rule for {host}")
}

fn assert_native_quanx(output: &str, personal: bool) {
    let localized = |name| if personal { name } else { chinese_policy(name) };
    let (global, overseas, domestic) = (
        localized("Global"),
        localized("Overseas"),
        localized("Domestic"),
    );
    let fallback_suffix = if personal { " Fallback" } else { "轮换" };
    assert!(output.contains("[server_local]"));
    assert!(section(output, "server_local").is_empty());
    let resources = section(output, "server_remote");
    let resource_ids: std::collections::BTreeSet<_> = resources
        .iter()
        .filter_map(|line| {
            let (url, options) = line.split_once(", tag=")?;
            let id = options.split(',').next()?;
            assert!(url.starts_with("https://sub.example/phone?resource="));
            assert!(options.contains("update-interval=21600"));
            assert!(options.contains("opt-parser=false"));
            Some(id)
        })
        .collect();
    let expected_resources: std::collections::BTreeSet<_> = if personal {
        ["backup", "individual", "media", "primary"].into_iter().collect()
    } else {
        ["backup", "media", "primary"].into_iter().collect()
    };
    assert_eq!(resource_ids, expected_resources, "{output}");
    let groups = section(output, "policy");
    let fallback_members = |policy: &str| {
        groups
            .iter()
            .find_map(|line| {
                let (name, members) = line.strip_prefix("static=")?.split_once(',')?;
                (name == policy).then_some(members)
            })
            .unwrap()
            .split(',')
            .map(str::trim)
            .filter(|member| member.ends_with(fallback_suffix))
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(fallback_members(overseas), fallback_members(global));
    let names: Vec<_> = groups
        .iter()
        .map(|line| {
            line.split_once('=')
                .unwrap()
                .1
                .split(',')
                .next()
                .unwrap()
                .trim()
        })
        .collect();
    for line in &groups {
        assert!(line.contains("img-url=https://"), "{line}");
        let mut members = std::collections::HashSet::new();
        for member in line
            .split_once('=')
            .unwrap()
            .1
            .split(',')
            .skip(1)
            .map(str::trim)
        {
            if member.contains('=') {
                continue;
            }
            assert!(members.insert(member), "duplicate group member: {line}");
            assert!(
                matches!(member, "direct" | "reject" | "proxy") || names.contains(&member),
                "undefined group member: {line}"
            );
        }
    }
    assert!(!names.contains(&"Select"));
    let proxy_selectors = groups
        .iter()
        .filter(|line| line.split(", ").any(|member| member == "proxy"))
        .count();
    assert!(proxy_selectors >= 3, "expected native proxy selectors");
    for required in [global, domestic, overseas] {
        assert!(names.contains(&required), "missing group: {required}");
    }
    let domestic_group = groups
        .iter()
        .find(|line| line.starts_with(&format!("static={domestic},")))
        .unwrap();
    assert!(domestic_group.starts_with(&format!("static={domestic}, direct,")));
    let overseas_group = groups
        .iter()
        .find(|line| line.starts_with(&format!("static={overseas},")))
        .unwrap();
    assert!(overseas_group.starts_with(&format!(
        "static={overseas}, {},",
        localized("Main Fallback")
    )));
    assert!(overseas_group.contains(localized("HK Auto")));
    for (name, default) in [
        (global, localized("Main Fallback")),
        ("Spotify", localized("HK Auto")),
        (localized("IP Attribution"), "direct"),
        ("TikTok", overseas),
    ] {
        assert!(groups
            .iter()
            .any(|line| line.starts_with(&format!("static={name}, {default},"))));
    }
    let social = groups
        .iter()
        .find(|line| line.starts_with(&format!("static={},", localized("Social"))))
        .unwrap();
    for member in [overseas, global, "direct"] {
        assert!(social.contains(member), "{social}");
    }
    assert!(
        social.contains(localized("SG Auto")) || social.contains("resource-tag-regex="),
        "{social}"
    );
    assert!(groups.iter().all(|line| {
        line.starts_with("static=")
            || line.starts_with("available=")
            || line.starts_with("url-latency-benchmark=")
    }));
    for line in groups
        .iter()
        .filter(|line| line.starts_with("url-latency-benchmark="))
    {
        if line.starts_with(&format!(
            "url-latency-benchmark={},",
            localized("Main Auto")
        )) {
            assert!(line.contains("resource-tag-regex=^primary$"));
            assert!(!line.contains("server-tag-regex="));
        } else {
            assert!(line.contains("server-tag-regex="));
        }
        assert!(line.contains("check-interval=600"));
        assert!(line.contains("alive-checking=false"));
    }
    let group_pattern = |prefix: &str, key: &str| {
        let line = groups
            .iter()
            .find(|line| line.starts_with(prefix))
            .unwrap_or_else(|| panic!("missing group: {prefix}"));
        line
            .split(", ")
            .find_map(|field| field.strip_prefix(key))
    };
    let resource = "resource-tag-regex=";
    let server = "server-tag-regex=";
    let main_fallback = format!("available={},", localized("Main Fallback"));
    assert_eq!(group_pattern(&main_fallback, resource), Some("^primary$"));
    assert_eq!(group_pattern(&main_fallback, server), None);
    for (region, tag, flag, english, abbreviation) in [
        ("EA", "韩国", "🇰🇷", "Japan", "KR"),
        ("HK", "香港", "🇭🇰", "Hong Kong", "HK"),
        ("JP", "日本", "🇯🇵", "Japan", "JP"),
        ("SG", "新加坡", "🇸🇬", "Singapore", "SG"),
        ("TW", "台湾", "🇹🇼", "Taiwan", "TW"),
        ("US", "美国", "🇺🇸", "United States", "US"),
    ] {
        let auto_name = format!("{region} Auto");
        let fallback_name = format!("{region} Fallback");
        let auto_prefix = format!(
            "url-latency-benchmark={},",
            if personal { &auto_name } else { chinese_policy(&auto_name) }
        );
        let fallback_prefix = format!(
            "available={},",
            if personal { &fallback_name } else { chinese_policy(&fallback_name) }
        );
        assert_eq!(group_pattern(&auto_prefix, resource), Some("^primary$"));
        assert_eq!(group_pattern(&fallback_prefix, resource), Some("^primary$"));
        let auto = group_pattern(&auto_prefix, server).expect("missing regional selector");
        let available = group_pattern(&fallback_prefix, server).expect("missing regional selector");
        assert_eq!(auto, available, "{region}");
        let pattern = fancy_regex::Regex::new(auto).unwrap();
        assert!(pattern.is_match(&format!("{flag} 01")).unwrap());
        assert!(pattern.is_match(&format!("{english} 01")).unwrap());
        assert!(!pattern.is_match(&format!("{abbreviation} 01")).unwrap());
        for label in ["fixture", "福利", "游戏", "直连", "港动", "EmBy", "免流", "免费"] {
            assert!(pattern.is_match(&format!("{tag} {label}")).unwrap());
        }
        let different_region = if region == "HK" { "台湾" } else { "香港" };
        assert!(!pattern.is_match(&format!("{flag} {different_region}")).unwrap());
    }
    assert_eq!(group_pattern("static=TikTok,", resource), Some("^primary$"));
    let tiktok = fancy_regex::Regex::new(group_pattern("static=TikTok,", server).unwrap()).unwrap();
    assert!(tiktok.is_match("🇸🇬 01").unwrap());
    assert!(!tiktok.is_match("Singapore 01").unwrap());
    let backup = localized("Backup Fallback");
    assert_eq!(group_pattern(&format!("static={backup},"), resource), Some("^backup$"));
    for parent in [global, overseas] {
        assert!(fallback_members(parent).contains(backup));
    }
    let media_prefix = format!("static={},", localized("Maoxiong Emby"));
    assert_eq!(group_pattern(&media_prefix, resource), Some("^media$"));
    for removed in [
        "AI",
        "OpenAI",
        "Google",
        "YouTube",
        "Global Media",
        "Final",
        "Microsoft",
        "Telegram",
        "Exchange",
        "OneDrive",
        "Select 2",
        "Line",
        "Zalo",
        "TikTokShop",
        "DouYin",
        "Non-Main Select",
        "Cheap Auto",
        "Cheap Polling",
        "Cheap Hash",
    ] {
        assert!(!names.contains(&removed), "unwanted group: {removed}");
    }
    assert_eq!(
        names.iter().all(|name| name.is_ascii()),
        personal,
        "{names:?}"
    );
    for special in [
        "Taiwan",
        "Restricted Sites",
        "BiliBili",
    ] {
        assert_eq!(names.contains(&localized(special)), personal, "{special}");
    }
    let filters = section(output, "filter_remote");
    assert!(!filters.is_empty());
    assert!(!filters.iter().any(|line| line.contains("tag=DouYin,")));
    assert!(!filters.iter().any(|line| line.contains("tw_website.list")));
    // Check repository-owned domain resources offline. External resources and
    // client-specific local/remote priority still need device verification.
    let mut project_rules = Vec::new();
    for line in &filters {
        assert!(
            line.starts_with("https://") || line.starts_with("FILTER_REGION,"),
            "{line}"
        );
        assert!(line.contains("opt-parser="), "{line}");
        let forced = line
            .split_once("force-policy=")
            .map(|(_, tail)| tail.split(',').next().unwrap().trim());
        if let Some(destination) = forced {
            assert!(
                matches!(destination, "direct" | "reject") || names.contains(&destination),
                "undefined resource policy: {line}"
            );
        }
        if let Some(path) =
            line.strip_prefix("https://raw.githubusercontent.com/Monopink/mysub/main/")
        {
            let source_url = path.split_once(", tag=").unwrap().0;
            let source_path = source_url
                .split('#')
                .next()
                .unwrap()
                .split(',')
                .next()
                .unwrap();
            let content = std::fs::read_to_string(source_path).unwrap();
            let resource_policy = source_url.split_once("#policy=").map(|(_, policy)| policy);
            for rule in content
                .lines()
                .map(str::trim)
                .filter(|rule| !rule.is_empty() && !rule.starts_with('#'))
            {
                let fields: Vec<_> = rule.split(',').map(str::trim).collect();
                if line.ends_with("enabled=true") {
                    match fields.as_slice() {
                        [kind @ ("DOMAIN" | "DOMAIN-SUFFIX" | "DOMAIN-KEYWORD"), pattern] => {
                            assert!(line.contains("opt-parser=true"), "{line}");
                            let policy = urlencoding::decode(
                                resource_policy
                                    .unwrap_or_else(|| panic!("missing parser policy: {line}")),
                            )
                            .unwrap();
                            assert!(
                                matches!(policy.as_ref(), "direct" | "reject")
                                    || names.contains(&policy.as_ref()),
                                "undefined parser policy: {line}"
                            );
                            let qx_kind = match *kind {
                                "DOMAIN" => "host",
                                "DOMAIN-SUFFIX" => "host-suffix",
                                _ => "host-keyword",
                            };
                            project_rules.push(format!("{qx_kind}, {pattern}, {policy}"));
                        }
                        [kind @ ("host" | "host-suffix" | "host-keyword"), pattern, policy] => {
                            assert!(line.contains("opt-parser=false"), "{line}");
                            assert!(
                                matches!(*policy, "proxy" | "direct" | "reject"),
                                "invalid native rule policy: {rule}"
                            );
                            let destination = forced.unwrap_or(policy);
                            assert!(
                                matches!(destination, "proxy" | "direct" | "reject")
                                    || names.contains(&destination),
                                "invalid native rule policy: {rule}"
                            );
                            project_rules.push(format!("{kind}, {pattern}, {destination}"));
                        }
                        _ => panic!("malformed project rule: {rule}"),
                    }
                }
            }
        }
    }
    for removed in ["/Proxy/", "/Microsoft/", "/Google/", "/YouTube/"] {
        assert!(!filters.iter().any(|line| line.contains(removed)));
    }
    let resource_position = |reference: &str| {
        filters
            .iter()
            .position(|line| line.contains(reference))
            .unwrap_or_else(|| panic!("missing resource: {reference}"))
    };
    let google = filters[resource_position("/google-region.list")];
    assert!(google.contains(&format!("force-policy={overseas},")));
    assert!(google.ends_with("enabled=true"));
    for service in ["OpenAI", "Claude", "Gemini"] {
        let resource = filters
            .iter()
            .find(|line| line.contains(&format!("/{service}/")))
            .unwrap();
        assert!(
            resource.contains(&format!("force-policy={overseas},")),
            "{resource}"
        );
        assert!(resource.ends_with("enabled=true"));
    }
    for service in ["Apple", "PayPal", "Direct", "ChinaMedia", "China"] {
        let resource = filters
            .iter()
            .find(|line| line.contains(&format!("/{service}/")))
            .unwrap();
        assert!(
            resource.contains(&format!("force-policy={domestic},")),
            "{resource}"
        );
    }
    assert!(!filters
        .iter()
        .any(|line| line.contains("compatibility_exceptions.list")));
    for shared in ["tag=BlockHttpDNS,", "tag=Advertising,"] {
        assert!(filters[resource_position(shared)].ends_with("enabled=true"));
    }
    let login_position = resource_position("/public/rules/carrier-login.list#policy=reject");
    let login = filters[login_position];
    assert!(login.contains("opt-parser=true"));
    assert!(login.ends_with("enabled=true"));
    assert!(login_position < resource_position("/Direct/"));
    let attribution_position = resource_position("tag=IP Attribution,");
    let attribution = filters[attribution_position];
    let attribution_url = url::Url::parse(attribution.split(',').next().unwrap()).unwrap();
    let parameters: std::collections::HashMap<_, _> =
        url::form_urlencoded::parse(attribution_url.fragment().unwrap().as_bytes()).collect();
    assert_eq!(
        parameters["pset"],
        format!("^IP$@{}", localized("IP Attribution"))
    );
    let regout = fancy_regex::Regex::new(&format!("(?i){}", parameters["regout"])).unwrap();
    for rule in [
        "DOMAIN-SUFFIX,akamaized.net,DIRECT",
        "host-suffix, akamaized.net, direct",
    ] {
        assert!(regout.is_match(rule).unwrap(), "{rule}");
    }
    for rule in [
        "DOMAIN-SUFFIX,bilivideo.com,DIRECT",
        "DOMAIN-SUFFIX,akamaized.net,IP",
        "DOMAIN,edge.akamaized.net,DIRECT",
        "DOMAIN-SUFFIX,edge.akamaized.net,DIRECT",
        "DOMAIN,httpdns.bilivideo.com,REJECT",
    ] {
        assert!(!regout.is_match(rule).unwrap(), "{rule}");
    }
    assert!(attribution.contains("opt-parser=true"));
    assert!(!attribution.contains("force-policy="));
    assert!(attribution.ends_with("enabled=true"));
    assert!(attribution_position < resource_position("/Direct/"));
    for (source, tag) in [("Line", "Line"), ("Zalo", "Zalo"), ("Whatsapp", "WhatsApp")] {
        let position = resource_position(&format!("/rule/QuantumultX/{source}/{source}.list,"));
        let resource = filters[position];
        assert!(resource.contains(&format!("tag={tag}, force-policy={},", localized("Social"))));
        assert!(resource.contains("opt-parser=false"));
        assert!(resource.ends_with("enabled=true"));
        assert!(position < resource_position("/Direct/"));
    }
    assert_eq!(
        filters
            .iter()
            .filter(|line| line.contains(&format!("force-policy={},", localized("Social"))))
            .count(),
        3
    );
    assert!(resource_position("/google-region.list") < resource_position("/Direct/"));
    let domestic_ip = filters.last().unwrap();
    assert!(domestic_ip.starts_with("FILTER_REGION,"));
    assert!(domestic_ip.contains("inserted-resource=false"));
    assert!(domestic_ip.contains(&format!("force-policy={domestic},")));
    assert!(resource_position("/BlockHttpDNS/") < resource_position("FILTER_REGION,"));
    let ad_rules = filters.iter().find(|line| line.contains("tag=AdRules,"));
    let privacy = filters.iter().find(|line| line.contains("tag=Privacy,"));
    let bilibili = filters
        .iter()
        .find(|line| line.contains("tag=StreamingSE,"));
    assert_eq!(ad_rules.is_some(), personal);
    assert_eq!(privacy.is_some(), personal);
    assert_eq!(bilibili.is_some(), personal);
    if personal {
        assert!(ad_rules.unwrap().ends_with("enabled=false"));
        assert!(bilibili.unwrap().ends_with("enabled=false"));
        let privacy = privacy.unwrap();
        assert!(privacy.contains("force-policy=reject,"));
        assert!(privacy.ends_with("enabled=true"));
        let overseas_resource = filters[resource_position("/public/rules/overseas.list")];
        assert!(overseas_resource.contains("#policy=Overseas"));
        assert!(overseas_resource.contains(", tag=Overseas,"));
        assert!(overseas_resource.contains("opt-parser=true"));
        assert!(overseas_resource.ends_with("enabled=true"));
        let restricted_sites =
            filters[resource_position("/public/rules/provider-restricted-sites.list")];
        assert!(restricted_sites.contains("#policy=Restricted%20Sites"));
        assert!(restricted_sites.contains("opt-parser=true"));
        assert!(!restricted_sites.contains("force-policy="));
    }
    let rules: Vec<_> = section(output, "filter_local")
        .into_iter()
        .map(str::to_string)
        .collect();
    assert!(rules.iter().any(|line| line == "host, ad.12306.cn, direct"));
    assert!(rules
        .iter()
        .any(|line| line == "host, sdkapp.uve.weibo.com, direct"));
    assert_eq!(
        rules
            .iter()
            .any(|line| line == &format!("host-suffix, tw, {}", localized("Taiwan"))),
        personal
    );
    assert_eq!(policy(&rules, "unlisted.example"), global);
    assert_eq!(policy(&rules, "printer.lan"), "direct");
    assert!(!rules.iter().any(|line| line.starts_with("geoip,")));
    assert!(!rules.iter().any(|line| line.contains("182.254.116.0/24")));
    project_rules.extend(rules.iter().cloned());
    for host in [
        "www.google.com",
        "www.google.com.tw",
        "accounts.google.com",
        "myaccount.google.com",
        "mail.google.com",
        "imap.gmail.com",
        "mail-attachment.googleusercontent.com",
        "translate.google.com",
        "translate.googleapis.com",
        "oauth2.googleapis.com",
        "ssl.gstatic.com",
        "perplexity.ai",
        "cursor.sh",
        "cursor.com",
        "muse.ai",
        "metaaivm.com",
    ] {
        assert_eq!(policy(&project_rules, host), overseas, "{host}");
    }
    for host in [
        "youtube.com",
        "www.youtube.com",
        "rr1.googlevideo.com",
        "i.ytimg.com",
        "youtubei.googleapis.com",
        "drive.google.com",
        "photos.google.com",
        "dl.google.com",
        "google-analytics.com",
        "storage.googleapis.com",
        "lh3.googleusercontent.com",
        "www.google.com.evil.example",
    ] {
        assert_eq!(policy(&project_rules, host), global, "{host}");
    }
    for host in ["ad.12306.cn", "sdkapp.uve.weibo.com"] {
        assert_eq!(policy(&project_rules, host), "direct", "{host}");
    }
    for host in ["config.cmpassport.com", "opencloud.wostore.cn", "id6.me"] {
        assert_eq!(policy(&project_rules, host), "reject", "{host}");
    }
    assert_eq!(
        policy(&project_rules, "forum.example.tw"),
        if personal {
            localized("Taiwan")
        } else {
            global
        }
    );
    if personal {
        assert_eq!(policy(&rules, "play.embyclub.net"), "Maoxiong Emby");
        assert_eq!(policy(&project_rules, "news.rfa.org"), "Restricted Sites");
    }
    for rule in &rules {
        let fields: Vec<_> = rule.split(',').map(str::trim).collect();
        let destination = fields[if fields[0] == "final" { 1 } else { 2 }];
        assert!(matches!(destination, "direct" | "reject") || names.contains(&destination));
    }
    assert!(!section(output, "general")
        .iter()
        .any(|line| line.starts_with("udp_drop_list")));
    let dns = section(output, "dns");
    assert!(dns.contains(&"no-system"));
    assert!(!dns.contains(&"no-ipv6"));
    assert!(!dns
        .iter()
        .any(|line| line.replace(' ', "").starts_with("server=")));
    assert!(!section(output, "mitm").is_empty());
    for addon in ["task_local", "http_backend"] {
        assert_eq!(!section(output, addon).is_empty(), personal, "{addon}");
    }
    let rewrites = section(output, "rewrite_remote");
    for resource in &rewrites {
        assert!(resource.starts_with("https://"));
        assert!(resource.contains("opt-parser=false"));
        assert!(!resource.contains("ddgksf2013.top"));
        for removed in [
            "/QuantumultX/rewrite/rewrite.snippet",
            "Netease",
            "NetEase",
            "UnlockVip",
            "Youtube_CC.conf",
        ] {
            assert!(!resource.contains(removed), "{resource}");
        }
    }
    let shared_rewrites = ["bilibili-qx.conf", "Xiaohongshu.snippet", "YoutubeAds.conf"];
    for source in shared_rewrites {
        assert!(rewrites
            .iter()
            .any(|line| line.contains(source) && line.ends_with("enabled=true")));
    }
    assert!(!output.contains("p12"));
    assert!(!output.contains("passphrase"));
    if personal {
        for source in [
            "BaiduMaps.snippet",
            "BaiduNetdisk.snippet",
            "AmapAds.conf",
            "CainiaoAds.conf",
            "AdvertisingLite.conf",
            "Applet.conf",
            "UnblockURLinWeChat.conf",
            "DualSubs.Spotify.snippet",
            "Upgrade.conf",
            "DualSubs.YouTube.snippet",
        ] {
            assert!(
                rewrites
                    .iter()
                    .any(|line| line.contains(source) && line.ends_with("enabled=true")),
                "{source}"
            );
        }
        for source in ["AdvertisingScript.conf", "Ximalaya.conf"] {
            assert!(rewrites
                .iter()
                .any(|line| line.contains(source) && line.ends_with("enabled=false")));
        }
    } else {
        assert_eq!(rewrites.len(), shared_rewrites.len());
    }
}

fn chinese_policy(name: &str) -> &str {
    match name {
        "Global" => "墙外",
        "Overseas" => "海外",
        "Domestic" => "墙内",
        "Block" => "拦截",
        "Manual" => "手动选择",
        "TikTok Shop" => "TikTokShop",
        "Social" => "社交平台",
        "Exchanges" => "交易所",
        "iCloud Private Relay" => "iCloud 专用代理",
        "Taiwan" => "台湾网站",
        "Restricted Sites" => "机场屏蔽",
        "IP Attribution" => "IP归属地",
        "Carrier Login" => "手机号一键登录",
        "Maoxiong Emby" => "猫熊 Emby",
        "Main Auto" => "主要测速",
        "HK Auto" => "香港测速",
        "EA Auto" => "东亚测速",
        "JP Auto" => "日本测速",
        "SG Auto" => "新加坡测速",
        "TW Auto" => "台湾测速",
        "US Auto" => "美国测速",
        "Traffic Auto" => "流量测速",
        "Special Auto" => "特殊测速",
        "Backup Auto" => "备用测速",
        "Main Fallback" => "主要轮换",
        "HK Fallback" => "香港轮换",
        "EA Fallback" => "东亚轮换",
        "JP Fallback" => "日本轮换",
        "SG Fallback" => "新加坡轮换",
        "TW Fallback" => "台湾轮换",
        "US Fallback" => "美国轮换",
        "Traffic Fallback" => "流量轮换",
        "Special Fallback" => "特殊轮换",
        "Backup Fallback" => "备用轮换",
        "Main Balance" => "主要分流",
        "EA Balance" => "东亚分流",
        "Traffic Balance" => "流量分流",
        "Special Balance" => "特殊分流",
        "Backup Balance" => "备用分流",
        _ => name,
    }
}

#[tokio::test]
async fn shared_generated_policy_only_removes_configured_groups_and_rules() {
    for target in ["clash", "surge", "loon", "surfboard"] {
        let mut args = TemplateArgs::default();
        args.request_params.target = Some(target.into());
        let personal = ExternalSettings::load_from_file("embedded://base/config/personal.ini", &args)
            .await
            .unwrap();
        let shared =
            ExternalSettings::load_from_file("embedded://base/config/shared.ini", &args)
                .await
                .unwrap();

        let excluded = &shared.excluded_proxy_groups;
        assert!(!excluded.is_empty());
        assert_eq!(shared.enable_rule_generator, personal.enable_rule_generator);
        assert!(personal
            .excluded_proxy_groups
            .iter()
            .all(|name| excluded.contains(chinese_policy(name))));
        if target == "clash" {
            let output = export(&shared, &[], &SubconverterTarget::Clash, true).await;
            let yaml: Value = serde_yaml::from_str(&output).unwrap();
            let groups = yaml["proxy-groups"].as_sequence().unwrap();
            let mut next_profile_group = 0;
            for group in groups {
                let name = group["name"].as_str().unwrap();
                let offset = shared.custom_proxy_groups[next_profile_group..]
                    .iter()
                    .position(|expected| expected.name == name)
                    .unwrap_or_else(|| panic!("unexpected or reordered Shared group {name}"));
                let expected = &shared.custom_proxy_groups[next_profile_group + offset];
                next_profile_group += offset + 1;
                assert_eq!(group["name"], expected.name.as_str());
                assert!(!excluded.contains(&expected.name));
                assert!(group["icon"].as_str().unwrap().ends_with(".png"));
            }
            assert_eq!(groups[0]["name"], "墙外");
            assert_eq!(groups[0]["proxies"][0], "主要轮换");
            assert_eq!(
                yaml["dns"]["nameserver"][0],
                "https://1.1.1.1/dns-query#墙外"
            );
            assert!(yaml.get("x-subconverter").is_none());
        }
        for name in excluded.iter().filter(|name| {
            !personal
                .excluded_proxy_groups
                .iter()
                .any(|main_name| chinese_policy(main_name) == *name)
        }) {
            assert!(personal
                .custom_proxy_groups
                .iter()
                .any(|group| chinese_policy(&group.name) == *name));
        }
        assert!(!shared
            .custom_proxy_groups
            .iter()
            .any(|group| group.name == "iCloud 专用代理"));
        assert_eq!(
            shared
                .custom_proxy_groups
                .iter()
                .any(|group| group.name == "手机号一键登录"),
            false
        );
        assert_eq!(
            shared.custom_rulesets,
            personal.custom_rulesets
                .into_iter()
                .filter_map(|mut rule| {
                    let group = chinese_policy(&rule.group);
                    if excluded.contains(group) {
                        return None;
                    }
                    rule.group = group.to_owned();
                    Some(rule)
                })
                .collect::<Vec<_>>()
        );
        assert!(shared
            .custom_rulesets
            .iter()
            .any(|rule| rule.group == "海外" && rule.url.ends_with("/public/rules/overseas.list")));

        let retained: Vec<_> = personal
            .custom_proxy_groups
            .into_iter()
            .filter(|group| !excluded.contains(chinese_policy(&group.name)))
            .collect();
        assert_eq!(shared.custom_proxy_groups.len(), retained.len());
        for (actual, expected) in shared.custom_proxy_groups.iter().zip(retained) {
            assert_eq!(actual.name, chinese_policy(&expected.name));
            assert_eq!(actual.icon, expected.icon);
            assert_eq!(actual.group_type, expected.group_type);
            assert_eq!(actual.url, expected.url);
            assert_eq!(actual.interval, expected.interval);
            assert_eq!(actual.timeout, expected.timeout);
            assert_eq!(actual.tolerance, expected.tolerance);
            assert_eq!(actual.lazy, expected.lazy);
            let members: Vec<_> = expected
                .proxies
                .into_iter()
                .filter_map(|member| {
                    if let Some(name) = member.strip_prefix("[]") {
                        let name = chinese_policy(name);
                        return (!excluded.contains(name)).then(|| format!("[]{name}"));
                    }
                    Some(member)
                })
                .collect();
            assert_eq!(actual.proxies, members, "{}", actual.name);
        }
    }
}

#[tokio::test]
async fn shared_quanx_uses_its_own_native_template() {
    let mut args = TemplateArgs::default();
    args.request_params.target = Some("quanx".into());
    let profile = ExternalSettings::load_from_file("embedded://base/config/shared.ini", &args)
        .await
        .unwrap();
    assert!(profile.custom_proxy_groups.is_empty());
    assert!(profile.custom_rulesets.is_empty());
    assert_eq!(profile.enable_rule_generator, Some(false));
    assert_eq!(
        profile.quanx_rule_base,
        "embedded://base/base/quanx-universal.conf"
    );
    let output = export_partitioned_quanx("shared", false).await;
    assert_native_quanx(&output, false);
}

#[tokio::test]
async fn personal_clash_fields_use_the_same_group_names() {
    let mut args = TemplateArgs::default();
    args.request_params.target = Some("clash".into());
    args.request_params.new_name = Some(false);
    let profile = ExternalSettings::load_from_file("embedded://base/config/personal.ini", &args)
        .await
        .unwrap();
    assert_eq!(profile.custom_proxy_groups[0].name, "Global");
    assert_eq!(profile.custom_proxy_groups[0].proxies[0], "[]Main Fallback");
    assert!(profile
        .custom_rulesets
        .iter()
        .any(|rule| rule.url == "[]FINAL" && rule.group == "Global"));
    let template_values = profile.tpl_args.unwrap();
    assert_eq!(template_values["dns_proxy_group"], "Global");
}

#[tokio::test]
async fn nobase_exports_nodes_groups_and_rules_for_supported_clients() {
    for target in [
        SubconverterTarget::Clash,
        SubconverterTarget::Surge(3),
        SubconverterTarget::Loon,
        SubconverterTarget::QuantumultX,
        SubconverterTarget::Surfboard,
    ] {
        let mut args = TemplateArgs::default();
        args.request_params.target = Some(target.to_str());
        let profile = ExternalSettings::load_from_file("embedded://base/config/nobase.ini", &args)
            .await
            .unwrap();
        assert_eq!(profile.enable_rule_generator, Some(true));
        let configs: Vec<_> = profile
            .custom_rulesets
            .iter()
            .filter(|rule| rule.url.starts_with("[]") || rule.url.contains("/public/rules/"))
            .cloned()
            .collect();
        let content = prepare_profile_rulesets(&configs).await;

        let output = export(&profile, &content, &target, false).await;
        assert!(output.contains(&node().remark), "{}", target.to_str());
        let final_policy = "Global";
        let rules: Vec<String> = if target.is_clash() {
            let yaml: Value = serde_yaml::from_str(&output).unwrap();
            assert_eq!(yaml["proxy-groups"][0]["name"], final_policy);
            assert!(yaml["proxy-groups"][0]["icon"]
                .as_str()
                .is_some_and(|icon| icon.ends_with("/Global.png")));
            assert!(yaml.get("dns").is_none());
            serde_yaml::from_value(yaml["rules"].clone()).unwrap()
        } else {
            let (groups, rules) = if target == SubconverterTarget::QuantumultX {
                assert!(!section(&output, "server_local").is_empty());
                assert!(section(&output, "server_remote").is_empty());
                ("policy", "filter_local")
            } else {
                ("Proxy Group", "Rule")
            };
            assert!(section(&output, groups)
                .iter()
                .any(|line| line.contains("Global")));
            if matches!(
                target,
                SubconverterTarget::Loon | SubconverterTarget::QuantumultX
            ) {
                assert!(section(&output, groups).iter().any(|line| {
                    line.contains("Global")
                        && line.contains("img-url=")
                        && line.ends_with("/Global.png")
                }));
            }
            section(&output, rules)
                .into_iter()
                .map(str::to_string)
                .collect()
        };
        assert!(policy(&rules, "printer.lan").eq_ignore_ascii_case("direct"));
        assert_eq!(policy(&rules, "unlisted.example"), final_policy);
        assert_eq!(
            rules.iter().any(|rule| rule.starts_with("GEOSITE,")),
            target == SubconverterTarget::Clash,
            "{}",
            target.to_str()
        );
    }
}

#[tokio::test]
async fn primary_profiles_export_complete_configs_for_supported_clients() {
    for name in ["lite", "office", "personal", "apple-tv"] {
        for target in [
            SubconverterTarget::Clash,
            SubconverterTarget::Surge(3),
            SubconverterTarget::Loon,
            SubconverterTarget::QuantumultX,
            SubconverterTarget::Surfboard,
        ] {
            let mut args = TemplateArgs::default();
            args.request_params.target = Some(target.to_str());
            let profile = ExternalSettings::load_from_file(
                &format!("embedded://base/config/{name}.ini"),
                &args,
            )
            .await
            .unwrap();
            let content = prepare_profile_rulesets(&profile.custom_rulesets).await;

            let output = export(&profile, &content, &target, true).await;
            if name == "apple-tv" && target == SubconverterTarget::QuantumultX {
                assert!(profile.custom_proxy_groups.is_empty());
                assert!(profile.custom_rulesets.is_empty());
                assert_eq!(profile.enable_rule_generator, Some(false));
                assert!(section(&output, "server_local").is_empty());
                assert!(section(&output, "server_remote")[0]
                    .starts_with("https://sub.example/phone?target=quanx&list=true, tag=Nodes,"));
                let groups = section(&output, "policy");
                for name in ["Maoxiong Emby", "69yun Emby"] {
                    assert!(groups.iter().any(|line| line
                        .starts_with(&format!("available={name}, server-tag-regex=(?i)emby,"))
                        && line.contains("img-url=")));
                }
                assert!(groups
                    .iter()
                    .any(|line| line.starts_with("static=Global, Main Fallback, proxy,")));
                assert!(groups
                    .iter()
                    .any(|line| line.starts_with("static=Apple Media, direct, Apple Proxy,")));
                assert!(groups
                    .iter()
                    .all(|line| line.contains("img-url=") && !line.contains("Backup Fallback")));
                let remote = section(&output, "filter_remote");
                let media = remote
                    .iter()
                    .position(|line| line.contains("tag=Apple Media,"))
                    .unwrap();
                let direct = remote
                    .iter()
                    .position(|line| line.contains("tag=Apple Direct,"))
                    .unwrap();
                assert!(media < direct);
                assert!(remote.iter().any(|line| line.starts_with(
                    "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/maoxiong-emby.list#policy="
                )));
                assert!(remote.iter().any(|line| line.starts_with(
                    "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/69yun-emby.list#policy="
                )));
                assert!(remote
                    .iter()
                    .any(|line| line.contains("tag=BiliBili, force-policy=direct,")));
                let domestic_ip = remote.last().unwrap();
                assert!(domestic_ip.starts_with("FILTER_REGION,"));
                assert!(domestic_ip.contains("force-policy=direct, inserted-resource=false,"));
                assert_eq!(section(&output, "filter_local"), ["final, Global"]);
                continue;
            }
            if name == "personal" && target == SubconverterTarget::QuantumultX {
                assert!(profile.custom_proxy_groups.is_empty());
                assert!(profile.custom_rulesets.is_empty());
                assert_eq!(profile.enable_rule_generator, Some(false));
                let output = export_partitioned_quanx("personal", true).await;
                assert_native_quanx(&output, true);
                continue;
            }
            let native_proxy = target == SubconverterTarget::QuantumultX;
            let single_group_policy = if target.is_clash() {
                "手动选择"
            } else if native_proxy {
                "proxy"
            } else {
                "PROXY"
            };
            assert!(!output.is_empty(), "{name}/{}", target.to_str());
            assert!(!output.contains("{{"), "{output}");
            let expected_groups: Vec<_> = profile
                .custom_proxy_groups
                .iter()
                .filter(|group| {
                    !group.omit_if_empty
                        || (name == "office"
                            && matches!(
                            group.name.as_str(),
                            "主要测速" | "主要轮换" | "香港测速" | "香港轮换"
                            ))
                })
                .collect();
            if name == "office" {
                let group_members = |name: &str| {
                    profile
                        .custom_proxy_groups
                        .iter()
                        .find(|group| group.name == name)
                        .unwrap()
                        .proxies
                        .iter()
                        .map(|member| member.strip_prefix("[]").unwrap_or(member).to_string())
                        .collect::<Vec<_>>()
                };
                let regional_choices = [
                    "主要轮换",
                    "主要测速",
                    "香港轮换",
                    "香港测速",
                    "东亚轮换",
                    "东亚测速",
                    "日本轮换",
                    "日本测速",
                    "新加坡轮换",
                    "新加坡测速",
                    "台湾轮换",
                    "台湾测速",
                    "美国轮换",
                    "美国测速",
                ];
                let non_ea_choices = [
                    "主要轮换",
                    "主要测速",
                    "香港轮换",
                    "香港测速",
                    "日本轮换",
                    "日本测速",
                    "新加坡轮换",
                    "新加坡测速",
                    "台湾轮换",
                    "台湾测速",
                    "美国轮换",
                    "美国测速",
                ];
                let manual_choice = single_group_policy;
                let mut tiktok_choices = vec!["东亚轮换", "东亚测速"];
                tiktok_choices.extend(non_ea_choices);
                tiktok_choices.extend(["墙外", "墙内", manual_choice]);
                tiktok_choices
                    .push("泰国|菲律宾|印度尼西亚|印尼|马来|越南|新加坡|🇹🇭|🇵🇭|🇮🇩|🇲🇾|🇻🇳|🇸🇬");
                let mut tiktok_shop_choices = vec!["DIRECT", "TikTok", "墙外", "墙内"];
                tiktok_shop_choices.extend(regional_choices);
                tiktok_shop_choices.push(manual_choice);
                let mut social_choices = vec!["墙外", "墙内"];
                social_choices.extend(regional_choices);
                social_choices.extend([
                    manual_choice,
                    "泰国|菲律宾|印度尼西亚|印尼|马来|越南|新加坡|🇹🇭|🇵🇭|🇮🇩|🇲🇾|🇻🇳|🇸🇬",
                ]);
                let mut ai_choices = vec!["东亚轮换", "东亚测速"];
                ai_choices.extend(non_ea_choices);
                ai_choices.extend(["墙外", "墙内", manual_choice]);
                assert_eq!(
                    group_members("TikTok"),
                    tiktok_choices
                        .into_iter()
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                );
                assert_eq!(
                    group_members("TikTokShop"),
                    tiktok_shop_choices
                        .into_iter()
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                );
                assert_eq!(
                    group_members("社交平台"),
                    social_choices
                        .into_iter()
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                );
                assert_eq!(
                    group_members("AI 服务"),
                    ai_choices
                        .into_iter()
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                );
            }
            let rules: Vec<String>;
            let group_names: Vec<String>;
            if target.is_clash() {
                let yaml: Value = serde_yaml::from_str(&output).unwrap();
                rules = yaml["rules"]
                    .as_sequence()
                    .unwrap()
                    .iter()
                    .map(|rule| rule.as_str().unwrap().to_string())
                    .collect();
                let empty_groups = Vec::new();
                let groups = yaml["proxy-groups"].as_sequence().unwrap_or(&empty_groups);
                group_names = groups
                    .iter()
                    .map(|group| group["name"].as_str().unwrap().to_string())
                    .collect();
                assert_eq!(yaml["proxies"][0]["name"], node().remark);
                assert!(yaml.get("x-subconverter").is_none());
                let mut next_profile_group = 0;
                for group in groups {
                    let name = group["name"].as_str().unwrap();
                    let offset = profile.custom_proxy_groups[next_profile_group..]
                        .iter()
                        .position(|expected| expected.name == name)
                        .unwrap_or_else(|| panic!("{name}/{}: unexpected or reordered group", target.to_str()));
                    let expected = &profile.custom_proxy_groups[next_profile_group + offset];
                    next_profile_group += offset + 1;
                    assert_eq!(group["icon"].as_str(), expected.icon.as_deref());
                    assert!(
                        expected.icon.is_some(),
                        "{name}/{}: {}",
                        target.to_str(),
                        expected.name
                    );
                }
                assert_eq!(yaml["dns"]["respect-rules"], true);
                assert_eq!(yaml["allow-lan"], name == "personal");
                assert_eq!(yaml.get("external-controller").is_some(), name == "personal");
                let dns_group = match name {
                    "lite" => single_group_policy,
                    "office" => "墙外",
                    _ => "Global",
                };
                assert_eq!(
                    yaml["dns"]["nameserver"][0],
                    format!("https://1.1.1.1/dns-query#{dns_group}")
                );
                if name == "apple-tv" {
                    for group in groups {
                        match group["type"].as_str().unwrap() {
                            "fallback" => {
                                assert!(group.get("lazy").is_none() || group["lazy"] == true);
                                assert_eq!(group["interval"], 300);
                            }
                            "select" => {}
                            other => panic!("unexpected Apple TV group type {other}"),
                        }
                        match group["name"].as_str().unwrap() {
                            "Apple Media" => assert_eq!(group["proxies"][0], "DIRECT"),
                            _ => {}
                        }
                    }
                }
                for group in groups {
                    for entry in group["proxies"].as_sequence().unwrap() {
                        let entry = entry.as_str().unwrap();
                        assert!(
                            matches!(entry, "DIRECT" | "REJECT")
                                || entry == node().remark
                                || group_names.iter().any(|name| name == entry),
                            "undefined group member {entry}"
                        );
                    }
                }
            } else {
                let quanx = target == SubconverterTarget::QuantumultX;
                let rule_section = if quanx { "filter_local" } else { "Rule" };
                let group_section = if quanx { "policy" } else { "Proxy Group" };
                rules = section(&output, rule_section)
                    .into_iter()
                    .map(str::to_string)
                    .collect();
                let groups = section(&output, group_section);
                group_names = groups
                    .iter()
                    .map(|line| {
                        let (key, value) = line.split_once('=').unwrap();
                        if quanx {
                            value.split(',').next().unwrap().trim().to_string()
                        } else {
                            key.trim().to_string()
                        }
                    })
                    .chain(section(&output, "Proxy").into_iter().filter_map(|line| {
                        let (key, value) = line.split_once('=')?;
                        (key.trim() != "DIRECT" && matches!(value.trim(), "direct" | "reject"))
                            .then(|| key.trim().to_string())
                    }))
                    .collect();
                let node_section = if quanx { "server_local" } else { "Proxy" };
                assert!(
                    section(&output, node_section)
                        .iter()
                        .any(|line| line.contains(&node().remark)),
                    "{name}/{}: missing node",
                    target.to_str()
                );
                for line in groups.iter().copied().chain(section(&output, node_section)) {
                    assert!(!line.ends_with('='), "malformed INI entry: {line}");
                }
                for line in &groups {
                    if quanx || target == SubconverterTarget::Loon {
                        let (key, value) = line.split_once('=').unwrap();
                        let group_name = if quanx {
                            value.split(',').next().unwrap().trim()
                        } else {
                            key.trim()
                        };
                        let expected = profile
                            .custom_proxy_groups
                            .iter()
                            .find(|group| group.name == group_name)
                            .unwrap();
                        let icon = expected.icon.as_deref().unwrap();
                        assert!(
                            line.ends_with(&format!("img-url={icon}")),
                            "{name}/{}: {line}",
                            target.to_str()
                        );
                    }
                    let members = line.split_once('=').unwrap().1.split(',').skip(1);
                    for member in members.map(str::trim).filter(|value| !value.contains('=')) {
                        assert!(
                            matches!(member, "DIRECT" | "REJECT" | "direct" | "reject")
                                || (native_proxy && member == "proxy")
                                || member == node().remark
                                || group_names.iter().any(|name| name == member),
                            "{name}/{}: undefined member {member}",
                            target.to_str()
                        );
                    }
                }
                let general = section(&output, if quanx { "general" } else { "General" });
                assert!(!general.is_empty());
                let dns_section = section(&output, "dns");
                let dns = if quanx { &dns_section } else { &general };
                assert!(dns.iter().any(|line| line.contains("https://")));
                for unwanted in ["MITM", "Script", "Remote Rewrite", "http_backend"] {
                    assert!(
                        section(&output, unwanted).is_empty(),
                        "{unwanted}: {output}"
                    );
                }
                for addon in ["mitm", "rewrite_remote", "task_local"] {
                    assert!(
                        section(&output, addon).is_empty(),
                        "{name}/{}: unexpected {addon} configuration",
                        target.to_str()
                    );
                }
            }
            assert!(!rules.is_empty());
            let final_policy = if name == "lite" {
                single_group_policy
            } else if name == "office" {
                "墙外"
            } else {
                "Global"
            };
            assert_eq!(policy(&rules, "unlisted.example"), final_policy);
            let direct = if target == SubconverterTarget::QuantumultX {
                "direct"
            } else {
                "DIRECT"
            };
            assert_eq!(policy(&rules, "printer.lan"), direct);
            if name == "lite" {
                assert_eq!(policy(&rules, "www.example.cn"), direct);
                if target == SubconverterTarget::Clash {
                    assert!(rules.ends_with(&[
                        "GEOSITE,geolocation-cn,DIRECT".into(),
                        "GEOIP,CN,DIRECT,no-resolve".into(),
                        format!("MATCH,{single_group_policy}"),
                    ]));
                }
            }
            if name == "lite" {
                let explicit_rules = &rules[..rules.len() - 1];
                if native_proxy {
                    assert!(group_names.is_empty());
                } else {
                    assert_eq!(group_names, [single_group_policy]);
                }
                for host in ["www.tiktok.com", "api.isnssdk.com"] {
                    assert_eq!(
                        policy(explicit_rules, host),
                        single_group_policy,
                        "{name}/{host}"
                    );
                }
                for host in [
                    "nydus.battle.net",
                    "iir.blizzard.com",
                    "seller.tiktokshopglobalselling.com",
                ] {
                    assert_eq!(policy(explicit_rules, host), direct, "{name}/{host}");
                }
            }
            for rule in &rules {
                let fields: Vec<_> = rule.split(',').collect();
                let destination = if matches!(fields[0], "MATCH" | "FINAL" | "final") {
                    fields[1]
                } else {
                    fields[2]
                };
                assert!(
                    matches!(destination, "DIRECT" | "REJECT" | "direct" | "reject")
                        || (native_proxy && destination == "proxy")
                        || group_names.iter().any(|name| name == destination),
                    "undefined rule policy: {rule}"
                );
            }
            if name == "office" {
                assert_eq!(
                    group_names,
                    expected_groups
                        .iter()
                        .map(|group| group.name.clone())
                        .collect::<Vec<_>>()
                );
                for (host, group) in [
                    ("ip.fm", "墙外"),
                    ("chatgpt.com", "AI 服务"),
                    ("onedrive.live.com", "墙内"),
                    ("www.tiktok.com", "TikTok"),
                    ("seller.tiktokshopglobalselling.com", "TikTokShop"),
                    ("youtube.com", "墙外"),
                ] {
                    assert_eq!(policy(&rules, host), group, "{host}");
                }
            }
            if name == "personal" {
                for host in ["perplexity.ai", "cursor.com", "muse.ai", "metaaivm.com"] {
                    assert_eq!(policy(&rules, host), "Overseas", "{host}");
                }
                for group in ["Carrier Login", "iCloud Private Relay"] {
                    assert_eq!(
                        group_names.iter().any(|name| name == group),
                        false,
                        "{}: {group}",
                        target.to_str()
                    );
                }
                assert_eq!(
                    profile
                        .custom_rulesets
                        .iter()
                        .any(|rule| rule.url.ends_with("/public/rules/carrier-login.list")),
                    false,
                    "{}: Carrier Login ruleset",
                    target.to_str()
                );
                assert_eq!(
                    profile.custom_rulesets.iter().any(|rule| {
                        rule.url
                            .to_ascii_lowercase()
                            .ends_with("/icloudprivaterelay/icloudprivaterelay.list")
                    }),
                    false,
                    "{}: iCloud Private Relay ruleset",
                    target.to_str()
                );
                assert_eq!(policy(&rules, "spoprod-a.akamaihd.net"), "OneDrive");
                assert_eq!(policy(&rules, "download.microsoft.com"), "Domestic");
                assert_eq!(policy(&rules, "unrelated.edgesuite.net"), final_policy);
                assert_eq!(policy(&rules, "news.rfa.org"), "Restricted Sites");
                assert!(
                    rules.iter().any(|line| line.contains("t.me")),
                    "{}: {rules:?}",
                    target.to_str()
                );
            }
            if name == "apple-tv" {
                for (host, expected) in [
                    ("www.youtube.com", "YouTube"),
                    ("accounts.spotify.com", "Global"),
                    ("stream.embyclub.net", "Maoxiong Emby"),
                    ("emby3.69yun69.com", "69yun Emby"),
                    ("stream.bilivideo.com", "DIRECT"),
                    ("appleid.apple.com", "DIRECT"),
                    ("tv.apple.com", "Apple Media"),
                    ("hls-svod.itunes.apple.com", "Apple Media"),
                    ("music.apple.com", "Apple Media"),
                    ("fitness.apple.com", "Apple Media"),
                    ("unrelated.akamaized.net", "Global"),
                ] {
                    assert_eq!(policy(&rules, host), expected, "{host}");
                }
            }
        }
    }
}

#[tokio::test]
async fn apple_tv_routes_emby_labels_and_prefers_region_names_over_flags() {
    let mut args = TemplateArgs::default();
    args.request_params.target = Some("clash".into());
    let profile = ExternalSettings::load_from_file("embedded://base/config/apple-tv.ini", &args)
        .await
        .unwrap();
    let names = [
        "香港-福利-0.5x",
        "香港-EMBY",
        "香港-免流",
        "免费-日本01",
        "日本-普通",
        "新加坡-1x",
        "台湾-家宽",
        "🇺🇲 02",
        "🇺🇸 印度尼西亚",
        "🇭🇰 美国",
    ];
    let nodes: Vec<_> = names
        .iter()
        .map(|name| Proxy {
            remark: (*name).into(),
            ..node()
        })
        .collect();
    let cases: &[(&str, &[&str])] = &[
        ("Global", &[names[0], names[4], names[5], names[6]]),
        ("YouTube", &[names[0], names[4], names[5], names[6]]),
        ("Hong Kong", &names[0..1]),
        ("Japan", &names[4..5]),
        ("Singapore", &names[5..6]),
        ("Taiwan", &names[6..7]),
        ("United States", &[names[7], names[9]]),
        ("Maoxiong Emby", &names[1..2]),
        ("69yun Emby", &names[1..2]),
    ];
    for &(name, expected) in cases {
        let group = profile
            .custom_proxy_groups
            .iter()
            .find(|group| group.name == name)
            .unwrap();
        let mut members = Vec::new();
        for selector in &group.proxies {
            group_generate(
                selector,
                &nodes,
                &mut members,
                true,
                &ExtraSettings::default(),
            );
        }
        assert_eq!(members, expected, "{name}");
    }
}
