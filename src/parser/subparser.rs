use crate::models::Proxy;
use crate::parser::explodes::*;
use crate::parser::infoparser::{get_sub_info_from_nodes, get_sub_info_from_ssd};
use crate::parser::parse_settings::ParseSettings;
use crate::resources::{load_text, parse_location, resource_exists, ResourceLoadOptions};
use crate::utils::http::get_sub_info_from_header;
use crate::utils::matcher::NodeSelector;
use crate::utils::network::is_link;
use crate::utils::url::url_decode;
use crate::utils::web_get_async;

/// Equivalent to ConfType enum in C++
#[derive(Debug, PartialEq, Eq)]
pub enum ConfType {
    SOCKS,
    HTTP,
    SUB,
    Embedded,
    Netch,
    Local,
    Unknown,
}

#[derive(Debug, thiserror::Error)]
pub enum SourceParseError {
    #[error("unsupported script source")]
    ScriptUnsupported,
    #[error("source request failed")]
    FetchFailed,
    #[error("source returned HTTP {0}")]
    HttpStatus(u16),
    #[error("source contains no proxy nodes")]
    InvalidSubscription,
    #[error("source response is empty")]
    EmptySubscription,
    #[error("local source access is not authorized")]
    LocalUnauthorized,
    #[error("local source is unavailable")]
    LocalUnavailable,
    #[error("local source is not a valid configuration")]
    InvalidLocal,
    #[error("embedded source is unavailable")]
    EmbeddedUnavailable,
    #[error("embedded source is not a valid configuration")]
    InvalidEmbedded,
    #[error("source link has an unsupported format")]
    InvalidLink,
}

