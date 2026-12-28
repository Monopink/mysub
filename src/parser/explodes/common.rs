use crate::utils::base64::url_safe_base64_decode;
use crate::Proxy;

/// Parse exactly one proxy URI using local parsers only.
///
/// HTTP(S) subscription URLs are intentionally handled as proxy authorities
/// here and never passed to the subscription-fetch parser.
pub fn parse_single_node(input: &str) -> Option<Proxy> {
    let link = input.trim();
    if link.is_empty() || link.lines().count() != 1 {
        return None;
    }

    if link.starts_with("http://") || link.starts_with("https://") {
        let mut node = Proxy::default();
        if link.starts_with("https://t.me/socks?") {
            return super::socks::explode_socks(link, &mut node).then_some(node);
        }
        if super::http::explode_http(link, &mut node) {
            return Some(node);
        }
        return super::http::parse_http_authority(link);
    }

    let mut node = Proxy::default();
    super::common::explode(link, &mut node).then_some(node)
}

/// Explode a proxy link into a Proxy object
///
/// This function detects the type of proxy link and calls the appropriate
/// parser
pub fn explode(link: &str, node: &mut Proxy) -> bool {
    // Trim the link
    let link = link.trim();

    // Check for empty link
    if link.is_empty() {
        return false;
    }

    // Detect link type and call appropriate parser
    if link.starts_with("vmess://") {
        // Try new VMess parser first
        if super::vmess::explode_std_vmess_new(link, node) {
            return true;
        }

        // Try standard VMess parser first
        if super::vmess::explode_vmess(link, node) {
            return true;
        }

        // Try alternative VMess formats if standard parser fails
        if super::vmess::explode_std_vmess(link, node) {
            return true;
        }

        if super::vmess::explode_shadowrocket(link, node) {
            return true;
        }

        if super::vmess::explode_kitsunebi(link, node) {
            return true;
        }

        return false;
    } else if link.starts_with("ss://") {
        super::ss::explode_ss(link, node)
    } else if link.starts_with("ssr://") {
        // super::ssr::explode_ssr(link, node)
        false
    } else if link.starts_with("socks://")
        || link.starts_with("socks5://")
        || link.starts_with("socks5h://")
        || link.starts_with("https://t.me/socks")
        || link.starts_with("tg://socks")
    {
        super::socks::explode_socks(link, node)
    } else if link.starts_with("http://") || link.starts_with("https://") {
        if let Some(parsed) = parse_single_node(link) {
            *node = parsed;
            return true;
        }

        // If that fails, try HTTP subscription format
        super::httpsub::explode_http_sub(link, node)
    } else if link.starts_with("trojan://") {
        super::trojan::explode_trojan(link, node)
    } else if link.starts_with("snell://") {
        super::snell::explode_snell(link, node)
    } else if link.starts_with("wg://") || link.starts_with("wireguard://") {
        super::wireguard::explode_wireguard(link, node)
    } else if link.starts_with("hysteria://") {
        super::hysteria::explode_hysteria(link, node)
    } else if link.starts_with("hysteria2://") || link.starts_with("hy2://") {
        super::hysteria2::explode_hysteria2(link, node)
    } else if link.starts_with("vmess+") {
        false
        // super::vmess::explode_std_vmess(link, node)
    } else if link.starts_with("vless://") {
        super::vless::explode_vless(link, node)
    } else {
        false
    }
}

/// Explode a subscription content into a vector of Proxy objects
///
/// This function parses a subscription content (which may contain multiple
/// proxy links) and returns a vector of Proxy objects
pub fn explode_sub(sub: &str, nodes: &mut Vec<Proxy>) -> bool {
    // Trim the subscription content
    let sub = sub.trim();

    // Check for empty subscription
    if sub.is_empty() {
        return false;
    }

    let mut processed = false;

    // Try to parse as SSD configuration
    if sub.starts_with("ssd://") {
        if super::ss::explode_ssd(sub, nodes) {
            processed = true;
        }
    }

    // Try to parse as Clash configuration
    if !processed
        && (sub.contains("\"Proxy\":")
            || sub.contains("\"proxies\":")
            || sub.contains("Proxy:")
            || sub.contains("proxies:"))
    {
        if super::explode_clash::explode_clash(sub, nodes) {
            processed = true;
        }
    }

    // Try to parse as Surge configuration
    if !processed && super::surge::explode_surge(sub, nodes) {
        processed = true;
    }

    // If no specific format was detected, try as a normal subscription
    if !processed {
        // Try to decode as base64
        let decoded = url_safe_base64_decode(sub);

        // Check if it's a Surge format after decoding
        if decoded.contains("vmess=")
            || decoded.contains("shadowsocks=")
            || decoded.contains("http=")
            || decoded.contains("trojan=")
        {
            if super::surge::explode_surge(&decoded, nodes) {
                return true;
            }
        }

        // Split by newlines or spaces depending on content
        let delimiter = if decoded.contains('\n') {
            '\n'
        } else if decoded.contains('\r') {
            '\r'
        } else {
            ' '
        };

        let lines: Vec<&str> = decoded.split(delimiter).collect();

        log::info!("Found {} lines in explode_sub process", lines.len());

        for line in lines {
            let line = line.trim().trim_end_matches('\r');
            if line.is_empty() {
                continue;
            }

            let mut node = Proxy::default();
            if explode(line, &mut node) {
                nodes.push(node);
            }
        }
    }

    !nodes.is_empty()
}

