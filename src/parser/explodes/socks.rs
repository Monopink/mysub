use crate::models::{Proxy, SOCKS_DEFAULT_GROUP};
use crate::utils::url::url_decode;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::collections::HashMap;
use url::Url;

/// Parse a SOCKS link into a Proxy object
pub fn explode_socks(link: &str, node: &mut Proxy) -> bool {
    if link.starts_with("socks5://") || link.starts_with("socks5h://") {
        return parse_standard_socks5(link, node);
    }

    // Check if it's a v2rayN style socks link
    if link.starts_with("socks://") {
        return parse_v2rayn_socks(link, node);
    }
    // Check if it's a Telegram style socks link
    else if link.starts_with("https://t.me/socks") || link.starts_with("tg://socks") {
        return parse_telegram_socks(link, node);
    }

    false
}

fn parse_standard_socks5(link: &str, node: &mut Proxy) -> bool {
    let Some(proxy) = parse_standard_socks5_uri(link) else {
        return false;
    };
    *node = proxy;
    true
}

fn parse_standard_socks5_uri(link: &str) -> Option<Proxy> {
    let url = Url::parse(link).ok()?;
    if !matches!(url.scheme(), "socks5" | "socks5h")
        || (!url.path().is_empty() && url.path() != "/")
        || url.query().is_some()
    {
        return None;
    }

    let server = url.host_str()?;
    let server = server
        .strip_prefix('[')
        .and_then(|host| host.strip_suffix(']'))
        .unwrap_or(server);
    let port = url.port()?;
    if server.is_empty() || port == 0 {
        return None;
    }

    let username = crate::utils::url::url_decode(url.username());
    let password = url
        .password()
        .map(crate::utils::url::url_decode)
        .unwrap_or_default();
    let remark = url
        .fragment()
        .map(crate::utils::url::url_decode)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| format!("{server} ({port})"));

    Some(Proxy::socks_construct(
        SOCKS_DEFAULT_GROUP,
        &remark,
        server,
        port,
        &username,
        &password,
        None,
        None,
        None,
        "",
    ))
}

/// Parse a v2rayN style socks link
/// Format: socks://<Base64-encoded user-info>@server:port#remarks
fn parse_v2rayn_socks(link: &str, node: &mut Proxy) -> bool {
    let Some((server, port, username, password, mut remark)) = parse_socks_uri(link) else {
        return false;
    };
    if remark.is_empty() {
        remark = format!("{server} ({port})");
    }
    *node = Proxy::socks_construct(
        SOCKS_DEFAULT_GROUP,
        &remark,
        &server,
        port,
        &username,
        &password,
        None,
        None,
        None,
        "",
    );

    true
}

fn parse_socks_uri(link: &str) -> Option<(String, u16, String, String, String)> {
    let body = link.strip_prefix("socks://")?;
    let (authority, encoded_remark) = body.split_once('#').unwrap_or((body, ""));
    let remark = url_decode(encoded_remark);
    let (encoded_credentials, address) = match authority.split_once('@') {
        Some((credentials, address)) => (Some(credentials), address),
        None => (None, authority),
    };
    if address.contains('@') {
        return None;
    }

    let (username, secret) = match encoded_credentials {
        Some(encoded) => {
            let decoded = STANDARD.decode(encoded).ok()?;
            let decoded = String::from_utf8(decoded).ok()?;
            let (username, secret) = decoded.split_once(':')?;
            if username.is_empty() || secret.is_empty() {
                return None;
            }
            (username.to_string(), secret.to_string())
        }
        None => (String::new(), String::new()),
    };

    let (server, port) = parse_socks_address(address)?;
    Some((server, port, username, secret, remark))
}

fn parse_socks_address(address: &str) -> Option<(String, u16)> {
    let url = Url::parse(&format!("socks://{address}")).ok()?;
    if (!url.path().is_empty() && url.path() != "/")
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    let host = url.host_str()?.to_string();
    let port = url.port()?;
    if host.is_empty() || port == 0 {
        return None;
    }
    Some((host, port))
}

/// Parse a Telegram style socks link
/// Format: tg://socks?server=x&port=x&user=x&pass=x&remarks=x&group=x
/// or https://t.me/socks?server=x&port=x&user=x&pass=x&remarks=x&group=x
fn parse_telegram_socks(link: &str, node: &mut Proxy) -> bool {
    // Try to parse as URL
    let url = match Url::parse(link) {
        Ok(url) => url,
        Err(_) => return false,
    };

    // Extract query parameters
    let query_pairs: HashMap<String, String> = url
        .query_pairs()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();

    // Get required parameters
    let server = match query_pairs.get("server") {
        Some(s) => s,
        None => return false,
    };

    let port_str = match query_pairs.get("port") {
        Some(p) => p,
        None => return false,
    };

    let port = match port_str.parse::<u16>() {
        Ok(p) => p,
        Err(_) => return false,
    };

    if port == 0 {
        return false;
    }

    // Get optional parameters
    let username = query_pairs.get("user").map_or("", |s| s);
    let password = query_pairs.get("pass").map_or("", |s| s);

    let group = query_pairs.get("group").map_or(SOCKS_DEFAULT_GROUP, |s| s);

    let remarks = if let Some(r) = query_pairs.get("remarks") {
        if !r.is_empty() {
            r.as_str()
        } else {
            &format!("{} ({})", server, port)
        }
    } else {
        &format!("{} ({})", server, port)
    };

    // Create the proxy object
    *node = Proxy::socks_construct(
        group, remarks, server, port, username, password, None, None, None, "",
    );

    true
}

#[cfg(test)]
mod tests {
    use super::explode_socks;
    use crate::models::Proxy;
    use base64::{engine::general_purpose::STANDARD, Engine as _};

    #[test]
    fn parses_base64_encoded_credentials() {
        let credentials = STANDARD.encode("username:secret");
        let link = format!("socks://{credentials}@win.example:39054#Thailand-1");
        let mut proxy = Proxy::default();

        assert!(explode_socks(&link, &mut proxy));
    }

    #[test]
    fn parses_unauthenticated_node() {
        let mut proxy = Proxy::default();

        assert!(explode_socks(
            "socks://win.example:39054#Thailand-1",
            &mut proxy
        ));
    }

    #[test]
    fn rejects_invalid_credentials_and_extra_at_signs() {
        let credentials = STANDARD.encode("username:secret");
        let mut proxy = Proxy::default();

        assert!(!explode_socks(
            "socks://not-encoded@win.example:39054#Thailand-1",
            &mut proxy
        ));
        assert!(!explode_socks(
            &format!("socks://{credentials}@extra@win.example:39054#Thailand-1"),
            &mut proxy
        ));
    }
}