/// Transform of C++ addNodes function
/// Adds nodes from a link to the provided vector
///
/// # Arguments
/// * `link` - Link to parse for proxies
/// * `all_nodes` - Vector to add nodes to
/// * `group_id` - Group ID to assign to nodes
/// * `parse_settings` - Settings for parsing
///
/// # Returns
/// * `Ok(())` on success
/// * `Err(SourceParseError)` with a safe reason on failure
pub async fn add_nodes(
    mut link: String,
    all_nodes: &mut Vec<Proxy>,
    group_id: i32,
    parse_settings: &mut ParseSettings,
) -> Result<(), SourceParseError> {
    // Extract references to settings for easier access
    let proxy = &parse_settings.proxy;
    let exclude_remarks = parse_settings.exclude_remarks.as_ref();
    let include_remarks = parse_settings.include_remarks.as_ref();
    let stream_rules = parse_settings.stream_rules.as_ref();
    let time_rules = parse_settings.time_rules.as_ref();
    let request_header = parse_settings.request_header.as_ref();
    let authorized = parse_settings.authorized;

    // Variables to store data during processing
    let mut nodes: Vec<Proxy> = Vec::new();
    let mut node = Proxy::default();
    let mut custom_group = String::new();

    // Clean up the link string - remove quotes
    link = link.replace("\"", "");

    // Handle JavaScript scripts (Not implementing JS support here)
    #[cfg(feature = "js-runtime")]
    if authorized && link.starts_with("script:") {
        // Script processing would go here
        return Err(SourceParseError::ScriptUnsupported);
    }

    // Handle tag: prefix for custom group
    if link.starts_with("tag:") {
        if let Some(pos) = link.find(',') {
            custom_group = link[4..pos].to_string();
            link = link[pos + 1..].to_string();
        }
    }

    // Handle null node
    if link == "nullnode" {
        let mut null_node = Proxy::default();
        null_node.group_id = 0;
        all_nodes.push(null_node);
        return Ok(());
    }

    // Determine link type
    let link_type = if link.starts_with("https://t.me/socks") || link.starts_with("tg://socks") {
        ConfType::SOCKS
    } else if link.starts_with("https://t.me/http") || link.starts_with("tg://http") {
        ConfType::HTTP
    } else if is_link(&link) || link.starts_with("surge:///install-config") {
        ConfType::SUB
    } else if link.starts_with("Netch://") {
        ConfType::Netch
    } else {
        match parse_location(&link) {
            Ok(crate::resources::ResourceLocation::Url(_)) => ConfType::SUB,
            Ok(crate::resources::ResourceLocation::Embedded(_)) => ConfType::Embedded,
            Ok(crate::resources::ResourceLocation::LocalPath(_)) => {
                if resource_exists(&link, None).await {
                    ConfType::Local
                } else {
                    ConfType::Unknown
                }
            }
            Err(_) => ConfType::Unknown,
        }
    };

    match link_type {
        ConfType::SUB => {
            // Handle subscription links
            if link.starts_with("surge:///install-config") {
                // Extract URL from Surge config link
                if let Some(url_arg) = get_url_arg(&link, "url") {
                    link = url_decode(&url_arg);
                }
            }

            // Download subscription content
            let response = web_get_async(&link, proxy, request_header)
                .await
                .map_err(|_| SourceParseError::FetchFailed)?;

            let sub_content = response.body;
            let headers = response.headers;

            if !(200..300).contains(&response.status) {
                return Err(SourceParseError::HttpStatus(response.status));
            }

            if !sub_content.is_empty() {
                let result = parse_subscription_content(&sub_content, &mut nodes);
                if result == Some(0) && parse_settings.allow_empty_subscription {
                    return Ok(());
                }
                if result.is_some_and(|count| count > 0) {
                    // Get subscription info
                    if sub_content.starts_with("ssd://") {
                        // Extract info from SSD subscription
                        if let Some(info) = get_sub_info_from_ssd(&sub_content) {
                            parse_settings.sub_info = Some(info);
                        }
                    } else {
                        // Try to get info from header first
                        let header_info = get_sub_info_from_header(&headers);
                        if !header_info.is_empty() {
                            parse_settings.sub_info = Some(header_info);
                        } else {
                            // If no header info, try from nodes
                            if let (Some(stream_rules_unwrapped), Some(time_rules_unwrapped)) =
                                (stream_rules, time_rules)
                            {
                                if let Some(info) = get_sub_info_from_nodes(
                                    &nodes,
                                    stream_rules_unwrapped,
                                    time_rules_unwrapped,
                                ) {
                                    parse_settings.sub_info = Some(info);
                                }
                            }
                        }
                    }

                    // Filter nodes and set group info
                    filter_nodes(&mut nodes, exclude_remarks, include_remarks, group_id);

                    // Set group_id and custom_group for all nodes
                    for node in &mut nodes {
                        node.group_id = group_id;
                        if !custom_group.is_empty() {
                            node.group = custom_group.clone();
                        }
                    }

                    // Add nodes to result vector
                    all_nodes.append(&mut nodes);
                    Ok(())
                } else {
                    Err(SourceParseError::InvalidSubscription)
                }
            } else if parse_settings.allow_empty_subscription {
                Ok(())
            } else {
                Err(SourceParseError::EmptySubscription)
            }
        }
        ConfType::Local => {
            if !authorized {
                return Err(SourceParseError::LocalUnauthorized);
            }

            // Read and parse local file
            let content = match explode_conf(&link).await {
                Ok(content) => content,
                Err(_) => return Err(SourceParseError::LocalUnavailable),
            };
            let result = explode_conf_content(&content, &mut nodes);
            if result > 0 {
                // The rest is similar to SUB case
                // Get subscription info
                if link.starts_with("ssd://") {
                    // Extract info from SSD subscription
                    if let Some(info) = get_sub_info_from_ssd(&link) {
                        parse_settings.sub_info = Some(info);
                    }
                } else {
                    // Try to get info from nodes
                    if let (Some(stream_rules_unwrapped), Some(time_rules_unwrapped)) =
                        (stream_rules, time_rules)
                    {
                        if let Some(info) = get_sub_info_from_nodes(
                            &nodes,
                            stream_rules_unwrapped,
                            time_rules_unwrapped,
                        ) {
                            parse_settings.sub_info = Some(info);
                        }
                    }
                }

                filter_nodes(&mut nodes, exclude_remarks, include_remarks, group_id);

                // Set group_id and custom_group for all nodes
                for node in &mut nodes {
                    node.group_id = group_id;
                    if !custom_group.is_empty() {
                        node.group = custom_group.clone();
                    }
                }

                all_nodes.append(&mut nodes);
                Ok(())
            } else {
                Err(SourceParseError::InvalidLocal)
            }
        }
        ConfType::Embedded => {
            let result = explode_conf(&link).await.map(|content| {
                let mut extracted = Vec::new();
                let parse_count = explode_conf_content(&content, &mut extracted);
                (parse_count, extracted)
            });

            let (parse_count, mut parsed_nodes) = match result {
                Ok((count, parsed_nodes)) => (count, parsed_nodes),
                Err(_) => return Err(SourceParseError::EmbeddedUnavailable),
            };

            if parse_count <= 0 {
                return Err(SourceParseError::InvalidEmbedded);
            }

            if let (Some(stream_rules_unwrapped), Some(time_rules_unwrapped)) =
                (stream_rules, time_rules)
            {
                if let Some(info) =
                    get_sub_info_from_nodes(&parsed_nodes, stream_rules_unwrapped, time_rules_unwrapped)
                {
                    parse_settings.sub_info = Some(info);
                }
            }

            filter_nodes(
                &mut parsed_nodes,
                exclude_remarks,
                include_remarks,
                group_id,
            );

            for node in &mut parsed_nodes {
                node.group_id = group_id;
                if !custom_group.is_empty() {
                    node.group = custom_group.clone();
                }
            }

            all_nodes.append(&mut parsed_nodes);
            Ok(())
        }
        _ => {
            // Handle direct link to a single proxy
            if explode(&link, &mut node) {
                if node.proxy_type == crate::models::ProxyType::Unknown {
                    return Err(SourceParseError::InvalidLink);
                }
                node.group_id = group_id;
                if !custom_group.is_empty() {
                    node.group = custom_group;
                }
                all_nodes.push(node);
                Ok(())
            } else {
                Err(SourceParseError::InvalidLink)
            }
        }
    }
}