/// Explodes a configuration file content into a vector of Proxy objects
///
/// Attempts to detect and parse various configuration formats like
/// Clash, SSD, Surge, Quantumult, etc., and converts them to Proxy objects.
///
/// # Arguments
/// * `content` - The configuration content as a string
/// * `nodes` - Vector to store the parsed Proxy objects
///
/// # Returns
/// Number of nodes successfully parsed, or 0 if parsing failed
pub fn explode_conf_content(content: &str, nodes: &mut Vec<Proxy>) -> i32 {
    parse_subscription_content(content, nodes).unwrap_or_default() as i32
}

pub(crate) fn parse_subscription_content(content: &str, nodes: &mut Vec<Proxy>) -> Option<usize> {
    let content = content.trim().trim_start_matches('\u{feff}').trim_start();

    if content.is_empty() {
        return Some(0);
    }

    let orig_size = nodes.len();
    if super::quanx::explode_quanx(content, nodes) {
        return Some(nodes.len() - orig_size);
    }

    let mut parsed = false;

    // Try to parse as JSON
    if content.starts_with('{') {
        // Try to parse as V2Ray configuration
        if super::vmess::explode_vmess_conf(content, nodes) {
            parsed = true;
        }
        // Try Netch configuration
        else if content.contains("\"server\"") && content.contains("\"port\"") {
            if super::netch::explode_netch_conf(content, nodes) {
                parsed = true;
            }
        }
    }
    // Try to parse as YAML/Clash
    else if content.contains("proxies:") || content.contains("Proxy:") {
        if let Ok(mut parsed_nodes) = crate::parser::yaml::clash::parse_clash_yaml(content) {
            let count = parsed_nodes.len();
            nodes.append(&mut parsed_nodes);
            return Some(count);
        }
    }
    // Try to parse as SSD
    else if content.starts_with("ssd://") {
        if super::ss::explode_ssd(content, nodes) {
            parsed = true;
        }
    }
    // Try to parse as SSTap configuration
    else if content.contains("\"servers\":") || content.contains("\"configs\":") {
        if super::sstap::explode_sstap(content, nodes) {
            parsed = true;
        }
    }
    // Try to parse as Surge configuration
    else if content.contains("[Proxy]") {
        if super::surge::explode_surge(content, nodes) {
            parsed = true;
        }
    }
    // Try to parse as Quantumult configuration
    else if content.contains(" = vmess")
        || content.contains(" = shadowsocks")
        || content.contains(" = shadowsocksr")
        || content.contains(" = http")
        || content.contains(" = trojan")
    {
        if super::quan::explode_quan(content, nodes) {
            parsed = true;
        }
    }

    // If no specific format was detected, try as a simple subscription
    if !parsed && explode_sub(content, nodes) {
        parsed = true;
    }

    parsed.then(|| nodes.len() - orig_size)
}

#[cfg(test)]
mod single_node_tests {
    use super::parse_single_node;
    use crate::models::ProxyType;

    #[test]
    fn parses_http_and_https_authorities_with_credentials_and_unicode_remarks() {
        let http = parse_single_node("http://user:p%40ss@proxy.example:8080#东京").unwrap();
        assert_eq!(http.proxy_type, ProxyType::HTTP);
        assert_eq!(http.hostname, "proxy.example");
        assert_eq!(http.port, 8080);
        assert_eq!(http.username.as_deref(), Some("user"));
        assert_eq!(http.password.as_deref(), Some("p@ss"));
        assert_eq!(http.remark, "东京");

        let https = parse_single_node("https://proxy.example").unwrap();
        assert_eq!(https.proxy_type, ProxyType::HTTPS);
        assert_eq!(https.port, 443);
        assert!(https.tls_secure);
    }

    #[test]
    fn parses_socks5_credentials_and_ipv6() {
        let socks = parse_single_node("socks5://u%40ser:p%3Ass@[2001:db8::1]:1080#東京").unwrap();
        assert_eq!(socks.proxy_type, ProxyType::Socks5);
        assert_eq!(socks.hostname, "2001:db8::1");
        assert_eq!(socks.port, 1080);
        assert_eq!(socks.username.as_deref(), Some("u@ser"));
        assert_eq!(socks.password.as_deref(), Some("p:ss"));
        assert_eq!(socks.remark, "東京");
    }

    #[test]
    fn rejects_invalid_or_multi_line_single_node_input() {
        for input in [
            "",
            "http://proxy.example:0",
            "http://proxy.example:not-a-port",
            "socks5://proxy.example",
            "socks5://proxy.example:70000",
            "http://proxy.example:8080\nsocks5://proxy.example:1080",
        ] {
            assert!(parse_single_node(input).is_none(), "accepted {input:?}");
        }
    }

    #[test]
    fn preserves_existing_local_link_parsers() {
        let socks = parse_single_node("socks://dXNlcjpwYXNz@proxy.example:1080#Legacy").unwrap();
        assert_eq!(socks.proxy_type, ProxyType::Socks5);
        assert_eq!(socks.username.as_deref(), Some("user"));

        let trojan = parse_single_node("trojan://secret@proxy.example:443#Node").unwrap();
        assert_eq!(trojan.proxy_type, ProxyType::Trojan);
        assert_eq!(trojan.hostname, "proxy.example");
    }

    #[test]
    fn retains_the_legacy_http_wrapper_format() {
        let http = parse_single_node(
            "http://legacy.invalid/?server=proxy.example&port=8081&user=user&pass=secret&remarks=Legacy",
        )
        .unwrap();
        assert_eq!(http.proxy_type, ProxyType::HTTP);
        assert_eq!(http.hostname, "proxy.example");
        assert_eq!(http.port, 8081);
        assert_eq!(http.remark, "Legacy");
    }
}
