use mysub::{render_template, TemplateArgs};

fn render(template: &str, target: &str) -> String {
    let mut args = TemplateArgs::default();
    args.request_params.target = Some(target.into());
    render_template(template, &args, "base").unwrap()
}

fn config_lines(rendered: &str, prefix: &str) -> Vec<String> {
    rendered
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with(prefix))
        .map(str::to_owned)
        .collect()
}

#[test]
fn personal_and_shared_compose_distinct_scenarios_without_group_name_collisions() {
    for target in ["clash", "surge", "loon", "surfboard"] {
        let personal = render(include_str!("../base/config/personal.ini"), target);
        let shared = render(include_str!("../base/config/shared.ini"), target);
        assert!(personal.contains("allow_lan=true"), "{target}");
        assert!(personal.contains("clash_external_controller=true"), "{target}");
        assert!(shared.contains("allow_lan=false"), "{target}");
        assert!(shared.contains("clash_external_controller=false"), "{target}");
        assert!(shared.contains("exclude_proxy_group="), "{target}");

        for config in [&personal, &shared] {
            let groups = config_lines(config, "custom_proxy_group=")
                .into_iter()
                .filter_map(|line| line.split_once('`').map(|(name, _)| name.to_owned()))
                .collect::<Vec<_>>();
            let unique = groups.iter().collect::<std::collections::HashSet<_>>();
            assert_eq!(groups.len(), unique.len(), "{target}: {groups:?}");
            assert!(!groups.is_empty(), "{target}");
        }
    }
}

#[test]
fn source_classification_is_ordered_and_region_groups_require_primary_pool() {
    let personal = render(include_str!("../base/config/personal.ini"), "clash");
    let selection = config_lines(&personal, "node_pool=");
    assert_eq!(selection.len(), 7);
    assert!(selection[0].starts_with("node_pool=excluded`"));
    assert!(selection[1].starts_with("node_pool=individual`"));
    assert!(selection[2].starts_with("node_pool=media`"));
    assert!(selection[2].contains("仅限.*emby"));
    assert!(selection[3].starts_with("node_pool=backup`"));
    assert!(selection[4].contains("!!NUMBER_GT=2:"));
    assert!(selection[5].starts_with("node_pool=primary`"));
    assert!(selection[6].starts_with("node_pool=unassigned`"));
    assert!(personal.contains("node_drop_pool=excluded"));
    assert!(personal.contains("require_proxy_group=Manual"));

    let automatic = config_lines(&personal, "custom_proxy_group=")
        .into_iter()
        .filter(|line| {
            line.contains("url-test`")
                || line.contains("fallback`")
                || line.contains("load-balance`")
        })
        .collect::<Vec<_>>();
    assert!(automatic.iter().all(|line| line.contains("!!OPTIONAL")));
    assert!(automatic
        .iter()
        .filter(|line| line.contains("REGION="))
        .all(|line| line.contains("!!POOL=^primary$&&!!REGION=")));
    for key in ["main_auto", "main_fallback", "main_balance"] {
        let line = automatic
            .iter()
            .find(|line| line.starts_with(&format!("custom_proxy_group={key}")))
            .unwrap_or_else(|| {
                let display = match key {
                    "main_auto" => "Main Auto",
                    "main_fallback" => "Main Fallback",
                    _ => "Main Balance",
                };
                automatic
                    .iter()
                    .find(|line| line.starts_with(&format!("custom_proxy_group={display}`")))
                    .unwrap()
            });
        assert!(line.contains("!!POOL=^primary$"), "{line}");
        assert!(!line.contains("!!REGION="), "{line}");
    }
    let regions = config_lines(&personal, "node_region=");
    let first_flag = regions
        .iter()
        .position(|line| line.contains("🇭🇰"))
        .unwrap();
    let flags = ["🇭🇰", "🇹🇼", "🇯🇵", "🇸🇬", "🇮🇩", "🇮🇳", "🇵🇭", "🇲🇾", "🇹🇭", "🇻🇳", "🇰🇷", "🇺🇸", "🇺🇲"];
    assert!(regions[..first_flag]
        .iter()
        .all(|line| flags.iter().all(|flag| !line.contains(flag))));
    assert!(automatic.iter().any(|line| {
        line.contains("Special Auto")
            && line.contains("!!POOL=^backup$&&!!SOURCE_TAG=^yiyuan$")
    }));
    assert!(automatic.iter().any(|line| {
        line.contains("Traffic Auto")
            && line.contains("!!POOL=^primary$&&!!SOURCE_TAG=^69yun$")
    }));
    let groups = config_lines(&personal, "custom_proxy_group=");
    for name in ["TikTok`", "Social`", "Taiwan`", "PayPal`"] {
        let line = groups
            .iter()
            .find(|line| line.starts_with(&format!("custom_proxy_group={name}")))
            .unwrap();
        assert!(line.contains("!!POOL=^primary$"), "{line}");
    }
}