/// Extracts a specific argument from a URL
fn get_url_arg(url: &str, arg_name: &str) -> Option<String> {
    if let Some(query_start) = url.find('?') {
        let query = &url[query_start + 1..];
        for pair in query.split('&') {
            let parts: Vec<&str> = pair.split('=').collect();
            if parts.len() == 2 && parts[0] == arg_name {
                return Some(parts[1].to_string());
            }
        }
    }
    None
}

/// Parses a configuration file into a vector of Proxy objects
/// Returns the number of proxies parsed
async fn explode_conf(path: &str) -> Result<String, String> {
    let options = ResourceLoadOptions {
        proxy: None,
        scope_base_path: None,
    };
    load_text(path, &options)
        .await
        .map_err(|e| format!("failed to load {}: {}", path, e))
}

/// Filters nodes based on include/exclude rules
fn filter_nodes(
    nodes: &mut Vec<Proxy>,
    exclude_remarks: Option<&Vec<String>>,
    include_remarks: Option<&Vec<String>>,
    group_id: i32,
) {
    let excludes = exclude_remarks
        .into_iter()
        .flatten()
        .map(|pattern| NodeSelector::compile(pattern))
        .collect::<Vec<_>>();
    let includes = include_remarks
        .into_iter()
        .flatten()
        .map(|pattern| NodeSelector::compile(pattern))
        .collect::<Vec<_>>();
    let mut node_index = 0;
    nodes.retain_mut(|node| {
        if excludes.iter().any(|selector| selector.matches_filter(node))
            || (!includes.is_empty() && !includes.iter().any(|selector| selector.matches_filter(node)))
        {
            return false;
        }
        node.id = node_index;
        node.group_id = group_id;
        node_index += 1;
        true
    });
}
