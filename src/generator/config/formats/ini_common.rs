//! Shared INI structure operations. Client field syntax stays in its adapter.
use crate::generator::config::group::group_generate;
use crate::generator::ruleconvert::ruleset_to_ini::IniDialect;
use crate::models::{ExtraSettings, Proxy, ProxyGroupConfigs, ProxyGroupType};
use crate::utils::ini_reader::IniReader;
use crate::utils::string::{join, to_lower};

pub fn parse_base(content: &str, nodelist: bool, client: &str) -> Result<IniReader, String> {
    let mut ini = IniReader::new();
    ini.store_any_line = true;
    for section in [
        "General",
        "Replica",
        "Rule",
        "MITM",
        "Script",
        "Host",
        "URL Rewrite",
        "Header Rewrite",
    ] {
        ini.add_direct_save_section(section);
    }
    // An intentionally omitted base is valid for rules/groups and node lists.
    if !content.is_empty() && ini.parse(content).is_err() && !nodelist {
        return Err(format!(
            "Cannot parse {client} base: {}",
            ini.get_last_error()
        ));
    }
    ini.set_current_section("Proxy");
    ini.erase_section();
    ini.set("{NONAME}", "DIRECT", "direct").unwrap_or(());
    Ok(ini)
}

pub fn write_proxy_groups(
    ini: &mut IniReader,
    nodelist: &[Proxy],
    extra_proxy_group: &ProxyGroupConfigs,
    ext: &ExtraSettings,
    dialect: IniDialect,
) {
    ini.set_current_section("Proxy Group");
    ini.erase_section();

    for group in extra_proxy_group {
        let mut filtered_nodelist = Vec::new();
        let mut _group_str = String::new();

        match group.group_type {
            ProxyGroupType::Select
            | ProxyGroupType::Smart
            | ProxyGroupType::URLTest
            | ProxyGroupType::Fallback => {
                // These types are supported
            }
            ProxyGroupType::LoadBalance => {
                if matches!(dialect, IniDialect::Surge(version) if version < 1) {
                    continue;
                }
            }
            ProxyGroupType::SSID => {
                _group_str = format!("{},default={},", group.type_str(), group.proxies[0]);
                _group_str.push_str(&join(&group.proxies[1..], ","));
                ini.set_current("{NONAME}", &format!("{} = {}", group.name, _group_str))
                    .unwrap_or(());
                continue;
            }
            _ => continue,
        }

        // Generate filtered proxy list
        for proxy_name in &group.proxies {
            group_generate(proxy_name, nodelist, &mut filtered_nodelist, true, ext);
        }

        if filtered_nodelist.is_empty() {
            filtered_nodelist.push("DIRECT".to_string());
        }

        if filtered_nodelist.len() == 1 {
            let proxy_name = to_lower(&filtered_nodelist[0]);
            match proxy_name.as_str() {
                "direct" | "reject" | "reject-tinygif" => {
                    ini.set(
                        "Proxy",
                        "{NONAME}",
                        &format!("{} = {}", group.name, proxy_name),
                    )
                    .unwrap_or(());
                    continue;
                }
                _ => {}
            }
        }

        // Build group string
        _group_str = format!("{},", group.type_str());
        _group_str.push_str(&join(&filtered_nodelist, ","));

        if group.group_type == ProxyGroupType::URLTest
            || group.group_type == ProxyGroupType::Fallback
            || group.group_type == ProxyGroupType::LoadBalance
        {
            _group_str.push_str(&format!(",url={},interval={}", group.url, group.interval));

            if group.tolerance > 0 {
                _group_str.push_str(&format!(",tolerance={}", group.tolerance));
            }

            if group.timeout > 0 {
                _group_str.push_str(&format!(",timeout={}", group.timeout));
            }

            // Handle persistent field directly
            if group.persistent {
                _group_str.push_str(",persistent=true");
            }

            // Handle evaluate_before_use field directly
            if group.evaluate_before_use {
                _group_str.push_str(",evaluate-before-use=true");
            }
        }

        ini.set_current("{NONAME}", &format!("{} = {}", group.name, _group_str))
            .unwrap_or(());
    }
}
