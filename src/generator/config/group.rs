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
    ext: &ExtraSettings,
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
    Ok(resolved)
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
mod tests {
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
