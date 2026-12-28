//! Group generation utilities
//!
//! This module provides functionality for generating proxy groups.

use crate::{
    models::{ExtraSettings, ProxyGroupConfig, ProxyGroupType, RulesetContent},
    utils::{matcher::NodeSelector, starts_with},
    Proxy,
};
use std::collections::{HashMap, HashSet};

pub fn resolve_proxy_groups<'a>(
    groups: &'a [ProxyGroupConfig],
    nodes: &[Proxy],
    rulesets: &[RulesetContent],
    allow_literals: bool,
    ext: &mut ExtraSettings,
) -> Result<Vec<(&'a ProxyGroupConfig, Vec<String>)>, String> {
    let mut matches = HashMap::<&str, Vec<String>>::new();
    let mut resolved: Vec<_> = groups
        .iter()
        .map(|group| {
            if group.group_type == ProxyGroupType::SSID {
                return (group, group.proxies.clone());
            }
            let mut members = Vec::new();
            for selector in &group.proxies {
                let matched = matches.entry(selector).or_insert_with(|| {
                    let mut matched = Vec::new();
                    group_generate(selector, nodes, &mut matched, allow_literals, ext);
                    matched
                });
                members.extend(matched.iter().cloned());
            }
            (group, members)
        })
        .collect();

    let mut omitted = HashSet::new();
    loop {
        let previous = omitted.len();
        for (group, members) in &resolved {
            if group.omit_if_empty
                && group.group_type != ProxyGroupType::SSID
                && group.using_provider.is_empty()
                && members.iter().all(|member| omitted.contains(member.as_str()))
            {
                omitted.insert(group.name.as_str());
            }
        }
        if omitted.len() == previous {
            break;
        }
    }

    if !omitted.is_empty() {
        if let Some(rule) = rulesets
            .iter()
            .find(|rule| omitted.contains(rule.group.as_str()))
        {
            return Err(format!("Ruleset targets empty optional group '{}'", rule.group));
        }
        resolved.retain(|(group, _)| !omitted.contains(group.name.as_str()));
        for (group, members) in &mut resolved {
            if group.group_type != ProxyGroupType::SSID {
                members.retain(|member| !omitted.contains(member.as_str()));
            }
        }
    }
    for (_, members) in &mut resolved {
        let mut seen = HashSet::new();
        members.retain(|member| seen.insert(member.clone()));
    }
    if !ext.required_proxy_groups.is_empty() {
        validate_groups(&resolved, nodes, &ext.required_proxy_groups, ext.native_proxy)?;
        for rule in rulesets {
            let is_builtin = matches!(rule.group.as_str(), "DIRECT" | "REJECT" | "REJECT-DROP" | "PASS" | "COMPATIBLE");
            if !is_builtin && ext.native_proxy != Some(rule.group.as_str())
                && !resolved.iter().any(|(group, _)| group.name == rule.group)
            {
                return Err("Ruleset refers to an unknown policy".into());
            }
        }
    }
    for (group, members) in &resolved {
        ext.report.groups.insert(group.name.clone(), members.clone());
    }
    Ok(resolved)
}

pub(crate) fn validate_groups(
    groups: &[(&ProxyGroupConfig, Vec<String>)],
    nodes: &[Proxy],
    required: &[String],
    native_proxy: Option<&str>,
) -> Result<(), String> {
    let mut node_names: HashSet<_> = nodes.iter().map(|node| node.remark.as_str()).collect();
    if !nodes.is_empty() {
        node_names.extend(native_proxy);
    }
    let groups: HashMap<_, _> = groups.iter().map(|(group, members)| {
        (group.name.as_str(), (group, members))
    }).collect();
    let mut visited = HashMap::new();
    fn visit<'a>(
        name: &'a str,
        groups: &HashMap<&'a str, (&&ProxyGroupConfig, &'a Vec<String>)>,
        nodes: &HashSet<&str>,
        visited: &mut HashMap<&'a str, Option<bool>>,
    ) -> Result<bool, String> {
        if nodes.contains(name) {
            return Ok(true);
        }
        if matches!(name, "DIRECT" | "REJECT" | "REJECT-DROP" | "PASS" | "COMPATIBLE" | "direct" | "reject" | "proxy") {
            return Ok(false);
        }
        if let Some(result) = visited.get(name) {
            return result.ok_or_else(|| format!("Policy cycle at '{name}'"));
        }
        let (group, members) = groups.get(name).ok_or_else(|| format!("Unknown policy member '{name}'"))?;
        visited.insert(name, None);
        let mut has_proxy = !group.using_provider.is_empty();
        if group.group_type != ProxyGroupType::SSID {
            for member in members.iter() {
                has_proxy |= visit(member, groups, nodes, visited)?;
            }
        }
        visited.insert(name, Some(has_proxy));
        Ok(has_proxy)
    }
    for name in groups.keys() {
        visit(name, &groups, &node_names, &mut visited)?;
    }
    for name in required {
        if !groups.contains_key(name.as_str()) || !visit(name, &groups, &node_names, &mut visited)? {
            return Err(format!("Required proxy group '{name}' has no eligible nodes"));
        }
    }
    Ok(())
}

