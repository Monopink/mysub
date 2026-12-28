//! Shared client recognition and target selection.
//! Client recognition and target selection follow the pinned upstream mapping.
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use crate::models::SubconverterTarget as Target;

enum Matcher {
    Prefix {
        head: &'static str,
        version: Option<Regex>,
        minimum: Option<&'static str>,
    },
    Identity(Regex),
}

struct ClientRule {
    name: &'static str,
    matcher: Matcher,
    target: Option<Target>,
    new_name: Option<bool>,
}

fn rule(
    name: &'static str,
    head: &'static str,
    version: Option<&str>,
    minimum: Option<&'static str>,
    target: Target,
    new_name: Option<bool>,
) -> ClientRule {
    ClientRule {
        name,
        matcher: Matcher::Prefix {
            head,
            version: version.map(|pattern| Regex::new(pattern).expect("invalid version regex")),
            minimum,
        },
        target: Some(target),
        new_name,
    }
}

fn identity(name: &'static str, pattern: &str) -> ClientRule {
    ClientRule {
        name,
        matcher: Matcher::Identity(Regex::new(pattern).expect("invalid identity regex")),
        target: None,
        new_name: None,
    }
}

fn modern_clash(name: &'static str, pattern: &str) -> ClientRule {
    ClientRule {
        target: Some(Target::Clash),
        new_name: Some(true),
        ..identity(name, pattern)
    }
}

static CLIENTS: LazyLock<Vec<ClientRule>> = LazyLock::new(|| {
    vec![
        modern_clash("Clash Verge", r"(?i)^clash[ ._-]?verge(?:/v?([0-9.]+))?(?:\s|$)"),
        modern_clash("Clash Meta", r"(?i)^clash[ ._-]meta(?:/v?([0-9.]+))?(?:\s|$)"),
        modern_clash("Mihomo", r"(?i)^mihomo(?:/v?([0-9.]+))?(?:\s|$)"),
        modern_clash("FlClash", r"(?i)^flclash(?:/v?([0-9.]+))?(?:\s|$)"),
        identity("sing-box", r"(?i)^sing-box(?:/v?([0-9.]+))?"),
        rule("Stash", "Stash", None, None, Target::Clash, Some(true)),
        identity("Hiddify", r"(?i)^hiddify(?:/v?([0-9.]+))?"),
        rule(
            "Shadowrocket",
            "Shadowrocket",
            None,
            None,
            Target::Clash,
            None,
        ),
        // The remaining mappings preserve upstream's UAMatchList order,
        // capitalization and literal prefix matching.
        rule(
            "Clash for Android",
            "ClashForAndroid",
            Some(r"/([0-9.]+)"),
            Some("2.0"),
            Target::Clash,
            Some(true),
        ),
        rule(
            "Clash for Android",
            "ClashForAndroid",
            Some(r"/([0-9.]+)R"),
            None,
            Target::ClashR,
            Some(false),
        ),
        rule(
            "Clash for Android",
            "ClashForAndroid",
            None,
            None,
            Target::Clash,
            Some(false),
        ),
        rule(
            "Clash for Windows",
            "ClashforWindows",
            Some(r"/([0-9.]+)"),
            Some("0.11"),
            Target::Clash,
            Some(true),
        ),
        rule(
            "Clash for Windows",
            "ClashforWindows",
            None,
            None,
            Target::Clash,
            Some(false),
        ),
        rule(
            "Clash Verge",
            "clash-verge",
            None,
            None,
            Target::Clash,
            Some(true),
        ),
        rule(
            "ClashX Pro",
            "ClashX Pro",
            None,
            None,
            Target::Clash,
            Some(true),
        ),
        rule(
            "ClashX",
            "ClashX",
            Some(r"/([0-9.]+)"),
            Some("0.13"),
            Target::Clash,
            Some(true),
        ),
        rule("Clash", "Clash", None, None, Target::Clash, Some(true)),
        rule("Kitsunebi", "Kitsunebi", None, None, Target::V2Ray, None),
        rule("Loon", "Loon", None, None, Target::Loon, None),
        rule("Pharos", "Pharos", None, None, Target::Mixed, None),
        rule("Potatso", "Potatso", None, None, Target::Mixed, None),
        rule(
            "Quantumult X",
            "Quantumult X",
            None,
            None,
            Target::QuantumultX,
            None,
        ),
        rule(
            "Quantumult",
            "Quantumult",
            None,
            None,
            Target::Quantumult,
            None,
        ),
        rule("Qv2ray", "Qv2ray", None, None, Target::V2Ray, None),
        rule(
            "Surfboard",
            "Surfboard",
            None,
            None,
            Target::Surfboard,
            None,
        ),
        rule(
            "Surge",
            "Surge",
            Some(r"/([0-9.]+).*x86"),
            Some("906"),
            Target::Surge(4),
            Some(false),
        ),
        rule(
            "Surge",
            "Surge",
            Some(r"/([0-9.]+).*x86"),
            Some("368"),
            Target::Surge(3),
            Some(false),
        ),
        rule(
            "Surge",
            "Surge",
            Some(r"/([0-9.]+)"),
            Some("1419"),
            Target::Surge(4),
            Some(false),
        ),
        rule(
            "Surge",
            "Surge",
            Some(r"/([0-9.]+)"),
            Some("900"),
            Target::Surge(3),
            Some(false),
        ),
        rule("Surge", "Surge", None, None, Target::Surge(2), Some(false)),
        rule("Trojan-Qt5", "Trojan-Qt5", None, None, Target::Trojan, None),
        rule("V2rayU", "V2rayU", None, None, Target::V2Ray, None),
        rule("V2RayX", "V2RayX", None, None, Target::V2Ray, None),
        identity("Shadowrocket", r"(?i)^shadowrocket(?:/([0-9.]+))?"),
        identity("Edge", r"\bEdg(?:A|iOS)?/([0-9.]+)"),
        identity("Opera", r"\bOPR/([0-9.]+)"),
        identity("Firefox", r"\b(?:Firefox|FxiOS)/([0-9.]+)"),
        identity("Chrome", r"\b(?:Chrome|CriOS)/([0-9.]+)"),
        identity("Safari", r"\bVersion/([0-9.]+).*\bSafari/"),
        identity("curl", r"^curl/([0-9.]+)"),
    ]
});

static VERSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/([0-9.]+)").unwrap());

fn version_at_least(actual: &str, minimum: &str) -> bool {
    // Like upstream's component comparison, "2" is less than "2.0".
    actual
        .split('.')
        .map_while(|part| part.parse::<u32>().ok())
        .cmp(
            minimum
                .split('.')
                .map_while(|part| part.parse::<u32>().ok()),
        )
        != std::cmp::Ordering::Less
}

impl ClientRule {
    fn client_version(&self, ua: &str) -> Option<String> {
        let pattern = match &self.matcher {
            Matcher::Identity(pattern) => pattern,
            Matcher::Prefix { version, .. } => version.as_ref().unwrap_or(&VERSION),
        };
        pattern
            .captures(ua)?
            .get(1)
            .map(|value| value.as_str().to_owned())
    }

    fn matches(&self, ua: &str) -> bool {
        match &self.matcher {
            Matcher::Identity(pattern) => pattern.is_match(ua),
            Matcher::Prefix {
                head,
                version,
                minimum,
            } => {
                if !ua.starts_with(head) {
                    return false;
                }
                let Some(pattern) = version else { return true };
                let Some(captures) = pattern.captures(ua) else {
                    return false;
                };
                minimum.is_none_or(|minimum| version_at_least(&captures[1], minimum))
            }
        }
    }
}

#[derive(Debug)]
pub struct Client {
    pub name: &'static str,
    pub version: Option<String>,
    pub target: Option<Target>,
    pub new_name: Option<bool>,
}

