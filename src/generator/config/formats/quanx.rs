use std::collections::HashSet;

use crate::generator::config::group::{resolve_proxy_groups, validate_groups};
use crate::generator::config::remark::process_remark;
use crate::generator::ruleconvert::ruleset_to_ini::{ruleset_to_ini, IniDialect};
use crate::models::{
    ExtraSettings, Proxy, ProxyGroupConfigs, ProxyGroupType, ProxyType, QuanxNodeDelivery,
    RulesetContent,
};
use crate::utils::ini_reader::IniReader;
use crate::utils::string::{hash, join, replace_all_distinct};
use crate::utils::tribool::BoolTriboolExt;
use crate::utils::url::get_url_arg;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuanxMitm {
    pub passphrase: String,
    pub p12: String,
}

/// Convert proxies to QuantumultX format (main entry point)
///
/// This function converts a list of proxies to QuantumultX format,
/// using a base configuration as a template and applying rules from ruleset_content_array.
///
/// # Arguments
/// * `nodes` - List of proxy nodes to convert
/// * `base_conf` - Base QuantumultX configuration as a string
/// * `ruleset_content_array` - Array of ruleset contents to apply
/// * `extra_proxy_group` - Extra proxy group configurations
/// * `ext` - Extra settings for conversion
///
/// # Returns
/// * QuantumultX configuration as a string
pub async fn proxy_to_quanx(
    nodes: &mut Vec<Proxy>,
    base_conf: &str,
    ruleset_content_array: &mut Vec<RulesetContent>,
    extra_proxy_group: &ProxyGroupConfigs,
    ext: &mut ExtraSettings,
) -> Result<String, String> {
    proxy_to_quanx_with_mitm(
        nodes,
        base_conf,
        ruleset_content_array,
        extra_proxy_group,
        ext,
        None,
    )
    .await
}

pub(crate) async fn proxy_to_quanx_with_mitm(
    nodes: &mut Vec<Proxy>,
    base_conf: &str,
    ruleset_content_array: &mut Vec<RulesetContent>,
    extra_proxy_group: &ProxyGroupConfigs,
    ext: &mut ExtraSettings,
    mitm: Option<&QuanxMitm>,
) -> Result<String, String> {
    let mut ini = IniReader::new();
    ini.store_any_line = true;

    // Add direct save sections
    ini.add_direct_save_section("general");
    ini.add_direct_save_section("dns");
    ini.add_direct_save_section("rewrite_remote");
    ini.add_direct_save_section("rewrite_local");
    ini.add_direct_save_section("task_local");
    ini.add_direct_save_section("http_backend");
    ini.add_direct_save_section("mitm");
    ini.add_direct_save_section("server_remote");
    ini.add_direct_save_section("filter_local");
    ini.add_direct_save_section("filter_remote");

    let mut base_has_native_policies = false;
    // Parse base configuration if not in nodelist mode
    if !ext.nodelist {
        if !base_conf.is_empty() {
            ini.parse(base_conf)
                .map_err(|error| format!("Invalid Quantumult X base: {error}"))?;
        }
        base_has_native_policies = ini
            .get_items("policy")
            .map(|items| !items.is_empty())
            .unwrap_or(false);
        if !ext.quanx_excluded_proxy_groups.is_empty() {
            prune_native_policies(&mut ini, &ext.quanx_excluded_proxy_groups)?;
        }
        let resources = ini.get_all("server_remote", "{NONAME}").unwrap_or_default();
        if ext.quanx_node_delivery == QuanxNodeDelivery::Remote {
            if resources.is_empty() && ext.quanx_resources.is_empty() {
                return Err(
                    "Quantumult X remote node delivery requires a [server_remote] URL".into(),
                );
            }
            if !ini.section_exist("server_local") {
                return Err(
                    "Quantumult X remote node delivery requires a [server_local] section".into(),
                );
            }
            ini.erase_section_by_name("server_local");
        }
        for resource in resources {
            let value = resource.split(',').next().unwrap_or("").trim();
            let url = url::Url::parse(value)
                .map_err(|_| "Quantumult X [server_remote] requires an absolute HTTP(S) URL")?;
            if !matches!(url.scheme(), "https" | "http") || url.host_str().is_none() {
                return Err("Quantumult X [server_remote] requires an absolute HTTP(S) URL".into());
            }
        }
    }

    // Process nodes and rules
    proxy_to_quanx_internal(
        nodes,
        &mut ini,
        ruleset_content_array,
        extra_proxy_group,
        ext,
        base_has_native_policies,
    )
    .await?;

    // Return result based on mode (nodelist or full config)
    if ext.nodelist {
        let mut all_nodes = Vec::new();
        if ini.get_all("server_local", "{NONAME}").is_ok() {
            all_nodes = ini.get_all("server_local", "{NONAME}").unwrap();
        }

        if !all_nodes.is_empty() {
            return Ok(join(&all_nodes, "\n"));
        }

        return Err("No supported Quantumult X nodes".into());
    }

    if let Some(mitm) = mitm {
        if [&mitm.passphrase, &mitm.p12].iter().any(|value| {
            value
                .chars()
                .any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
        }) {
            return Err("Quantumult X MITM values must be single-line strings".into());
        }
        let section = ini
            .section_items_mut("mitm")
            .ok_or("Quantumult X MITM requires a [mitm] section in the selected base")?;
        section.retain(|(key, line)| {
            let name = if key == "{NONAME}" {
                line.split_once('=').map_or("", |(name, _)| name.trim())
            } else {
                key.as_str()
            };
            !name.eq_ignore_ascii_case("passphrase") && !name.eq_ignore_ascii_case("p12")
        });
        section.push(("passphrase".into(), mitm.passphrase.clone()));
        section.push(("p12".into(), mitm.p12.clone()));
    }

    if base_has_native_policies {
        ext.report.forwarded_rulesets = Some(
            ini.get_all("filter_remote", "{NONAME}").unwrap_or_default().iter().filter(|value| {
                value.starts_with("https://") || value.starts_with("http://")
            }).count(),
        );
    }
    Ok(ini.to_string())
}