pub fn deduplicate_node_names(
    nodes: &mut [Proxy], groups: &[ProxyGroupConfig], reserved: &[String],
) {
    let mut used: HashSet<String> = [
        "DIRECT", "REJECT", "REJECT-DROP", "PASS", "COMPATIBLE", "GLOBAL",
        "direct", "reject",
    ].into_iter().map(str::to_owned)
        .chain(groups.iter().map(|group| group.name.clone()))
        .chain(reserved.iter().cloned())
        .collect();
    for node in nodes.iter_mut() {
        node.remark = node.remark.replace('=', "-");
    }
    let original: HashSet<_> = nodes.iter().map(|node| node.remark.clone()).collect();
    for node in nodes {
        if used.insert(node.remark.clone()) {
            continue;
        }
        let mut suffix = 2;
        loop {
            let candidate = format!("{} ({suffix})", node.remark);
            if !original.contains(&candidate) && used.insert(candidate.clone()) {
                node.remark = candidate;
                break;
            }
            suffix += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinct_names_reserve_policy_and_original_suffixes() {
        let mut nodes = ["DIRECT", "edge=a", "edge-a", "edge-a (2)", "Select"]
            .map(|name| Proxy {
                remark: name.to_owned(),
                ..Default::default()
            });
        let groups = [ProxyGroupConfig {
            name: "Select".into(),
            ..Default::default()
        }];
        deduplicate_node_names(&mut nodes, &groups, &[]);
        assert_eq!(
            nodes.map(|node| node.remark),
            ["DIRECT (2)", "edge-a", "edge-a (3)", "edge-a (2)", "Select (2)"]
        );
    }

    #[test]
    fn required_policy_rejects_cycles_missing_members_and_direct_only() {
        let required = |name: &str| ProxyGroupConfig {
            name: name.into(),
            ..Default::default()
        };
        let first = required("First");
        let second = required("Second");
        let validate = |member: &str| {
            validate_groups(
                &[(&first, vec![member.into()]), (&second, vec!["First".into()])],
                &[],
                &["First".into()],
                None,
            )
        };
        assert!(validate("Second").unwrap_err().contains("cycle"));
        assert!(validate("Absent").unwrap_err().contains("Unknown"));
        assert!(validate("DIRECT").unwrap_err().contains("no eligible"));
    }
}

/// Generates a filtered list of nodes based on a rule and node list
///
/// # Arguments
///
/// * `rule` - The rule to apply to filter nodes
/// * `nodelist` - List of all available proxy nodes
/// * `filtered_nodelist` - Output parameter that will contain the filtered node list
/// * `add_direct` - Whether to add direct connection to the list
/// * `ext` - Extra settings
///
/// # Returns
///
/// Nothing, modifies filtered_nodelist in-place
pub fn group_generate(
    rule: &str,
    nodelist: &[Proxy],
    filtered_nodelist: &mut Vec<String>,
    add_direct: bool,
    ext: &ExtraSettings,
) {
    // Rule parsing
    if starts_with(rule, "[]") && add_direct {
        filtered_nodelist.push(rule[2..].to_string());
    } else if starts_with(rule, "script:") && ext.authorized {
        // TODO: javascript
    } else {
        let selector = NodeSelector::compile(rule);
        for node in nodelist {
            if selector.matches(node) {
                filtered_nodelist.push(node.remark.clone());
            }
        }
    }
}

#[cfg(test)]
mod group_generate_tests {
    use super::*;
    use crate::models::{Proxy, ProxyType};

    // 创建测试用的代理节点
    fn create_test_nodes() -> Vec<Proxy> {
        vec![
            Proxy {
                id: 1,
                group_id: 1,
                group: "HK".to_string(),
                remark: "HK Node 1".to_string(),
                hostname: "hk1.example.com".to_string(),
                port: 443,
                proxy_type: ProxyType::Shadowsocks,
                udp: Some(true),
                ..Default::default()
            },
            Proxy {
                id: 2,
                group_id: 1,
                group: "HK".to_string(),
                remark: "HK Node 2".to_string(),
                hostname: "hk2.example.com".to_string(),
                port: 8388,
                proxy_type: ProxyType::Shadowsocks,
                ..Default::default()
            },
            Proxy {
                id: 3,
                group_id: 2,
                group: "JP".to_string(),
                remark: "JP Node 1".to_string(),
                hostname: "jp1.example.com".to_string(),
                port: 443,
                proxy_type: ProxyType::VMess,
                ..Default::default()
            },
            Proxy {
                id: 4,
                group_id: 3,
                group: "US".to_string(),
                remark: "US Node 1".to_string(),
                hostname: "us1.example.com".to_string(),
                port: 8080,
                proxy_type: ProxyType::Trojan,
                ..Default::default()
            },
        ]
    }

    #[test]
    fn test_group_generate_direct_string() {
        let nodes = create_test_nodes();
        let mut filtered = Vec::new();
        let ext = ExtraSettings::default();

        // 测试直接字符串规则
        group_generate("[]DIRECT", &nodes, &mut filtered, true, &ext);

        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0], "DIRECT");
    }

    #[test]
    fn test_group_generate_with_group_match() {
        let nodes = create_test_nodes();
        let mut filtered = Vec::new();
        let ext = ExtraSettings::default();

        // 测试组匹配规则
        group_generate("!!GROUP=HK", &nodes, &mut filtered, true, &ext);

        assert_eq!(filtered.len(), 2);
        assert!(filtered.contains(&"HK Node 1".to_string()));
        assert!(filtered.contains(&"HK Node 2".to_string()));
    }

    #[test]
    fn test_group_generate_with_type_match() {
        let nodes = create_test_nodes();
        let mut filtered = Vec::new();
        let ext = ExtraSettings::default();

        // 测试类型匹配规则
        group_generate("!!TYPE=VMESS", &nodes, &mut filtered, true, &ext);

        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0], "JP Node 1");
    }

    #[test]
    fn test_group_generate_with_port_match() {
        let nodes = create_test_nodes();
        let mut filtered = Vec::new();
        let ext = ExtraSettings::default();

        // 测试端口匹配规则
        group_generate("!!PORT=443", &nodes, &mut filtered, true, &ext);

        assert_eq!(filtered.len(), 2);
        assert!(filtered.contains(&"HK Node 1".to_string()));
        assert!(filtered.contains(&"JP Node 1".to_string()));
    }

    #[test]
    fn unmatched_patterns_do_not_invent_group_members() {
        let nodes = create_test_nodes();
        let ext = ExtraSettings::default();
        // add_direct accepts explicit [] policies; the client exporter owns
        // empty-group behavior.
        for add_direct in [false, true] {
            let mut filtered = Vec::new();
            group_generate("!!GROUP=SG", &nodes, &mut filtered, add_direct, &ext);
            assert!(filtered.is_empty());
        }
    }

    #[test]
    fn empty_selector_does_not_select_every_node() {
        let nodes = create_test_nodes();
        let mut filtered = Vec::new();
        let ext = ExtraSettings::default();

        group_generate("", &nodes, &mut filtered, true, &ext);

        assert!(filtered.is_empty());
    }

    #[test]
    fn test_group_generate_with_regex_match() {
        let nodes = create_test_nodes();
        let mut filtered = Vec::new();
        let ext = ExtraSettings::default();

        // 测试正则表达式匹配
        group_generate("Node \\d", &nodes, &mut filtered, true, &ext);

        assert_eq!(filtered.len(), 4);
        assert!(filtered.contains(&"HK Node 1".to_string()));
        assert!(filtered.contains(&"HK Node 2".to_string()));
        assert!(filtered.contains(&"JP Node 1".to_string()));
        assert!(filtered.contains(&"US Node 1".to_string()));
    }
}
