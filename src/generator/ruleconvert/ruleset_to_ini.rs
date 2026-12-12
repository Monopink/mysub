//! Rule generation for INI clients, with explicit client dialects.

use crate::models::RulesetContent;
use crate::resources::{is_url_reference, resource_exists};
use crate::utils::base64::url_safe_base64_encode;
use crate::utils::ini_reader::IniReader;
use crate::utils::string::{find_str, starts_with};
use crate::utils::trim;
use crate::Settings;
use lazy_static::lazy_static;
use log::warn;
use std::collections::HashSet;

use super::common::transform_rule_to_common;
use super::convert_ruleset::convert_ruleset;

lazy_static! {
    static ref QUANX_RULE_TYPES: HashSet<&'static str> = {
        let mut types = HashSet::new();
        // Basic types
        types.insert("DOMAIN");
        types.insert("DOMAIN-SUFFIX");
        types.insert("DOMAIN-KEYWORD");
        types.insert("IP-CIDR");
        types.insert("SRC-IP-CIDR");
        types.insert("GEOIP");
        types.insert("MATCH");
        types.insert("FINAL");
        // QuanX specific types
        types.insert("USER-AGENT");
        types.insert("HOST");
        types.insert("HOST-SUFFIX");
        types.insert("HOST-KEYWORD");
        types
    };

    static ref SURF_RULE_TYPES: HashSet<&'static str> = {
        let mut types = HashSet::new();
        // Basic types
        types.insert("DOMAIN");
        types.insert("DOMAIN-SUFFIX");
        types.insert("DOMAIN-KEYWORD");
        types.insert("IP-CIDR");
        types.insert("SRC-IP-CIDR");
        types.insert("GEOIP");
        types.insert("MATCH");
        types.insert("FINAL");
        // Surfboard specific types
        types.insert("IP-CIDR6");
        types.insert("PROCESS-NAME");
        types.insert("IN-PORT");
        types.insert("DEST-PORT");
        types.insert("SRC-IP");
        types
    };

    static ref SURGE2_RULE_TYPES: HashSet<&'static str> = {
        let mut types = HashSet::new();
        // Basic types
        types.insert("DOMAIN");
        types.insert("DOMAIN-SUFFIX");
        types.insert("DOMAIN-KEYWORD");
        types.insert("IP-CIDR");
        types.insert("SRC-IP-CIDR");
        types.insert("GEOIP");
        types.insert("MATCH");
        types.insert("FINAL");
        // Surge2 specific types
        types.insert("IP-CIDR6");
        types.insert("USER-AGENT");
        types.insert("URL-REGEX");
        types.insert("PROCESS-NAME");
        types.insert("IN-PORT");
        types.insert("DEST-PORT");
        types.insert("SRC-IP");
        types
    };

    static ref SURGE_RULE_TYPES: HashSet<&'static str> = {
        let mut types = HashSet::new();
        // Basic types
        types.insert("DOMAIN");
        types.insert("DOMAIN-SUFFIX");
        types.insert("DOMAIN-KEYWORD");
        types.insert("IP-CIDR");
        types.insert("SRC-IP-CIDR");
        types.insert("GEOIP");
        types.insert("MATCH");
        types.insert("FINAL");
        // Surge specific types
        types.insert("IP-CIDR6");
        types.insert("USER-AGENT");
        types.insert("URL-REGEX");
        types.insert("AND");
        types.insert("OR");
        types.insert("NOT");
        types.insert("PROCESS-NAME");
        types.insert("IN-PORT");
        types.insert("DEST-PORT");
        types.insert("SRC-IP");
        types
    };
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IniDialect {
    Surge(i32),
    Shadowrocket,
    Surfboard,
    Quantumult,
    QuantumultX,
    Loon,
    Mellow,
}

impl IniDialect {
    fn surge_remote_rules(self) -> bool {
        matches!(self, Self::Surge(version) if version > 2)
    }
}

fn format_rule(input: &str, group: &str, dialect: IniDialect) -> String {
    if dialect == IniDialect::QuantumultX {
        let mut parts = input.split(',');
        let kind = parts.next().unwrap_or_default();
        let kind = match kind {
            "DOMAIN" => "host",
            "DOMAIN-SUFFIX" => "host-suffix",
            "DOMAIN-KEYWORD" => "host-keyword",
            "IP-CIDR6" => "ip6-cidr",
            "MATCH" | "FINAL" => "final",
            other => other,
        }
        .to_ascii_lowercase();
        let policy = match group {
            "DIRECT" => "direct",
            "REJECT" => "reject",
            "REJECT-TINYGIF" => "reject-tinygif",
            other => other,
        };
        return if kind == "final" {
            format!("final,{policy}")
        } else {
            // Quantumult X uses native filter names and three-field IP rules.
            format!("{kind},{},{policy}", parts.next().unwrap_or_default())
        };
    }
    if dialect == IniDialect::Quantumult {
        return transform_rule_to_common(&input.replacen("IP-CIDR6", "IP6-CIDR", 1), group, true);
    }
    if input.starts_with("AND") || input.starts_with("OR") || input.starts_with("NOT") {
        input.to_string()
    } else {
        transform_rule_to_common(input, group, false)
    }
}

