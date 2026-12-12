//! Native Shadowrocket full configuration export.
use super::ini_common::{parse_base, write_proxy_groups};
use crate::generator::config::remark::process_remark;
use crate::generator::ruleconvert::ruleset_to_ini::{ruleset_to_ini, IniDialect};
use crate::models::{ExtraSettings, Proxy, ProxyGroupConfigs, ProxyType, RulesetContent};
use crate::utils::tribool::TriboolExt;

pub async fn proxy_to_shadowrocket(
    nodes: &mut Vec<Proxy>,
    base_conf: &str,
    rulesets: &mut Vec<RulesetContent>,
    groups: &ProxyGroupConfigs,
    ext: &mut ExtraSettings,
) -> Result<String, String> {
    let mut ini = parse_base(base_conf, ext.nodelist, "Shadowrocket")?;
    let mut names = Vec::new();
    let mut exported = Vec::new();
    let mut output = String::new();
    for node in nodes {
        if ext.append_proxy_type {
            node.remark = format!("[{}] {}", node.proxy_type.to_string(), node.remark);
        }
        let mut remark = node.remark.clone();
        process_remark(&mut remark, &names, false);
        let value = shadowrocket_node(node, ext)?;
        if ext.nodelist {
            output.push_str(&format!("{remark} = {value}\n"));
        } else {
            ini.set_current("{NONAME}", &format!("{remark} = {value}"))
                .map_err(|error| format!("Cannot write Shadowrocket node: {error:?}"))?;
            let mut saved = node.clone();
            saved.remark = remark.clone();
            exported.push(saved);
        }
        names.push(remark);
    }
    if ext.nodelist {
        return Ok(output);
    }
    write_proxy_groups(&mut ini, &exported, groups, ext, IniDialect::Shadowrocket);
    if ext.enable_rule_generator {
        ruleset_to_ini(
            &mut ini,
            rulesets,
            IniDialect::Shadowrocket,
            ext.overwrite_original_rules,
            "",
        )
        .await;
    }
    Ok(ini.to_string())
}

