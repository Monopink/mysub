//! Ordered rules for YAML clients; serialize the complete document only once.
use super::{common::transform_rule_to_common, convert_ruleset::convert_ruleset};
use crate::{models::RulesetContent, Settings};
use log::warn;
use serde_yaml::Value;

#[derive(Clone, Copy)]
pub enum YamlRuleDialect {
    Clash,
    Shadowrocket,
}

impl YamlRuleDialect {
    fn supports(self, kind: &str) -> bool {
        matches!(
            kind,
            "DOMAIN"
                | "DOMAIN-SUFFIX"
                | "DOMAIN-KEYWORD"
                | "IP-CIDR"
                | "IP-CIDR6"
                | "SRC-IP-CIDR"
                | "GEOIP"
                | "MATCH"
                | "FINAL"
                | "SRC-PORT"
                | "DST-PORT"
                | "PROCESS-NAME"
        ) || matches!(self, Self::Shadowrocket)
            && matches!(
                kind,
                "USER-AGENT"
                    | "URL-REGEX"
                    | "AND"
                    | "OR"
                    | "NOT"
                    | "IN-PORT"
                    | "DEST-PORT"
                    | "SRC-IP"
            )
    }
}

pub fn ruleset_to_yaml(
    base: &Value,
    rulesets: &[RulesetContent],
    overwrite: bool,
    field: &str,
    dialect: YamlRuleDialect,
) -> Vec<String> {
    let mut rules: Vec<String> = if overwrite {
        Vec::new()
    } else {
        base.get(field)
            .and_then(Value::as_sequence)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    };
    let limit = Settings::current().max_allowed_rules;
    let mut total = 0;
    for ruleset in rulesets {
        let content = ruleset.get_rule_content();
        if content.is_empty() {
            warn!(
                "Failed to fetch ruleset or ruleset is empty: '{}'!",
                ruleset.rule_path
            );
            continue;
        }
        let inline = content
            .strip_prefix("[]")
            .filter(|_| ruleset.rule_path.is_empty());
        let converted = match inline {
            Some(rule) => rule.to_owned(),
            None => convert_ruleset(&content, ruleset.rule_type),
        };
        for line in converted.lines() {
            if limit > 0 && total >= limit {
                return rules;
            }
            let line = line.split_once(" //").map_or(line, |(rule, _)| rule).trim();
            let kind = line.split(',').next().unwrap_or("");
            if line.is_empty() || (inline.is_none() && !dialect.supports(kind)) {
                continue;
            }
            let line = if kind == "FINAL" {
                line.replacen("FINAL", "MATCH", 1)
            } else {
                line.to_owned()
            };
            let rule = if matches!(dialect, YamlRuleDialect::Shadowrocket)
                && matches!(kind, "AND" | "OR" | "NOT")
            {
                line
            } else {
                transform_rule_to_common(&line, &ruleset.group, false)
            };
            rules.push(rule);
            total += 1;
        }
    }
    rules
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaml_rules_preserve_order_comments_options_and_client_dialects() {
        let mut source = RulesetContent::new("test.list", "Office");
        source.set_rule_content(
            "# comment\nDOMAIN,example.com\nIP-CIDR,10.0.0.0/8,no-resolve // comment\n\
             URL-REGEX,^https://example.com/path\nAND,((DOMAIN,a),(DOMAIN,b)),Office\nFINAL\n",
        );
        let rules = ruleset_to_yaml(
            &Value::Null,
            &[source.clone()],
            true,
            "rules",
            YamlRuleDialect::Shadowrocket,
        );
        assert_eq!(
            rules,
            [
                "DOMAIN,example.com,Office",
                "IP-CIDR,10.0.0.0/8,Office,no-resolve",
                "URL-REGEX,^https://example.com/path,Office",
                "AND,((DOMAIN,a),(DOMAIN,b)),Office",
                "MATCH,Office",
            ]
        );
        let clash = ruleset_to_yaml(
            &Value::Null,
            &[source],
            true,
            "rules",
            YamlRuleDialect::Clash,
        );
        assert_eq!(clash.len(), 3);
        assert_eq!(clash[2], "MATCH,Office");
    }

    #[test]
    fn yaml_passes_through_inline_rules_and_filters_external_rulesets() {
        let mut inline = RulesetContent::new("", "Domestic");
        inline.set_rule_content("[]GEOSITE,geolocation-cn");
        let mut external = RulesetContent::new("external.list", "Default");
        external.set_rule_content("DOMAIN,example.com\nGEOSITE,geolocation-cn");
        let sources = [inline, external];

        for (dialect, field) in [
            (YamlRuleDialect::Clash, "rules"),
            (YamlRuleDialect::Clash, "Rule"),
            (YamlRuleDialect::Shadowrocket, "rules"),
        ] {
            assert_eq!(
                ruleset_to_yaml(&Value::Null, &sources, true, field, dialect),
                [
                    "GEOSITE,geolocation-cn,Domestic",
                    "DOMAIN,example.com,Default",
                ]
            );
        }
    }
}