fn prune_native_policies(ini: &mut IniReader, excluded: &HashSet<String>) -> Result<(), String> {
    let policies = ini
        .section_items_mut("policy")
        .ok_or("Quantumult X policy exclusions require a native [policy] section")?;
    for name in excluded {
        if !policies
            .iter()
            .any(|(_, value)| value.split(',').next().is_some_and(|p| p.trim() == name))
        {
            return Err(format!("Unknown Quantumult X policy to exclude: {name}"));
        }
    }
    policies.retain(|(_, value)| {
        !value
            .split(',')
            .next()
            .is_some_and(|name| excluded.contains(name.trim()))
    });
    for (_, value) in policies {
        if !value
            .split(',')
            .skip(1)
            .any(|member| excluded.contains(member.trim()))
        {
            continue;
        }
        let retained: Vec<_> = value
            .split(',')
            .enumerate()
            .filter_map(|(index, member)| {
                (index == 0 || !excluded.contains(member.trim())).then_some(member)
            })
            .collect();
        if retained.len() == 1 {
            return Err(format!(
                "Quantumult X policy lost all members: {}",
                retained[0]
            ));
        }
        *value = retained.join(",");
    }
    if let Some(filters) = ini.section_items_mut("filter_local") {
        for (_, line) in filters.iter() {
            let (is_final, policy) = local_filter_policy(line);
            if is_final && policy.is_some_and(|name| excluded.contains(name)) {
                return Err("Cannot exclude the Quantumult X final policy".into());
            }
        }
        filters.retain(|(_, line)| {
            !local_filter_policy(line)
                .1
                .is_some_and(|name| excluded.contains(name))
        });
    }
    if let Some(resources) = ini.section_items_mut("filter_remote") {
        let keep: Vec<_> = resources
            .iter()
            .map(|(_, line)| retain_remote_filter(line, excluded))
            .collect::<Result<_, _>>()?;
        let mut keep = keep.into_iter();
        resources.retain(|_| keep.next().unwrap_or(true));
    }
    Ok(())
}

fn local_filter_policy(line: &str) -> (bool, Option<&str>) {
    let mut fields = line.split(',').map(str::trim);
    let final_rule = fields
        .next()
        .is_some_and(|kind| kind.eq_ignore_ascii_case("final"));
    let policy = fields.nth(usize::from(!final_rule));
    (final_rule, policy)
}