#[test]
fn personal_and_shared_entries_keep_their_expected_labels_and_nobase_omits_client_bases() {
    let personal = render(include_str!("../base/config/personal.ini"), "clash");
    let shared = render(include_str!("../base/config/shared.ini"), "clash");
    let nobase = render(include_str!("../base/config/nobase.ini"), "clash");
    assert!(personal.contains("custom_proxy_group=Global`"));
    assert!(shared.contains("custom_proxy_group=墙外`"));
    assert!(nobase.contains("custom_proxy_group=Global`"));
    assert!(nobase.contains("require_proxy_group=Manual"));
    for base in [
        "clash_rule_base=",
        "surge_rule_base=",
        "loon_rule_base=",
        "quanx_rule_base=",
        "surfboard_rule_base=",
    ] {
        assert!(!nobase.lines().any(|line| line.starts_with(base)), "{base}");
    }
    assert!(nobase.contains("allow_lan=false"));
    let shared_exclusions = config_lines(&shared, "exclude_proxy_group=");
    assert!(!shared_exclusions.iter().any(|line| line.ends_with("备用轮换")));
    assert!(config_lines(&shared, "custom_proxy_group=")
        .iter()
        .any(|line| line.starts_with("custom_proxy_group=备用轮换`")));
}

#[test]
fn quanx_scenario_entries_keep_source_selection_configuration() {
    for (template, expected_base) in [
        (
            include_str!("../base/config/personal.ini"),
            "quanx_rule_base=embedded://base/base/quanx-main.conf",
        ),
        (
            include_str!("../base/config/shared.ini"),
            "quanx_rule_base=embedded://base/base/quanx-universal.conf",
        ),
    ] {
        let rendered = render(template, "quanx");
        assert!(rendered.contains(expected_base));
        assert!(rendered.contains("node_drop_pool=excluded"));
        assert!(rendered.contains("node_region=hk`!!ORIGINAL="));
        assert!(rendered.contains("require_proxy_group="));
    }
}

