//! Ordered rules for YAML clients; serialize the complete document only once.
use super::{common::transform_rule_to_common, convert_ruleset::convert_ruleset};
use crate::{models::RulesetContent, Settings};
use log::warn;
use serde_yaml::{Mapping, Value};

fn clash_provider_name(url: &str, providers: &Mapping) -> String {
    let parsed_url = url::Url::parse(url).ok();
    let filename = parsed_url
        .as_ref()
        .and_then(|url| {
            url.path_segments()
                .and_then(|mut segments| segments.rfind(|segment| !segment.is_empty()))
                .filter(|segment| !segment.is_empty())
                .map(str::to_owned)
        })
        .or_else(|| {
            parsed_url
                .as_ref()
                .and_then(url::Url::host_str)
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "ruleset".to_owned());

    if !providers.contains_key(Value::String(filename.clone())) {
        return filename;
    }

    let mut suffix = 2;
    loop {
        let candidate = format!("{filename}-{suffix}");
        if !providers.contains_key(Value::String(candidate.clone())) {
            return candidate;
        }
        suffix += 1;
    }
}

fn supports_clash_rule(kind: &str) -> bool {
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
    )
}

pub fn ruleset_to_yaml(
    base: &mut Value,
    rulesets: &[RulesetContent],
    overwrite: bool,
    field: &str,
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
    let provider_field = if field == "Rule" {
        "Rule Provider"
    } else {
        "rule-providers"
    };
    let mut providers = base
        .get(provider_field)
        .and_then(Value::as_mapping)
        .cloned()
        .unwrap_or_default();
    let limit = Settings::current().max_allowed_rules;
    let mut total = 0;
    for ruleset in rulesets {
        if limit > 0 && total >= limit {
            break;
        }
        if ruleset.forward_to_client {
            let name = clash_provider_name(&ruleset.rule_path, &providers);
            let mut provider = Mapping::new();
            provider.insert(Value::String("type".into()), Value::String("http".into()));
            provider.insert(
                Value::String("behavior".into()),
                Value::String("classical".into()),
            );
            provider.insert(
                Value::String("format".into()),
                Value::String(
                    if ruleset.rule_type == crate::models::RulesetType::ClashClassical {
                        "yaml"
                    } else {
                        "text"
                    }
                    .into(),
                ),
            );
            provider.insert(
                Value::String("url".into()),
                Value::String(ruleset.rule_path.clone()),
            );
            provider.insert(
                Value::String("interval".into()),
                Value::Number(ruleset.effective_update_interval().into()),
            );
            providers.insert(Value::String(name.clone()), Value::Mapping(provider));
            rules.push(format!("RULE-SET,{name},{}", ruleset.group));
            total += 1;
            continue;
        }
        let content = ruleset.get_rule_content();
        if content.is_empty() {
            warn!("Ruleset could not be fetched or is empty");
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
            if line.is_empty() || (inline.is_none() && !supports_clash_rule(kind)) {
                continue;
            }
            let line = if kind == "FINAL" {
                line.replacen("FINAL", "MATCH", 1)
            } else {
                line.to_owned()
            };
            let rule = transform_rule_to_common(&line, &ruleset.group, false);
            rules.push(rule);
            total += 1;
        }
    }
    if !providers.is_empty() {
        if !base.is_mapping() {
            *base = Value::Mapping(Mapping::new());
        }
        base.as_mapping_mut()
            .expect("YAML mapping was initialized")
            .insert(
                Value::String(provider_field.into()),
                Value::Mapping(providers),
            );
    }
    rules
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaml_rules_preserve_order_comments_and_options() {
        let mut source = RulesetContent::new("test.list", "Office");
        source.set_rule_content(
            "# comment\nDOMAIN,example.com\nIP-CIDR,10.0.0.0/8,no-resolve // comment\n\
             URL-REGEX,^https://example.com/path\nAND,((DOMAIN,a),(DOMAIN,b)),Office\nFINAL\n",
        );
        let mut base = Value::Null;
        let rules = ruleset_to_yaml(&mut base, &[source.clone()], true, "rules");
        assert_eq!(
            rules,
            [
                "DOMAIN,example.com,Office",
                "IP-CIDR,10.0.0.0/8,Office,no-resolve",
                "MATCH,Office",
            ]
        );
    }

    #[test]
    fn yaml_passes_through_inline_rules_and_filters_external_rulesets() {
        let mut inline = RulesetContent::new("", "Domestic");
        inline.set_rule_content("[]GEOSITE,geolocation-cn");
        let mut external = RulesetContent::new("external.list", "Default");
        external.set_rule_content("DOMAIN,example.com\nGEOSITE,geolocation-cn");
        let sources = [inline, external];

        for field in ["rules", "Rule"] {
            let mut base = Value::Null;
            assert_eq!(
                ruleset_to_yaml(&mut base, &sources, true, field),
                [
                    "GEOSITE,geolocation-cn,Domestic",
                    "DOMAIN,example.com,Default",
                ]
            );
        }
    }

    #[test]
    fn remote_rulesets_use_native_provider_formats() {
        let mut remote = RulesetContent::new("https://example.com/rules.list", "Global");
        remote.rule_type = crate::models::RulesetType::Surge;
        remote.update_interval = 600;
        remote.forward_to_client = true;
        let mut clash_base = Value::Null;
        let clash_rules = ruleset_to_yaml(&mut clash_base, &[remote.clone()], true, "rules");
        assert_eq!(clash_rules, ["RULE-SET,rules.list,Global"]);
        assert_eq!(clash_base["rule-providers"]["rules.list"]["type"], "http");
        assert_eq!(
            clash_base["rule-providers"]["rules.list"]["behavior"],
            "classical"
        );
        assert_eq!(clash_base["rule-providers"]["rules.list"]["format"], "text");
        assert_eq!(
            clash_base["rule-providers"]["rules.list"]["url"],
            "https://example.com/rules.list"
        );
        assert_eq!(clash_base["rule-providers"]["rules.list"]["interval"], 600);
    }

    #[test]
    fn clash_remote_provider_names_use_filenames_and_resolve_collisions() {
        let mut first = RulesetContent::new("https://first.example/shared.list?raw=1", "Global");
        first.rule_type = crate::models::RulesetType::Surge;
        first.forward_to_client = true;
        let mut second = RulesetContent::new("https://second.example/shared.list", "Domestic");
        second.rule_type = crate::models::RulesetType::Surge;
        second.forward_to_client = true;

        let mut base = Value::Null;
        let rules = ruleset_to_yaml(&mut base, &[first, second], true, "rules");

        assert_eq!(
            rules,
            [
                "RULE-SET,shared.list,Global",
                "RULE-SET,shared.list-2,Domestic"
            ]
        );
        assert_eq!(
            base["rule-providers"]["shared.list"]["url"],
            "https://first.example/shared.list?raw=1"
        );
        assert_eq!(
            base["rule-providers"]["shared.list-2"]["url"],
            "https://second.example/shared.list"
        );
        assert_eq!(base["rule-providers"]["shared.list"]["interval"], 86400);
        assert_eq!(base["rule-providers"]["shared.list-2"]["interval"], 86400);
    }

    #[test]
    fn remote_provider_preserves_explicit_update_interval() {
        let mut remote = RulesetContent::new("https://example.com/rules.list", "Global");
        remote.update_interval = 900;
        remote.forward_to_client = true;

        let mut base = Value::Null;
        ruleset_to_yaml(&mut base, &[remote], true, "rules");

        assert_eq!(base["rule-providers"]["rules.list"]["interval"], 900);
    }
}