fn retain_remote_filter(line: &str, excluded: &HashSet<String>) -> Result<bool, String> {
    let mut fields = line.split(',').map(str::trim);
    let source = fields.next().unwrap_or_default();
    let options: Vec<_> = fields.filter_map(|field| field.split_once('=')).collect();
    let option = |key| {
        options
            .iter()
            .find(|(name, _)| name.trim() == key)
            .map(|(_, value)| value.trim())
    };
    if let Some(policy) = option("force-policy") {
        return Ok(!excluded.contains(policy));
    }
    if option("opt-parser") != Some("true") {
        return Ok(true);
    }

    let mut removed = false;
    let mut retained = false;
    let mut check_policy = |encoded: &str| {
        let policy = urlencoding::decode(encoded).unwrap_or(std::borrow::Cow::Borrowed(encoded));
        if excluded.contains(policy.trim()) {
            removed = true;
        } else {
            retained = true;
        }
    };
    if let Some((_, fragment)) = source.split_once('#') {
        for (key, value) in fragment.split('&').filter_map(|arg| arg.split_once('=')) {
            match key {
                "policy" => check_policy(value),
                "pset" => visit_mapped_policies(value, &mut check_policy),
                _ => {}
            }
        }
    }
    if removed && retained {
        return Err(format!(
            "Quantumult X filter resource {:?} maps to both excluded and retained policies",
            option("tag").unwrap_or("untagged")
        ));
    }
    Ok(!removed)
}

fn visit_mapped_policies(value: &str, mut visit: impl FnMut(&str)) {
    let mut target = None;
    let mut chars = value.char_indices();
    while let Some((index, ch)) = chars.next() {
        match ch {
            '\\' => {
                chars.next();
            }
            '@' if target.is_none() => target = Some(index + 1),
            '+' if target.is_some() => {
                if let Some(start) = target.take() {
                    visit(&value[start..index]);
                }
            }
            _ => {}
        }
    }
    if let Some(start) = target {
        visit(&value[start..]);
    }
}