#[test]
fn quanx_native_resources_are_partitioned_only_for_personal_and_shared() {
    let resource_template = include_str!("../base/config/quanx-native.tpl");
    for id in ["primary", "backup", "individual", "media", "media-other", "unassigned"] {
        assert!(
            resource_template.contains(&format!("quanx_resource={id}`")),
            "missing Quantumult X resource {id}"
        );
    }
    assert!(resource_template.contains("!!SOURCE_TAG=^maoxiong$"));
    assert!(resource_template.contains(
        "quanx_resource=media-other`!!POOL=^media$&&!!NOT_SOURCE_TAG=^maoxiong$"
    ));

    let personal = render(include_str!("../base/config/personal.ini"), "quanx");
    let shared = render(include_str!("../base/config/shared.ini"), "quanx");
    let apple_tv = render(include_str!("../base/config/apple-tv.ini"), "quanx");
    assert!(personal.contains("quanx_rule_base=embedded://base/base/quanx-main.conf"));
    assert!(shared.contains("quanx_rule_base=embedded://base/base/quanx-universal.conf"));
    assert!(apple_tv.contains("quanx_rule_base=embedded://base/base/quanx-apple-tv.conf"));
    assert!(personal.contains("quanx_resource=primary`!!POOL=^primary$"));
    assert!(shared.contains("quanx_resource=primary`!!POOL=^primary$"));
    assert!(!apple_tv.contains("quanx_resource="));
    assert!(!personal.contains("reserve_node_name=Individual"));
    assert!(!shared.contains("reserve_node_name=单节点"));
    for name in ["Global", "Manual", "Main Fallback", "Backup Fallback"] {
        assert!(
            personal.contains(&format!("reserve_node_name={name}")),
            "Personal missing reserved native policy name {name}"
        );
    }
    for name in ["墙外", "手动选择", "主要轮换", "备用轮换"] {
        assert!(
            shared.contains(&format!("reserve_node_name={name}")),
            "Shared missing localized native policy name {name}"
        );
    }

    let native = render(include_str!("../base/base/quanx-main.conf"), "quanx");
    assert!(!native.contains("{{"));
    assert!(!native.contains("static=Individual,"));
    let universal = render(include_str!("../base/base/quanx-universal.conf"), "quanx");
    assert!(!universal.contains("static=单节点,"));
    for name in ["墙外", "海外"] {
        let group = config_lines(&universal, &format!("static={name},"));
        assert!(group[0].contains("resource-tag-regex=^individual$"));
    }
    let policy_lines = config_lines(&native, "static=");
    let selector = |line: &str| {
        line.split(", ")
            .find_map(|field| field.strip_prefix("server-tag-regex="))
            .expect("missing region selector")
            .to_owned()
    };
    let taiwan = policy_lines
        .iter()
        .find(|line| line.starts_with("static=Taiwan,"))
        .unwrap();
    let taiwan_auto = config_lines(&native, "url-latency-benchmark=TW Auto,");
    assert_eq!(selector(taiwan), selector(&taiwan_auto[0]));
    let global = policy_lines
        .iter()
        .find(|line| line.starts_with("static=Global,"))
        .unwrap();
    assert!(global.find("Main Fallback").unwrap() < global.find("Main Auto").unwrap());
    assert!(global.contains("Manual"), "{global}");
    assert!(global.contains("resource-tag-regex=^individual$"), "{global}");
    let overseas = policy_lines
        .iter()
        .find(|line| line.starts_with("static=Overseas,"))
        .unwrap();
    assert!(overseas.contains("Manual"), "{overseas}");
    assert!(overseas.contains("resource-tag-regex=^individual$"), "{overseas}");
    for name in ["Social", "Spotify", "BiliBili", "Restricted Sites"] {
        let line = policy_lines
            .iter()
            .find(|line| line.starts_with(&format!("static={name},")))
            .unwrap_or_else(|| panic!("missing native group {name}"));
        assert!(line.contains("resource-tag-regex=^primary$"), "{line}");
    }
    for (name, resource) in [
        ("Manual", "^(primary|backup|individual|media|media-other|unassigned)$"),
        ("Maoxiong Emby", "^media$"),
        ("Backup Fallback", "^backup$"),
    ] {
        let line = policy_lines
            .iter()
            .find(|line| line.starts_with(&format!("static={name},")))
            .unwrap_or_else(|| panic!("missing native group {name}"));
        assert!(line.contains(&format!("resource-tag-regex={resource}")), "{line}");
    }
    assert!(policy_lines
        .iter()
        .any(|line| line.starts_with("static=Backup Fallback,")
            && line.contains("resource-tag-regex=^backup$")));
}

#[test]
fn templates_select_domestic_geosite() {
    for (target, new_name, expected) in [
        ("clash", None, true),
        ("clash", Some(true), true),
        ("clash", Some(false), false),
        ("clashr", Some(true), false),
        ("surge", None, false),
        ("loon", None, false),
        ("surfboard", None, false),
        ("quanx", None, false),
    ] {
        let mut args = TemplateArgs::default();
        args.request_params.target = Some(target.into());
        args.request_params.new_name = new_name;
        for (template, policy) in [
            (include_str!("../base/config/shared.ini"), "墙内"),
            (include_str!("../base/config/lite.ini"), "DIRECT"),
        ] {
            let rendered = render_template(template, &args, "base").unwrap();
            assert_eq!(
                rendered.contains(&format!("ruleset={policy},[]GEOSITE,geolocation-cn")),
                expected,
                "{policy} {target} {new_name:?}"
            );
        }
    }
}
