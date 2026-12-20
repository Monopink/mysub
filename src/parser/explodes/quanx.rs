use std::collections::HashMap;

use crate::models::{
    Proxy, ProxyType, HTTP_DEFAULT_GROUP, SOCKS_DEFAULT_GROUP, SSR_DEFAULT_GROUP, SS_DEFAULT_GROUP,
    TROJAN_DEFAULT_GROUP, V2RAY_DEFAULT_GROUP,
};

fn section_name(line: &str) -> Option<&str> {
    line.trim().strip_prefix('[')?.strip_suffix(']')
}

pub(super) fn explode_quanx(content: &str, nodes: &mut Vec<Proxy>) -> bool {
    let has_sections = content.lines().any(|line| section_name(line).is_some());
    let mut recognized = false;
    let mut in_server_local = !has_sections;

    for line in content.lines() {
        if let Some(section) = section_name(line) {
            in_server_local = section.eq_ignore_ascii_case("server_local");
            recognized |= in_server_local || section.eq_ignore_ascii_case("server_remote");
        } else if in_server_local {
            if let Some(node) = parse_node(line) {
                nodes.push(node);
                recognized = true;
            }
        }
    }

    recognized
}

fn parse_node(line: &str) -> Option<Proxy> {
    let (kind, definition) = line.split_once('=')?;
    let mut fields = definition.split(',').map(str::trim);
    let endpoint = fields.next()?;
    let (host, port) = endpoint.rsplit_once(':')?;
    let port = port.parse::<u16>().ok().filter(|port| *port != 0)?;
    if host.is_empty() || host.chars().any(char::is_whitespace) {
        return None;
    }
    let options: HashMap<_, _> = fields
        .filter_map(|field| field.split_once('='))
        .map(|(key, value)| (key.trim(), value.trim()))
        .collect();
    let option = |name| options.get(name).copied().filter(|value| !value.is_empty());
    let flag = |name| option(name).and_then(|value| value.parse::<bool>().ok());
    let tag = option("tag").unwrap_or(endpoint);
    let secret = option("password");
    let method = option("method").unwrap_or_default();
    let obfs = option("obfs").unwrap_or_default();
    let obfs_host = option("obfs-host").unwrap_or_default();
    let obfs_uri = option("obfs-uri").unwrap_or_default();
    let udp = flag("udp-relay");
    let tfo = flag("fast-open");
    let insecure = flag("tls-verification").map(|verify| !verify);
    let tls13 = flag("tls13");
    let websocket = matches!(obfs, "ws" | "wss");
    let over_tls = flag("over-tls");
    let tls = over_tls.unwrap_or(matches!(obfs, "wss" | "over-tls"));
    let tls_host = option("tls-host");

    let node = match kind.trim() {
        "shadowsocks" => {
            if method.is_empty() {
                return None;
            }
            if let Some(protocol) = option("ssr-protocol") {
                Proxy::ssr_construct(
                    SSR_DEFAULT_GROUP,
                    tag,
                    host,
                    port,
                    protocol,
                    method,
                    obfs,
                    secret?,
                    obfs_host,
                    option("ssr-protocol-param").unwrap_or_default(),
                    udp,
                    tfo,
                    insecure,
                    "",
                )
            } else {
                let (plugin, plugin_options) = match obfs {
                    "" => ("", String::new()),
                    "http" | "tls" => ("simple-obfs", format!("obfs={obfs};obfs-host={obfs_host}")),
                    "ws" | "wss" => {
                        let mut plugin_options =
                            format!("mode=websocket;host={obfs_host};path={obfs_uri}");
                        if obfs == "wss" {
                            plugin_options.push_str(";tls");
                        }
                        ("v2ray-plugin", plugin_options)
                    }
                    _ => return None,
                };
                Proxy::ss_construct(
                    SS_DEFAULT_GROUP,
                    tag,
                    host,
                    port,
                    secret?,
                    method,
                    plugin,
                    &plugin_options,
                    udp,
                    tfo,
                    insecure,
                    tls13,
                    "",
                )
            }
        }
        "vmess" if matches!(obfs, "" | "ws" | "wss" | "over-tls") => Proxy::vmess_construct(
            V2RAY_DEFAULT_GROUP,
            tag,
            host,
            port,
            "",
            secret?,
            u16::from(flag("aead") == Some(false)),
            if websocket { "ws" } else { "tcp" },
            method,
            obfs_uri,
            obfs_host,
            "",
            if tls { "tls" } else { "" },
            tls_host.unwrap_or(obfs_host),
            udp,
            tfo,
            insecure,
            tls13,
            "",
        ),
        "trojan" => {
            let mut node = Proxy::trojan_construct(
                TROJAN_DEFAULT_GROUP.into(),
                tag.into(),
                host.into(),
                port,
                secret?.into(),
                websocket.then(|| "ws".into()),
                tls_host.or(option("obfs-host")).map(str::to_owned),
                option("obfs-uri").map(str::to_owned),
                tls_host.map(str::to_owned),
                over_tls.unwrap_or(true),
                udp,
                tfo,
                insecure,
                tls13,
                None,
            );
            node.server_name = tls_host.map(str::to_owned);
            node
        }
        "http" | "socks5" => {
            let (proxy_type, group) = match (kind.trim(), tls) {
                ("socks5", _) => (ProxyType::Socks5, SOCKS_DEFAULT_GROUP),
                (_, true) => (ProxyType::HTTPS, HTTP_DEFAULT_GROUP),
                (_, false) => (ProxyType::HTTP, HTTP_DEFAULT_GROUP),
            };
            let mut node = Proxy::common_construct(
                proxy_type, group, tag, host, port, udp, tfo, insecure, tls13, "",
            );
            node.username = option("username")
                .filter(|value| *value != "none")
                .map(str::to_owned);
            node.password = secret.filter(|value| *value != "none").map(str::to_owned);
            node.tls_secure = tls;
            node.host = tls_host.map(str::to_owned);
            node.server_name = node.host.clone();
            node
        }
        _ => return None,
    };

    Some(node)
}
