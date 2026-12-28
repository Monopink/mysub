{% import "embedded://base/policy/render.tpl" as policy %}
{% set native_policy_keys = [
    "global", "overseas", "domestic", "block", "ai",
    "tiktok_shop", "tiktok", "telegram", "social", "google", "crypto_exchanges",
    "spotify", "youtube", "onedrive", "microsoft", "icloud_private_relay",
    "apple", "paypal", "taiwan", "provider_restricted_sites", "ip_attribution",
    "carrier_login", "bilibili", "maoxiong_emby", "secondary_emby", "apple_media",
    "apple_proxy", "main_auto", "hk_auto", "ea_auto", "jp_auto", "sg_auto",
    "tw_auto", "us_auto", "traffic_auto", "special_auto", "backup_auto",
    "main_fallback", "hk_fallback", "ea_fallback", "jp_fallback", "tw_fallback",
    "sg_fallback", "us_fallback", "traffic_fallback", "special_fallback",
    "backup_fallback", "main_balance", "ea_balance", "traffic_balance",
    "special_balance", "backup_balance", "us_region", "hk_region", "tw_region",
    "jp_region", "sg_region"
] %}
[custom]
{% for key in native_policy_keys %}
reserve_node_name={{ policy.name(key) }}
{% endfor %}
{% if source_selection_enabled | default(false) %}
{% include "embedded://base/config/source-selection.tpl" %}
require_proxy_group={{ policy.name("global") }}
reserve_node_name=proxy
{% endif %}
enable_rule_generator=false
quanx_rule_base={{ quanx_rule_base }}
quanx_node_delivery=remote
{% if quanx_partitioned | default(false) %}
quanx_resource=primary`!!POOL=^primary$
quanx_resource=backup`!!POOL=^backup$
quanx_resource=individual`!!POOL=^individual$
quanx_resource=media`!!POOL=^media$&&!!SOURCE_TAG=^maoxiong$
quanx_resource=media-other`!!POOL=^media$&&!!NOT_SOURCE_TAG=^maoxiong$
quanx_resource=unassigned`!!POOL=^unassigned$
{% endif %}
{% for key in excluded_native_policies %}
exclude_proxy_group={{ policy.name(key) }}
{% endfor %}
add_emoji=false
remove_old_emoji=false