/// Internal function for converting proxies to QuantumultX format
///
/// This function handles the actual conversion logic for QuantumultX.
///
/// # Arguments
/// * `nodes` - List of proxy nodes to convert
/// * `ini` - INI reader to store configuration
/// * `ruleset_content_array` - Array of ruleset contents to apply
/// * `extra_proxy_group` - Extra proxy group configurations
/// * `ext` - Extra settings for conversion
async fn proxy_to_quanx_internal(
    nodes: &mut Vec<Proxy>,
    ini: &mut IniReader,
    ruleset_content_array: &mut Vec<RulesetContent>,
    extra_proxy_group: &ProxyGroupConfigs,
    ext: &mut ExtraSettings,
    base_has_native_policies: bool,
) -> Result<(), String> {
    let mut nodelist = Vec::new();
    let mut remarks_list = Vec::new();

    let local_nodes = ext.nodelist || ext.quanx_node_delivery == QuanxNodeDelivery::Inline;
    let declarations = crate::models::node_policy::NodePolicy {
        quanx_resources: ext.quanx_resources.clone(),
        ..Default::default()
    };
    let resources = declarations.quanx_resources()?;
    if let Some(id) = ext.quanx_resource.as_deref() {
        if !resources.iter().any(|(name, _)| *name == id) {
            return Err("Unknown Quantumult X resource".into());
        }
    }
    if local_nodes {
        ini.set_current_section("server_local");
        ini.erase_section();
    }
    let mut partitioned_nodes = Vec::new();
    let mut compatible = 0;

    // Process each proxy node
    for node in nodes.iter_mut() {
        // Add proxy type prefix if enabled
        if ext.append_proxy_type {
            let proxy_type = node.proxy_type.to_string();
            node.remark = format!("[{}] {}", proxy_type, node.remark);
        }

        // Process remark
        let mut remark = node.remark.clone();
        process_remark(&mut remark, &remarks_list, false);
        node.remark = remark;

        // Extract node properties for easier access
        let hostname = &node.hostname;
        let port = node.port.to_string();
        let username = node.username.as_deref().unwrap_or("");
        let password = node.password.as_deref().unwrap_or("");
        let method = node.encrypt_method.as_deref().unwrap_or("");
        let id = node.user_id.as_deref().unwrap_or("");
        let transproto = node.transfer_protocol.as_deref().unwrap_or("");
        let host = node.host.as_deref().unwrap_or("");
        let path = node.path.as_deref().unwrap_or("");
        let plugin = node.plugin.as_deref().unwrap_or("");
        let pluginopts = node.plugin_option.as_deref().unwrap_or("");
        let protocol = node.protocol.as_deref().unwrap_or("");
        let protoparam = node.protocol_param.as_deref().unwrap_or("");
        let obfs = node.obfs.as_deref().unwrap_or("");
        let obfsparam = node.obfs_param.as_deref().unwrap_or("");
        let tls_secure = node.tls_secure;

        // Get option values with defaults from ext
        let mut udp = ext.udp;
        let mut tfo = ext.tfo;
        let mut tls13 = ext.tls13;

        // Override with node-specific values if present
        udp = node.udp.as_ref().map_or(udp, |val| Some(*val));
        tfo = node.tcp_fast_open.as_ref().map_or(tfo, |val| Some(*val));
        let scv = ext.skip_cert_verify.or(node.allow_insecure);
        tls13 = node.tls13.as_ref().map_or(tls13, |val| Some(*val));

        let mut _proxy_str = String::new();

        // Format proxy string based on proxy type
        match node.proxy_type {
            ProxyType::VMess => {
                let mut actual_method = method;
                if method == "auto" {
                    actual_method = "chacha20-ietf-poly1305";
                }

                _proxy_str = format!(
                    "vmess = {}:{}, method={}, password={}",
                    hostname, port, actual_method, id
                );

                if node.alter_id == 0 {
                    // AEAD is enabled when alter_id is 0
                } else {
                    _proxy_str.push_str(", aead=false");
                }

                if tls_secure && !tls13.is_undef() {
                    _proxy_str.push_str(&format!(
                        ", tls13={}",
                        if tls13.unwrap_or(false) {
                            "true"
                        } else {
                            "false"
                        }
                    ));
                }

                if transproto == "ws" {
                    if tls_secure {
                        _proxy_str.push_str(", obfs=wss");
                    } else {
                        _proxy_str.push_str(", obfs=ws");
                    }
                    _proxy_str.push_str(&format!(", obfs-host={}, obfs-uri={}", host, path));
                } else if tls_secure {
                    _proxy_str.push_str(&format!(", obfs=over-tls, obfs-host={}", host));
                }
            }
            ProxyType::Shadowsocks => {
                _proxy_str = format!(
                    "shadowsocks = {}:{}, method={}, password={}",
                    hostname, port, method, password
                );

                if !plugin.is_empty() {
                    // Handle plugin based on type
                    let plugin_hash = hash(plugin);

                    if plugin_hash == hash("simple-obfs") || plugin_hash == hash("obfs-local") {
                        if !pluginopts.is_empty() {
                            _proxy_str.push_str(&format!(
                                ", {}",
                                replace_all_distinct(pluginopts, ";", ", ")
                            ));
                        }
                    } else if plugin_hash == hash("v2ray-plugin") {
                        let opts = replace_all_distinct(pluginopts, ";", "&");
                        let mode = get_url_arg(&opts, "mode");
                        let mut plugin_type =
                            (if mode == "websocket" { "ws" } else { "" }).to_string();
                        let plugin_host = get_url_arg(&opts, "host");
                        let plugin_path = get_url_arg(&opts, "path");
                        let is_tls = opts.contains("tls");

                        if is_tls && plugin_type == "ws" {
                            plugin_type.push('s');
                            if !tls13.is_undef() {
                                _proxy_str.push_str(&format!(
                                    ", tls13={}",
                                    if tls13.unwrap_or(false) {
                                        "true"
                                    } else {
                                        "false"
                                    }
                                ));
                            }
                        }

                        _proxy_str.push_str(&format!(", obfs={}", plugin_type));

                        if !plugin_host.is_empty() {
                            _proxy_str.push_str(&format!(", obfs-host={}", plugin_host));
                        }

                        if !plugin_path.is_empty() {
                            _proxy_str.push_str(&format!(", obfs-uri={}", plugin_path));
                        }
                    } else {
                        continue; // Skip unsupported plugin
                    }
                }
            }
            ProxyType::ShadowsocksR => {
                _proxy_str = format!(
                    "shadowsocks = {}:{}, method={}, password={}, ssr-protocol={}",
                    hostname, port, method, password, protocol
                );

                if !protoparam.is_empty() {
                    _proxy_str.push_str(&format!(", ssr-protocol-param={}", protoparam));
                }

                _proxy_str.push_str(&format!(", obfs={}", obfs));

                if !obfsparam.is_empty() {
                    _proxy_str.push_str(&format!(", obfs-host={}", obfsparam));
                }
            }
            ProxyType::HTTP | ProxyType::HTTPS => {
                _proxy_str = format!(
                    "http = {}:{}, username={}, password={}",
                    hostname,
                    port,
                    if username.is_empty() {
                        "none"
                    } else {
                        username
                    },
                    if password.is_empty() {
                        "none"
                    } else {
                        password
                    }
                );

                if tls_secure {
                    _proxy_str.push_str(", over-tls=true");
                    if let Some(tls_host) =
                        node.server_name.as_deref().filter(|name| !name.is_empty())
                    {
                        _proxy_str.push_str(&format!(", tls-host={tls_host}"));
                    }
                    if !tls13.is_undef() {
                        _proxy_str.push_str(&format!(
                            ", tls13={}",
                            if tls13.unwrap_or(false) {
                                "true"
                            } else {
                                "false"
                            }
                        ));
                    }
                } else {
                    _proxy_str.push_str(", over-tls=false");
                }
            }
            ProxyType::Trojan => {
                _proxy_str = format!("trojan = {}:{}, password={}", hostname, port, password);

                if tls_secure {
                    let tls_host = node.sni.as_deref().filter(|name| !name.is_empty()).unwrap_or(host);
                    _proxy_str.push_str(&format!(", over-tls=true, tls-host={}", tls_host));
                    if !tls13.is_undef() {
                        _proxy_str.push_str(&format!(
                            ", tls13={}",
                            if tls13.unwrap_or(false) {
                                "true"
                            } else {
                                "false"
                            }
                        ));
                    }
                } else {
                    _proxy_str.push_str(", over-tls=false");
                }

                if transproto == "ws" {
                    if let Some(headers) = &node.ws_headers {
                        let unsupported = headers
                            .keys()
                            .any(|name| !name.eq_ignore_ascii_case("host"));
                        if unsupported {
                            ext.skip_unsupported("TROJAN_WS_HEADERS")?;
                            continue;
                        }
                    }
                    let ws_host = node.ws_headers.as_ref().and_then(|headers| {
                        headers
                            .iter()
                            .find(|(name, _)| name.eq_ignore_ascii_case("host"))
                            .map(|(_, value)| value.as_str())
                    }).unwrap_or(host);
                    _proxy_str.push_str(&format!(
                        ", obfs=wss, obfs-host={}, obfs-uri={}",
                        ws_host,
                        if path.is_empty() { "/" } else { path }
                    ));
                }
            }
            ProxyType::Socks5 => {
                _proxy_str = format!("socks5 = {}:{}", hostname, port);

                let has_auth = !username.is_empty() && !password.is_empty();
                if has_auth {
                    _proxy_str.push_str(&format!(", username={}, password={}", username, password));
                }
                if tls_secure {
                    _proxy_str.push_str(", over-tls=true");
                    if !host.is_empty() {
                        _proxy_str.push_str(&format!(", tls-host={host}"));
                    }
                    if let Some(tls13) = tls13 {
                        _proxy_str.push_str(&format!(", tls13={tls13}"));
                    }
                } else if has_auth {
                    _proxy_str.push_str(", over-tls=false");
                }
            }
            _ => {
                ext.skip_unsupported("UNSUPPORTED_PROTOCOL")?;
                continue;
            }
        }

        // Add common options
        if !tfo.is_undef() {
            _proxy_str.push_str(&format!(
                ", fast-open={}",
                if tfo.unwrap_or(false) {
                    "true"
                } else {
                    "false"
                }
            ));
        }

        if !udp.is_undef() {
            _proxy_str.push_str(&format!(
                ", udp-relay={}",
                if udp.unwrap_or(false) {
                    "true"
                } else {
                    "false"
                }
            ));
        }

        // Add TLS verification option (scv is reversed for QuantumultX)
        if tls_secure
            && !scv.is_undef()
            && node.proxy_type != ProxyType::Shadowsocks
            && node.proxy_type != ProxyType::ShadowsocksR
        {
            _proxy_str.push_str(&format!(
                ", tls-verification={}",
                if scv.unwrap_or(false) {
                    "false"
                } else {
                    "true"
                }
            ));
        }

        // Add tag
        _proxy_str.push_str(&format!(", tag={}", node.remark));

        // Add to INI
        compatible += 1;
        let resource = if resources.is_empty() {
            None
        } else {
            let mut matches = resources.iter().filter(|(_, selectors)| {
                selectors.iter().all(|selector| selector.matches(node))
            });
            let id = matches.next().ok_or("Quantumult X node has no resource")?.0;
            if matches.next().is_some() {
                return Err("Quantumult X node matches more than one resource".into());
            }
            Some(id)
        };
        remarks_list.push(node.remark.clone());
        if let Some(id) = resource {
            partitioned_nodes.push((id, node.clone()));
        }
        if !local_nodes || ext.quanx_resource.as_deref().is_some_and(|id| resource != Some(id)) {
            if !local_nodes {
                ext.report.record_export(node);
            }
            continue;
        }
        ext.report.record_export(node);
        ini.set_current("{NONAME}", &_proxy_str).unwrap_or(());
        nodelist.push(node.clone());
    }

    // Stop here if nodelist mode is enabled
    if ext.nodelist {
        return Ok(());
    }

    if !resources.is_empty() {
        let base_url = ext.quanx_resource_url.as_deref()
            .ok_or("Quantumult X resource delivery requires a public subscription URL")?;
        let mut url = url::Url::parse(base_url).map_err(|_| "Invalid subscription URL")?;
        url.set_query(None);
        ini.set_current_section("server_remote");
        ini.erase_section();
        for (id, _) in &resources {
            if partitioned_nodes.iter().any(|(resource, _)| resource == id) {
                url.query_pairs_mut().clear().append_pair("resource", id);
                ini.set_current("{NONAME}", &format!(
                    "{url}, tag={id}, update-interval=21600, opt-parser=false, enabled=true"
                )).map_err(|_| "Could not write Quantumult X resource")?;
            }
        }
        let groups = validate_partitioned_policies(ini, &partitioned_nodes, &ext.required_proxy_groups)?;
        ext.report.groups.extend(groups);
    }
    if compatible == 0 && (local_nodes || !resources.is_empty()) {
        return Err("No supported Quantumult X nodes".into());
    }
    let groups = if base_has_native_policies {
        &[][..]
    } else {
        extra_proxy_group.as_slice()
    };
    ini.set_current_section("policy");
    let original_groups = ini.get_items("policy").unwrap_or_default();
    if !groups.is_empty() {
        ini.erase_section();
    }

    // Process proxy groups
    for (group, mut filtered_nodelist) in
        if base_has_native_policies {
            Vec::new()
        } else {
            resolve_proxy_groups(groups, &nodelist, ruleset_content_array, true, ext)?
        }
    {
        let mut _type_str = String::new();

        // Determine group type
        match group.group_type {
            ProxyGroupType::Select => {
                _type_str = "static".to_string();
            }
            ProxyGroupType::URLTest => {
                _type_str = "url-latency-benchmark".to_string();
            }
            ProxyGroupType::Fallback => {
                _type_str = "available".to_string();
            }
            ProxyGroupType::LoadBalance => {
                _type_str = "round-robin".to_string();
            }
            ProxyGroupType::SSID => {
                _type_str = "ssid".to_string();

                // Special handling for SSID groups
                for proxy in &mut filtered_nodelist {
                    *proxy = replace_all_distinct(proxy, "=", ":");
                }
            }
            _ => continue,
        }

        // Generate node list for non-SSID groups
        if group.group_type != ProxyGroupType::SSID {
            if filtered_nodelist.is_empty() {
                filtered_nodelist.push("direct".to_string());
            }
            for name in &mut filtered_nodelist {
                if name.eq_ignore_ascii_case("DIRECT")
                    || name.eq_ignore_ascii_case("REJECT")
                    || name.eq_ignore_ascii_case("REJECT-TINYGIF")
                {
                    name.make_ascii_lowercase();
                }
            }

            // Force groups with 1 node to be static
            if filtered_nodelist.len() < 2 {
                _type_str = "static".to_string();
            }
        }

        // Join proxies
        let proxies = join(&filtered_nodelist, ", ");

        // Create group string
        let mut single_group = format!("{}={}, {}", _type_str, group.name, proxies);

        // Add type-specific options
        if _type_str != "static" && group.group_type != ProxyGroupType::SSID {
            single_group.push_str(&format!(", check-interval={}", group.interval));

            if group.tolerance > 0 {
                single_group.push_str(&format!(", tolerance={}", group.tolerance));
            }
        }

        let icon = group.icon.as_deref().or_else(|| {
            original_groups.iter().find_map(|(_, original)| {
                let mut fields = original.split(',').map(str::trim);
                if fields.next()? != group.name {
                    return None;
                }
                fields.find_map(|field| field.strip_prefix("img-url="))
            })
        });
        if let Some(icon) = icon {
            single_group.push_str(&format!(", img-url={icon}"));
        }

        // Add to INI
        ini.set_current("{NONAME}", &single_group).unwrap_or(());
    }

    // Generate rules if enabled
    if ext.enable_rule_generator {
        ruleset_to_ini(
            ini,
            ruleset_content_array,
            IniDialect::QuantumultX,
            ext.overwrite_original_rules,
            &ext.managed_config_prefix,
        )
        .await;
    }
    Ok(())
}