pub async fn ruleset_to_ini(
    base_rule: &mut IniReader,
    ruleset_content_array: &[RulesetContent],
    dialect: IniDialect,
    overwrite_original_rules: bool,
    remote_path_prefix: &str,
) {
    // Get global settings
    let settings = Settings::current();

    // Select the section for this client dialect.
    match dialect {
        IniDialect::Mellow => base_rule.set_current_section("RoutingRule"), // Mellow
        IniDialect::QuantumultX => base_rule.set_current_section("filter_local"), // Quantumult X
        IniDialect::Quantumult => base_rule.set_current_section("TCP"),     // Quantumult
        _ => base_rule.set_current_section("Rule"),
    }

    // Handle overwriting original rules
    if overwrite_original_rules {
        base_rule.erase_section();
        match dialect {
            IniDialect::QuantumultX => base_rule.erase_section_by_name("filter_remote"),
            IniDialect::Loon => base_rule.erase_section_by_name("Remote Rule"),
            _ => {}
        }
    }

    // Keep track of all rules to add
    let mut all_rules = Vec::new();
    let mut total_rules = 0;

    // Process each ruleset
    for ruleset in ruleset_content_array {
        // Check if we've reached the maximum number of rules
        if settings.max_allowed_rules > 0 && total_rules >= settings.max_allowed_rules {
            break;
        }

        let rule_group = &ruleset.group;
        let rule_path = &ruleset.rule_path;
        let rule_path_typed = &ruleset.rule_path_typed;

        if rule_path.is_empty() {
            // Special case for rules that start with "[]"
            let mut str_line = ruleset.get_rule_content()[2..].to_string();
            if str_line == "MATCH" {
                str_line = "FINAL".to_string();
            }

            str_line = format_rule(&str_line, rule_group, dialect);

            // Replace double commas with single comma
            str_line = str_line.replace(",,", ",");
            all_rules.push(str_line);
            total_rules += 1;
            continue;
        } else {
            // Handle file or URL paths
            if dialect == IniDialect::QuantumultX
                && !ruleset.has_exclusions
                && ruleset.rule_type == crate::models::RulesetType::Quanx
                && is_url_reference(rule_path)
            {
                let str_line = format!(
                    "{}, tag={}, force-policy={}, enabled=true",
                    rule_path, rule_group, rule_group
                );
                let _ = base_rule.set("filter_remote", "{NONAME}", &str_line);
                continue;
            }

            if !is_url_reference(rule_path) && resource_exists(rule_path, None).await {
                if !ruleset.has_exclusions
                    && dialect.surge_remote_rules()
                    && !remote_path_prefix.is_empty()
                {
                    let mut str_line = format!(
                        "RULE-SET,{}/getruleset?type=1&url={},{}",
                        remote_path_prefix,
                        url_safe_base64_encode(rule_path_typed),
                        rule_group
                    );

                    if ruleset.update_interval > 0 {
                        str_line.push_str(&format!(",update-interval={}", ruleset.update_interval));
                    }

                    all_rules.push(str_line);
                    continue;
                } else if !ruleset.has_exclusions
                    && dialect == IniDialect::QuantumultX
                    && !remote_path_prefix.is_empty()
                {
                    let str_line = format!(
                        "{}/getruleset?type=2&url={}&group={}, tag={}, enabled=true",
                        remote_path_prefix,
                        url_safe_base64_encode(rule_path_typed),
                        url_safe_base64_encode(rule_group),
                        rule_group
                    );

                    let _ = base_rule.set("filter_remote", "{NONAME}", &str_line);
                    continue;
                }
            } else if is_url_reference(rule_path) {
                if !ruleset.has_exclusions && dialect.surge_remote_rules() {
                    if ruleset.rule_type != crate::models::RulesetType::Surge {
                        if !remote_path_prefix.is_empty() {
                            let mut str_line = format!(
                                "RULE-SET,{}/getruleset?type=1&url={},{}",
                                remote_path_prefix,
                                url_safe_base64_encode(rule_path_typed),
                                rule_group
                            );

                            if ruleset.update_interval > 0 {
                                str_line.push_str(&format!(
                                    ",update-interval={}",
                                    ruleset.update_interval
                                ));
                            }

                            all_rules.push(str_line);
                            continue;
                        }
                    } else {
                        let mut str_line = format!("RULE-SET,{},{}", rule_path, rule_group);

                        if ruleset.update_interval > 0 {
                            str_line
                                .push_str(&format!(",update-interval={}", ruleset.update_interval));
                        }

                        all_rules.push(str_line);
                        continue;
                    }
                } else if !ruleset.has_exclusions
                    && dialect == IniDialect::QuantumultX
                    && !remote_path_prefix.is_empty()
                {
                    let str_line = format!(
                        "{}/getruleset?type=2&url={}&group={}, tag={}, enabled=true",
                        remote_path_prefix,
                        url_safe_base64_encode(rule_path_typed),
                        url_safe_base64_encode(rule_group),
                        rule_group
                    );

                    let _ = base_rule.set("filter_remote", "{NONAME}", &str_line);
                    continue;
                }
            } else {
                continue;
            }

            // Loon keeps remote and embedded sources together in [Rule], so
            // its local-before-remote evaluation cannot reorder the policies.
            // Filtered and non-native sources also require the fetched content.
            let retrieved_rules = ruleset.get_rule_content();
            if retrieved_rules.is_empty() {
                warn!(
                    "Failed to fetch ruleset or ruleset is empty: '{}'!",
                    rule_path
                );
                continue;
            }

            // Convert the ruleset based on its type
            let converted_rules = convert_ruleset(&retrieved_rules, ruleset.rule_type);
            // let line_break = if converted_rules.contains("\r\n") {
            //     '\r'
            // } else {
            //     '\n'
            // };

            // Process each rule line
            for line in converted_rules.lines() {
                // Check if we've reached the maximum number of rules
                if settings.max_allowed_rules > 0 && total_rules >= settings.max_allowed_rules {
                    break;
                }

                let mut str_line = trim(line).to_string();
                let line_size = str_line.len();

                // Skip empty lines and comments
                if line_size == 0
                    || (line_size >= 1 && (str_line.starts_with(';') || str_line.starts_with('#')))
                    || (line_size >= 2 && str_line.starts_with("//"))
                {
                    continue;
                }

                // Check if rule type is supported by the target
                let rule_supported = match dialect {
                    IniDialect::Quantumult => {
                        if starts_with(&str_line, "IP-CIDR6") {
                            false
                        } else {
                            QUANX_RULE_TYPES
                                .iter()
                                .any(|&rule_type| starts_with(&str_line, rule_type))
                        }
                    }
                    IniDialect::QuantumultX => QUANX_RULE_TYPES
                        .iter()
                        .any(|&rule_type| starts_with(&str_line, rule_type)),
                    IniDialect::Surfboard => SURF_RULE_TYPES
                        .iter()
                        .any(|&rule_type| starts_with(&str_line, rule_type)),
                    _ => {
                        if dialect.surge_remote_rules() || dialect == IniDialect::Shadowrocket {
                            SURGE_RULE_TYPES
                                .iter()
                                .any(|&rule_type| starts_with(&str_line, rule_type))
                        } else {
                            SURGE2_RULE_TYPES
                                .iter()
                                .any(|&rule_type| starts_with(&str_line, rule_type))
                        }
                    }
                };

                if !rule_supported {
                    continue;
                }

                // Remove inline comments
                if let Some(comment_pos) = find_str(&str_line, "//") {
                    str_line = str_line[..comment_pos].to_string();
                    str_line = trim(&str_line).to_string();
                }

                // Transform the rule based on target type
                str_line = format_rule(&str_line, rule_group, dialect);

                all_rules.push(str_line);
                total_rules += 1;
            }
        }
    }

    // Add all collected rules to the INI
    for rule in all_rules {
        let _ = base_rule.set_current("{NONAME}", &rule);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::RulesetType;

    #[tokio::test]
    async fn filtered_remote_rules_and_foreign_payloads_are_not_replaced_or_omitted() {
        let mut filtered = RulesetContent::new("https://example.com/shared.list", "Filtered");
        filtered.has_exclusions = true;
        filtered.set_rule_content("DOMAIN,kept.example\n");
        let mut foreign = RulesetContent::new("https://example.com/payload.yaml", "Foreign");
        foreign.rule_type = RulesetType::ClashClassical;
        foreign.set_rule_content("payload:\n  - DOMAIN-SUFFIX,t.me\n");
        let mut native = RulesetContent::new("https://example.com/native.list", "Native");
        native.set_rule_content("DOMAIN,native.example\n");
        let mut ini = IniReader::new();
        ruleset_to_ini(
            &mut ini,
            &[filtered, foreign, native],
            IniDialect::Surge(3),
            true,
            "",
        )
        .await;
        let output = ini.to_string();
        assert!(output.contains("DOMAIN,kept.example,Filtered"), "{output}");
        assert!(!output.contains("RULE-SET,https://example.com/shared.list"));
        assert!(output.contains("DOMAIN-SUFFIX,t.me,Foreign"), "{output}");
        assert!(output.contains("RULE-SET,https://example.com/native.list,Native"));
    }

    #[tokio::test]
    async fn loon_preserves_priority_across_remote_and_embedded_sources() {
        let mut earlier = RulesetContent::new("https://example.com/earlier.list", "Earlier");
        earlier.set_rule_content("DOMAIN,shared.example\n");
        let mut later = RulesetContent::new("embedded://base/rules/common/ip_check.list", "Later");
        later.set_rule_content("DOMAIN,shared.example\n");
        let mut ini = IniReader::new();
        ruleset_to_ini(&mut ini, &[earlier, later], IniDialect::Loon, true, "").await;
        let output = ini.to_string();
        assert!(output.contains("DOMAIN,shared.example,Earlier\nDOMAIN,shared.example,Later"));
        assert!(!output.contains("[Remote Rule]"));
    }
}