pub fn identify_client(ua: &str) -> Option<Client> {
    let normalized = ua.starts_with("Quantumult%20X").then(|| ua.replacen("%20", " ", 1));
    let ua = normalized.as_deref().unwrap_or(ua);
    let identity = CLIENTS.iter().find(|rule| rule.matches(ua))?;
    let automatic = CLIENTS
        .iter()
        .find(|rule| rule.target.is_some() && rule.matches(ua));
    Some(Client {
        name: identity.name,
        version: identity.client_version(ua),
        target: automatic.and_then(|rule| rule.target.clone()),
        new_name: automatic.and_then(|rule| rule.new_name),
    })
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum TargetSource {
    UserAgent,
    Fixed,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetResolution {
    #[serde(serialize_with = "serialize_target")]
    pub target: Target,
    pub target_source: TargetSource,
    pub client_name: Option<&'static str>,
    pub client_version: Option<String>,
    pub surge_version: Option<u32>,
    pub clash_new_name: Option<bool>,
    pub source_user_agent: &'static str,
}

fn serialize_target<S: serde::Serializer>(
    target: &Target,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&target.to_str())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetError {
    pub error: String,
    pub client_name: Option<&'static str>,
    pub client_version: Option<String>,
}

pub fn resolve_target(
    target: &str,
    ua: &str,
    ver: Option<u32>,
    new_name: Option<bool>,
) -> Result<TargetResolution, TargetError> {
    let client = identify_client(ua);
    let fail = |error: &str| TargetError {
        error: error.into(),
        client_name: client.as_ref().map(|client| client.name),
        client_version: client.as_ref().and_then(|client| client.version.clone()),
    };
    let automatic = target == "auto";
    let mut selected = if automatic {
        client
            .as_ref()
            .and_then(|client| client.target.clone())
            .ok_or_else(|| fail("Invalid target!"))?
    } else {
        Target::from_str(target).ok_or_else(|| fail("Invalid target!"))?
    };
    let surge_version = if let Target::Surge(detected) = selected {
        // Upstream's auto mapping overrides the explicit Surge version.
        let version = if automatic {
            detected as u32
        } else {
            ver.unwrap_or(4)
        };
        let version_i32 = i32::try_from(version)
            .ok().filter(|version| *version >= 2)
            .ok_or_else(|| fail("Invalid Surge version"))?;
        selected = Target::Surge(version_i32);
        Some(version)
    } else {
        None
    };
    // UA's tribool takes the place of new_name in upstream. An undefined UA
    // value must also clear the explicit value, leaving the global default.
    let clash_new_name = if automatic {
        client.as_ref().and_then(|client| client.new_name)
    } else {
        new_name.or_else(|| selected.is_clash().then(|| crate::Settings::current().clash_use_new_field))
    };
    Ok(TargetResolution {
        source_user_agent: selected.source_user_agent(),
        target: selected,
        target_source: if automatic {
            TargetSource::UserAgent
        } else {
            TargetSource::Fixed
        },
        client_name: client.as_ref().map(|client| client.name),
        client_version: client.and_then(|client| client.version),
        surge_version,
        clash_new_name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_upstream_ua_and_version_cases() {
        for (ua, target, version, new_name) in [
            ("ClashForAndroid/1.3.0R", "clashr", None, Some(false)),
            ("ClashForAndroid/1.3.0r", "clash", None, Some(false)),
            ("ClashForAndroid/2", "clash", None, Some(false)),
            ("ClashForAndroid/2.0", "clash", None, Some(true)),
            ("ClashForAndroid/2.5.12", "clash", None, Some(true)),
            ("ClashforWindows/0.10", "clash", None, Some(false)),
            ("ClashforWindows/0.11", "clash", None, Some(true)),
            ("ClashForWindows/0.10", "clash", None, Some(true)),
            ("clash-verge/v2.0", "clash", None, Some(true)),
            ("ClashVerge/2.4.3", "clash", None, Some(true)),
            (
                "Stash/3.3.3 Clash/1.9.0",
                "clash",
                None,
                Some(true),
            ),
            ("ClashX/0.12", "clash", None, Some(true)),
            ("Surge/1000 x86", "surge", Some(4), Some(false)),
            ("Surge/500 x86", "surge", Some(3), Some(false)),
            ("Surge/1500", "surge", Some(4), Some(false)),
            ("Surge/1000", "surge", Some(3), Some(false)),
            ("Surge/800", "surge", Some(2), Some(false)),
            ("Quantumult%20X/1.0", "quanx", None, None),
            ("Quantumult X/1.0", "quanx", None, None),
            ("mihomo/1.19", "clash", None, Some(true)),
            ("clash.meta/1.19", "clash", None, Some(true)),
            ("FlClash/0.8", "clash", None, Some(true)),
            ("Loon/3.2", "loon", None, None),
            ("Kitsunebi/1.0", "v2ray", None, None),
            ("Qv2ray/2.7", "v2ray", None, None),
            ("V2rayU/4.0", "v2ray", None, None),
            ("V2RayX/1.5", "v2ray", None, None),
            ("Pharos/1.0", "mixed", None, None),
            ("Potatso/1.0", "mixed", None, None),
            ("Surfboard/2.0", "surfboard", None, None),
            ("Trojan-Qt5/1.0", "trojan", None, None),
            ("ClashX Pro/1.0", "clash", None, Some(true)),
            ("ClashX/0.13", "clash", None, Some(true)),
            ("ClashForAndroid/2.0R", "clash", None, Some(true)),
            ("Surge/367 x86", "surge", Some(2), Some(false)),
            ("Surge/906 x86", "surge", Some(4), Some(false)),
            ("Surge/368 x86", "surge", Some(3), Some(false)),
            ("Surge/1419", "surge", Some(4), Some(false)),
            ("Surge/900", "surge", Some(3), Some(false)),
        ] {
            let resolved = resolve_target("auto", ua, Some(9), Some(false)).unwrap();
            assert_eq!(resolved.target.to_str(), target, "{ua}");
            assert_eq!(resolved.surge_version, version, "{ua}");
            assert_eq!(resolved.clash_new_name, new_name, "{ua}");
            assert_eq!(resolved.target_source, TargetSource::UserAgent);
        }
    }

    #[test]
    fn shadowrocket_auto_selects_clash_format() {
        for (ua, version) in [
            ("Shadowrocket/2.2.80", "2.2.80"),
            (
                "Shadowrocket/3378 CFNetwork/3826.600.41.2.1 Darwin/24.6.0 iPhone11,8",
                "3378",
            ),
        ] {
            let selected = resolve_target("auto", ua, Some(4), Some(true)).unwrap();
            assert_eq!(selected.target, Target::Clash);
            assert_eq!(selected.target_source, TargetSource::UserAgent);
            assert_eq!(selected.client_name, Some("Shadowrocket"));
            assert_eq!(selected.client_version.as_deref(), Some(version));
            assert_eq!(selected.surge_version, None);
            assert_eq!(selected.clash_new_name, None);
            assert_eq!(selected.source_user_agent, "clash.meta");
        }
    }

    #[test]
    fn fixed_targets_and_unknown_auto_match_upstream() {
        for ua in [
            "",
            "sing-box/1.12",
            "clash/1.0",
            "shadowrocket/2.2",
            " Shadowrocket/2.2",
            "curl/8.0",
            "Mozilla/5.0",
        ] {
            assert_eq!(
                resolve_target("auto", ua, None, None).unwrap_err().error,
                "Invalid target!"
            );
        }
        assert_eq!(
            resolve_target("surge", "Shadowrocket/2.2", None, None)
                .unwrap()
                .target,
            Target::Surge(4)
        );
        let fixed = resolve_target("surge", "Surge/1500", Some(2), Some(true)).unwrap();
        assert_eq!(fixed.target, Target::Surge(2));
        assert_eq!(fixed.target_source, TargetSource::Fixed);
        assert_eq!(fixed.clash_new_name, Some(true));
        assert!(resolve_target("shadowrocket", "Clash/1.0", None, None).is_err());
        assert!(resolve_target("AUTO", "Clash/1.0", None, None).is_err());
    }

    #[test]
    fn log_identity_does_not_extend_auto_mapping_or_use_mozilla_version() {
        let chrome = identify_client("Mozilla/5.0 Chrome/131.0.0.0 Safari/537.36").unwrap();
        assert_eq!(chrome.name, "Chrome");
        assert_eq!(chrome.version.as_deref(), Some("131.0.0.0"));
        assert_eq!(chrome.target, None);
        let mihomo = identify_client("mihomo/1.19.34").unwrap();
        assert_eq!(mihomo.version.as_deref(), Some("1.19.34"));
        assert_eq!(mihomo.target, Some(Target::Clash));
        assert_eq!(
            identify_client("ClashVerge/2.4.3").unwrap().target,
            Some(Target::Clash)
        );
        let stash = identify_client("Stash/3.3.3 Clash/1.9.0").unwrap();
        assert_eq!(stash.name, "Stash");
        assert_eq!(stash.version.as_deref(), Some("3.3.3"));
        assert_eq!(stash.target, Some(Target::Clash));
    }
}