fn validate_partitioned_policies(
    ini: &mut IniReader,
    nodes: &[(&str, Proxy)],
    required: &[String],
) -> Result<Vec<(String, Vec<String>)>, String> {
    let items = ini.get_items("policy").map_err(|_| "Missing Quantumult X policies")?;
    let mut empty = HashSet::new();
    let mut groups = Vec::new();
    for (_, value) in &items {
        let mut fields = value.split(',').map(str::trim);
        let name = fields.next().filter(|value| !value.is_empty()).ok_or("Invalid Quantumult X policy")?;
        let mut members = Vec::new();
        let mut resource_regex = None;
        let mut node_regex = None;
        for field in fields {
            match field.split_once('=') {
                Some((key, pattern)) if matches!(key, "resource-tag-regex" | "server-tag-regex") => {
                    let regex = fancy_regex::Regex::new(pattern).map_err(|_| "Invalid Quantumult X policy selector")?;
                    if key == "resource-tag-regex" {
                        resource_regex = Some(regex);
                    } else {
                        node_regex = Some(regex);
                    }
                }
                None if !field.is_empty() => members.push(field.to_owned()),
                _ => {}
            }
        }
        if resource_regex.is_some() || node_regex.is_some() {
            members.extend(nodes.iter().filter_map(|(tag, node)| {
                let matches = |regex: &Option<fancy_regex::Regex>, value| {
                    regex.as_ref().is_none_or(|regex| regex.is_match(value).unwrap_or(false))
                };
                (matches(&resource_regex, tag) && matches(&node_regex, node.remark.as_str()))
                    .then(|| node.remark.clone())
            }));
        }
        if members.is_empty() {
            empty.insert(name.to_owned());
        }
        let group = crate::models::ProxyGroupConfig { name: name.into(), ..Default::default() };
        groups.push((group, members));
    }
    if required.iter().any(|name| empty.contains(name)) {
        return Err("Required Quantumult X policy has no eligible nodes".into());
    }
    if !empty.is_empty() {
        prune_native_policies(ini, &empty)?;
        groups.retain(|(group, _)| !empty.contains(&group.name));
        for (_, members) in &mut groups {
            members.retain(|member| !empty.contains(member));
        }
    }
    let graph = groups.iter().map(|(group, members)| (group, members.clone())).collect::<Vec<_>>();
    let proxies = nodes.iter().map(|(_, node)| node.clone()).collect::<Vec<_>>();
    validate_groups(&graph, &proxies, required, Some("proxy"))?;
    Ok(groups.into_iter().map(|(group, members)| (group.name, members)).collect())
}
