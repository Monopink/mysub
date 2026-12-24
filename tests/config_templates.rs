use mysub::{render_template, TemplateArgs};

#[test]
fn nobase_uses_main_policy_without_scenario_bases() {
    for target in [
        "clash",
        "shadowrocket",
        "surge",
        "loon",
        "surfboard",
        "quanx",
    ] {
        let mut args = TemplateArgs::default();
        args.request_params.target = Some(target.into());
        let main_template = if target == "quanx" {
            include_str!("../base/config/shared.ini")
        } else {
            include_str!("../base/config/main.ini")
        };
        let main = render_template(main_template, &args, "base").unwrap();
        let nobase =
            render_template(include_str!("../base/config/nobase.ini"), &args, "base").unwrap();

        let expected: Vec<_> = main
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with(';'))
            .filter(|line| {
                !line
                    .split_once('=')
                    .is_some_and(|(key, _)| key.ends_with("_rule_base"))
            })
            .collect();
        let actual: Vec<_> = nobase
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with(';'))
            .collect();
        assert_eq!(actual, expected, "{target}");
    }
}

#[test]
fn templates_select_domestic_geosite() {
    for (target, new_name, expected) in [
        ("clash", None, true),
        ("clash", Some(true), true),
        ("clash", Some(false), false),
        ("clashr", Some(true), false),
        ("shadowrocket", None, false),
        ("surge", None, false),
        ("loon", None, false),
        ("surfboard", None, false),
        ("quanx", None, false),
    ] {
        let mut args = TemplateArgs::default();
        args.request_params.target = Some(target.into());
        args.request_params.new_name = new_name;
        for (template, policy) in [
            (include_str!("../base/config/shared.ini"), "Domestic"),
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
