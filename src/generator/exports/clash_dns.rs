use std::collections::{HashMap, HashSet};

use serde_yaml::Value;
use url::Url;

/// Only opted-in templates change empty-group behavior or require proxy DNS.
pub(super) fn dns_guard_enabled(config: &Value) -> bool {
    config["x-subconverter"]["dns-guard"].as_bool() == Some(true)
}

/// Validate the generated configuration, then remove converter-only metadata.
pub(super) fn validate_dns(
    config: &mut Value,
    new_field_names: bool,
    native_proxy: Option<&str>,
) -> Result<(), String> {
    let metadata = config
        .as_mapping_mut()
        .and_then(|map| map.remove(Value::String("x-subconverter".into())));
    let Some(metadata) = metadata else {
        return Ok(());
    };
    match metadata.get("dns-guard") {
        Some(Value::Bool(true)) => {}
        Some(Value::Bool(false)) => return Ok(()),
        _ => return Err("x-subconverter.dns-guard must be a boolean".into()),
    }

    let dns = &config["dns"];
    if dns["enable"].as_bool() != Some(true) {
        return Err("DNS guard requires dns.enable: true".into());
    }
    for key in [
        "default-nameserver",
        "proxy-server-nameserver",
        "direct-nameserver",
        "nameserver",
    ] {
        if dns[key].as_sequence().is_none_or(Vec::is_empty) {
            return Err(format!("DNS guard requires a nonempty dns.{}", key));
        }
    }
    for key in [
        "default-nameserver",
        "proxy-server-nameserver",
        "direct-nameserver",
        "nameserver",
        "fallback",
        "nameserver-policy",
        "proxy-server-nameserver-policy",
    ] {
        if !dns[key].is_null() {
            validate_encryption(&dns[key], key)?;
        }
    }

    let proxies_key = if new_field_names { "proxies" } else { "Proxy" };
    let groups_key = if new_field_names {
        "proxy-groups"
    } else {
        "Proxy Group"
    };
    let mut proxies: HashSet<&str> = config[proxies_key]
        .as_sequence()
        .into_iter()
        .flatten()
        .filter_map(|proxy| proxy["name"].as_str())
        .collect();
    if !proxies.is_empty() {
        proxies.extend(native_proxy);
    }
    let groups: HashMap<&str, &Value> = config[groups_key]
        .as_sequence()
        .into_iter()
        .flatten()
        .filter_map(|group| group["name"].as_str().map(|name| (name, group)))
        .collect();
    let providers: HashSet<&str> = config["proxy-providers"]
        .as_mapping()
        .into_iter()
        .flat_map(|map| map.keys())
        .filter_map(Value::as_str)
        .collect();
    let mut reachable = HashMap::new();

    for key in [
        "default-nameserver",
        "proxy-server-nameserver",
        "direct-nameserver",
        "nameserver",
        "fallback",
        "nameserver-policy",
        "proxy-server-nameserver-policy",
    ] {
        let requires_proxy = matches!(key, "nameserver" | "fallback");
        for server in server_strings(&dns[key]) {
            let outbound = server
                .split_once('#')
                .and_then(|(_, fragment)| fragment.split('&').find(|part| !part.contains('=')))
                .filter(|name| !name.is_empty());
            let Some(outbound) = outbound else {
                if requires_proxy {
                    return Err(format!(
                        "DNS guard requires an explicit proxy outbound in dns.{}",
                        key
                    ));
                }
                continue;
            };
            let outbound = urlencoding::decode(outbound)
                .map_err(|err| format!("Invalid DNS outbound: {}", err))?;
            if !requires_proxy && matches!(outbound.as_ref(), "DIRECT" | "RULES") {
                continue;
            }
            if !has_proxy(
                &outbound,
                &proxies,
                &groups,
                &providers,
                &mut HashSet::new(),
                &mut reachable,
            )? {
                return Err(format!("DNS outbound '{}' has no proxy nodes", outbound));
            }
        }
    }
    Ok(())
}

fn server_strings(value: &Value) -> Vec<&str> {
    match value {
        Value::String(server) => vec![server],
        Value::Sequence(servers) => servers.iter().flat_map(server_strings).collect(),
        Value::Mapping(policy) => policy.values().flat_map(server_strings).collect(),
        _ => Vec::new(),
    }
}

fn validate_encryption(value: &Value, key: &str) -> Result<(), String> {
    match value {
        Value::String(server) => {
            let endpoint = Url::parse(server)
                .map_err(|_| format!("DNS guard rejects plaintext or system DNS in dns.{}", key))?;
            if !matches!(endpoint.scheme(), "https" | "tls" | "quic" | "h3") {
                return Err(format!("DNS guard requires encrypted DNS in dns.{}", key));
            }
            if key == "default-nameserver"
                && !matches!(
                    endpoint.host(),
                    Some(url::Host::Ipv4(_) | url::Host::Ipv6(_))
                )
            {
                return Err("DNS guard requires IP endpoints in dns.default-nameserver".into());
            }
            Ok(())
        }
        Value::Sequence(servers) => {
            for server in servers {
                validate_encryption(server, key)?;
            }
            Ok(())
        }
        Value::Mapping(policy) => {
            for server in policy.values() {
                validate_encryption(server, key)?;
            }
            Ok(())
        }
        _ => Err(format!("Invalid DNS servers in dns.{}", key)),
    }
}

fn has_proxy<'a>(
    name: &str,
    proxies: &HashSet<&str>,
    groups: &HashMap<&'a str, &'a Value>,
    providers: &HashSet<&str>,
    visiting: &mut HashSet<&'a str>,
    reachable: &mut HashMap<&'a str, bool>,
) -> Result<bool, String> {
    if matches!(name, "DIRECT" | "REJECT" | "REJECT-DROP" | "PASS") {
        return Ok(false);
    }
    if proxies.contains(name) {
        return Ok(true);
    }
    if let Some(found) = reachable.get(name) {
        return Ok(*found);
    }
    let (&name, group) = groups
        .get_key_value(name)
        .ok_or_else(|| format!("DNS outbound references missing proxy or group '{}'", name))?;
    if !visiting.insert(name) {
        return Err(format!("DNS outbound contains a group cycle at '{}'", name));
    }

    let mut found = false;
    for provider in group["use"].as_sequence().into_iter().flatten() {
        let provider = provider
            .as_str()
            .ok_or("Invalid DNS outbound provider name")?;
        if !providers.contains(provider) {
            return Err(format!(
                "DNS outbound references missing provider '{}'",
                provider
            ));
        }
        found = true;
    }
    for member in group["proxies"].as_sequence().into_iter().flatten() {
        let member = member.as_str().ok_or("Invalid DNS outbound group member")?;
        // Inspect every branch, including those after a valid node or explicit DIRECT.
        found |= has_proxy(member, proxies, groups, providers, visiting, reachable)?;
    }
    visiting.remove(name);
    reachable.insert(name, found);
    Ok(found)
}