/// Shadowrocket's native [Proxy] fields differ from Surge's even though both
/// use INI sections. See LOWERTOP/Shadowrocket lazy.conf's maintained examples.
fn shadowrocket_node(node: &Proxy, ext: &ExtraSettings) -> Result<String, String> {
    use crate::models::proxy_node::combined::CombinedProxy;
    let fail = || {
        format!("Shadowrocket export cannot represent node '{}' ({}) with its protocol/transport; refusing to omit it",
        node.remark, node.proxy_type.to_string())
    };
    // These security/transport options have no verified native mapping yet.
    if node.ca.as_deref().is_some_and(|value| !value.is_empty())
        || node
            .ca_str
            .as_deref()
            .is_some_and(|value| !value.is_empty())
        || node
            .fingerprint
            .as_deref()
            .is_some_and(|value| !value.is_empty())
        || node
            .underlying_proxy
            .as_deref()
            .is_some_and(|value| !value.is_empty())
    {
        return Err(fail());
    }
    let mut insecure = node.allow_insecure.define(ext.skip_cert_verify);
    let mut udp = node.udp.define(ext.udp);
    let mut alpn = &node.alpn;
    let password = node.password.as_deref().unwrap_or("");
    let mut value = match node.proxy_type {
        ProxyType::Shadowsocks => {
            if node.plugin.as_deref().is_some_and(|plugin| {
                !plugin.is_empty() && !matches!(plugin, "simple-obfs" | "obfs-local")
            }) {
                return Err(fail());
            }
            let mut output = format!(
                "ss, {}, {}, password={}, method={}",
                node.hostname,
                node.port,
                password,
                node.encrypt_method.as_deref().unwrap_or("")
            );
            if let Some(options) = &node.plugin_option {
                output.push_str(&format!(", {}", options.replace(';', ", ")));
            }
            output
        }
        ProxyType::VMess => {
            if !matches!(
                node.transfer_protocol.as_deref().unwrap_or("tcp"),
                "" | "tcp" | "ws"
            ) {
                return Err(fail());
            }
            let mut output = format!(
                "vmess, {}, {}, password={}, alterId={}, method=auto, tls={}",
                node.hostname,
                node.port,
                node.user_id.as_deref().unwrap_or(""),
                node.alter_id,
                node.tls_secure
            );
            if node.transfer_protocol.as_deref() == Some("ws") {
                output.push_str(&format!(
                    ", obfs=websocket, obfs-uri={}",
                    node.path.as_deref().unwrap_or("/")
                ));
                if let Some(host) = &node.host {
                    output.push_str(&format!(", obfs-host={host}"));
                }
            }
            output
        }
        ProxyType::Vless => {
            let Some(CombinedProxy::Vless(vless)) = &node.combined_proxy else {
                return Err(fail());
            };
            // Reality and other transports require additional client-specific
            // fields; reject them until their mapping is verified.
            if vless.reality_public_key.is_some()
                || !matches!(vless.network.as_deref().unwrap_or("tcp"), "" | "tcp" | "ws")
                || vless.flow.as_deref().is_some_and(|flow| !flow.is_empty())
                || vless.fingerprint.is_some()
                || vless.client_fingerprint.is_some()
                || vless.packet_addr == Some(true)
                || vless.xudp == Some(true)
                || vless.packet_encoding.is_some()
                || vless.ws_headers.as_ref().is_some_and(|headers| {
                    headers
                        .keys()
                        .any(|name| !name.eq_ignore_ascii_case("host"))
                })
            {
                return Err(fail());
            }
            insecure = vless.skip_cert_verify.define(ext.skip_cert_verify);
            udp = Some(vless.udp);
            alpn = &vless.alpn;
            let mut output = format!(
                "vless, {}, {}, password={}, tls={}",
                node.hostname, node.port, vless.uuid, vless.tls
            );
            if let Some(peer) = &vless.servername {
                output.push_str(&format!(", peer={peer}"));
            }
            if vless.network.as_deref() == Some("ws") {
                output.push_str(&format!(
                    ", obfs=websocket, obfs-uri={}",
                    vless.ws_path.as_deref().unwrap_or("/")
                ));
                if let Some(host) = vless.ws_headers.as_ref().and_then(|headers| {
                    headers
                        .iter()
                        .find(|(name, _)| name.eq_ignore_ascii_case("host"))
                        .map(|(_, value)| value)
                }) {
                    output.push_str(&format!(", obfs-host={host}"));
                }
            }
            output
        }
        ProxyType::Trojan => {
            if !matches!(
                node.transfer_protocol.as_deref().unwrap_or("tcp"),
                "" | "tcp"
            ) {
                return Err(fail());
            }
            format!(
                "trojan, {}, {}, password={}",
                node.hostname, node.port, password
            )
        }
        ProxyType::Hysteria2 => {
            if node.ports.is_some()
                || node.hop_interval > 0
                || node
                    .obfs
                    .as_deref()
                    .is_some_and(|kind| kind != "salamander" && !kind.is_empty())
            {
                return Err(fail());
            }
            let auth = if password.is_empty() {
                node.auth.as_deref().unwrap_or("")
            } else {
                password
            };
            let mut output = format!("hysteria2, {}, {}, auth={auth}", node.hostname, node.port);
            if let Some(obfs) = &node.obfs_param {
                output.push_str(&format!(", obfsParam={obfs}"));
            }
            output
        }
        ProxyType::HTTP | ProxyType::HTTPS | ProxyType::Socks5 => {
            let kind = match node.proxy_type {
                ProxyType::HTTPS => "https",
                ProxyType::Socks5 => "socks5",
                _ => "http",
            };
            format!(
                "{kind}, {}, {}, {}, {}",
                node.hostname,
                node.port,
                node.username.as_deref().unwrap_or(""),
                password
            )
        }
        ProxyType::Snell => {
            let mut output = format!(
                "snell, {}, {}, password={password}",
                node.hostname, node.port
            );
            if node.snell_version > 0 {
                output.push_str(&format!(", version={}", node.snell_version));
            }
            if let Some(obfs) = &node.obfs {
                output.push_str(&format!(", obfs={obfs}"));
            }
            if let Some(host) = &node.host {
                output.push_str(&format!(", obfs-host={host}"));
            }
            output
        }
        ProxyType::WireGuard => {
            if node.pre_shared_key.is_some()
                || node.self_ipv6.is_some()
                || node.client_id.is_some()
                || !node.dns_servers.is_empty()
                || node.allowed_ips != "0.0.0.0/0, ::/0"
            {
                return Err(fail());
            }
            let mut output = format!(
                "wireguard, {}, {}, privateKey={}, publicKey={}, ip={}",
                node.hostname,
                node.port,
                node.private_key.as_deref().ok_or_else(fail)?,
                node.public_key.as_deref().ok_or_else(fail)?,
                node.self_ip.as_deref().ok_or_else(fail)?
            );
            if node.mtu > 0 {
                output.push_str(&format!(", mtu={}", node.mtu));
            }
            if node.keep_alive > 0 {
                output.push_str(&format!(", keepalive={}", node.keep_alive));
            }
            output
        }
        _ => return Err(fail()),
    };
    if let Some(peer) = node
        .sni
        .as_deref()
        .or(node.server_name.as_deref())
        .or(node.host.as_deref())
    {
        if !peer.is_empty() {
            value.push_str(&format!(", peer={peer}"));
        }
    }
    if let Some(insecure) = insecure {
        value.push_str(&format!(", allowInsecure={}", u8::from(insecure)));
    }
    if let Some(udp) = udp {
        value.push_str(&format!(", udp={}", u8::from(udp)));
    }
    if !alpn.is_empty() {
        let mut alpn: Vec<&str> = alpn.iter().map(String::as_str).collect();
        alpn.sort_unstable();
        value.push_str(&format!(", alpn={}", alpn.join("|")));
    }
    if let Some(tfo) = node.tcp_fast_open.define(ext.tfo) {
        value.push_str(&format!(", tfo={}", u8::from(tfo)));
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::proxy_node::{combined::CombinedProxy, vless::VlessProxy};

    #[tokio::test]
    async fn intentional_fragments_and_node_lists_work_without_a_base() {
        let node = Proxy {
            proxy_type: ProxyType::Shadowsocks,
            remark: "test".into(),
            hostname: "node.example".into(),
            port: 443,
            encrypt_method: Some("aes-128-gcm".into()),
            password: Some("test-password".into()),
            ..Default::default()
        };
        let mut rule = RulesetContent::new("", "DIRECT");
        rule.set_rule_content("[]FINAL");
        let mut extra = ExtraSettings {
            enable_rule_generator: true,
            overwrite_original_rules: true,
            ..Default::default()
        };
        let output = proxy_to_shadowrocket(
            &mut vec![node.clone()],
            "",
            &mut vec![rule],
            &Vec::new(),
            &mut extra,
        )
        .await
        .unwrap();
        assert!(
            output.contains("[Proxy]") && output.contains("FINAL,DIRECT"),
            "{output}"
        );
        assert!(!output.contains("[General]"));
        extra.nodelist = true;
        let list = proxy_to_shadowrocket(
            &mut vec![node],
            "",
            &mut Vec::new(),
            &Vec::new(),
            &mut extra,
        )
        .await
        .unwrap();
        assert!(list.contains("test = ss, node.example"));
        assert!(!list.contains("[Proxy]"));
    }

    #[test]
    fn native_vless_preserves_tls_settings_and_rejects_unmapped_security() {
        let vless = VlessProxy {
            uuid: "11111111-1111-1111-1111-111111111111".into(),
            tls: true,
            skip_cert_verify: Some(true),
            servername: Some("tls.example".into()),
            alpn: ["h2".into()].into_iter().collect(),
            ..Default::default()
        };
        let mut node = Proxy {
            proxy_type: ProxyType::Vless,
            combined_proxy: Some(CombinedProxy::Vless(vless.clone())),
            hostname: "node.example".into(),
            port: 443,
            ..Default::default()
        };
        let output = shadowrocket_node(&node, &ExtraSettings::default()).unwrap();
        for expected in ["tls=true", "peer=tls.example", "allowInsecure=1", "alpn=h2"] {
            assert!(output.contains(expected), "{output}");
        }
        node.combined_proxy = Some(CombinedProxy::Vless(VlessProxy {
            reality_public_key: Some("unsupported-reality-key".into()),
            ..vless
        }));
        assert!(shadowrocket_node(&node, &ExtraSettings::default())
            .unwrap_err()
            .contains("refusing to omit"));
    }

    #[test]
    fn native_hysteria_preserves_auth_and_obfuscation_but_rejects_port_hopping() {
        let mut node = Proxy {
            proxy_type: ProxyType::Hysteria2,
            hostname: "node.example".into(),
            port: 443,
            password: Some("test-auth".into()),
            obfs: Some("salamander".into()),
            obfs_param: Some("test-obfs".into()),
            sni: Some("tls.example".into()),
            ..Default::default()
        };
        let output = shadowrocket_node(&node, &ExtraSettings::default()).unwrap();
        for expected in [
            "hysteria2, node.example",
            "auth=test-auth",
            "obfsParam=test-obfs",
            "peer=tls.example",
        ] {
            assert!(output.contains(expected), "{output}");
        }
        node.ports = Some("443,8443".into());
        assert!(shadowrocket_node(&node, &ExtraSettings::default()).is_err());
    }
}
