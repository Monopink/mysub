{% set primary = ["main_fallback", "main_auto", "main_balance", "ea_fallback", "ea_auto", "ea_balance", "hk_fallback", "hk_auto",
    "jp_fallback", "jp_auto", "tw_fallback", "tw_auto", "sg_fallback", "sg_auto", "us_fallback", "us_auto", "manual"] %}
{% set reserve = ["traffic_fallback", "traffic_auto", "traffic_balance", "special_fallback", "special_auto", "special_balance",
    "backup_fallback", "backup_auto", "backup_balance"] %}
{% set bulk = ["traffic_fallback", "traffic_auto", "traffic_balance", "special_fallback", "special_auto", "special_balance"] %}
{% set direct_nodes = "!!POOL=^(individual|unassigned)$" %}
{{ policy.group("global", "select") }}{{ policy.members(primary) }}{{ policy.members(reserve) }}`{{ direct_nodes }}`[]DIRECT`(LAN)
{{ policy.group("overseas", "select") }}{{ policy.members(["main_fallback", "ea_fallback", "ea_auto", "ea_balance", "us_fallback", "us_auto",
    "jp_fallback", "jp_auto", "tw_fallback", "tw_auto", "sg_fallback", "sg_auto", "manual"]) }}{{ policy.members(reserve) }}`{{ direct_nodes }}`[]DIRECT`(LAN)

{{ policy.group("tiktok_shop", "select") }}{{ policy.members(["global", "domestic", "tiktok", "overseas"]) }}
{{ policy.group("tiktok", "select") }}{{ policy.members(["overseas"]) }}`!!POOL=^primary$&&!!REGION=^(th|ph|id|my|vn)$`{{ policy.members([
    "sg_fallback", "sg_auto", "ea_fallback", "ea_auto", "jp_fallback", "jp_auto", "tw_fallback", "tw_auto", "us_fallback", "us_auto", "manual"]) }}
{{ policy.group("telegram", "select") }}{{ policy.members(["global", "overseas"]) }}{{ policy.members(bulk) }}
{{ policy.group("social", "select") }}{{ policy.members(["overseas", "global", "domestic"]) }}`!!POOL=^primary$&&!!REGION=^(th|ph|id|my|vn|sg)$

{% if not native_proxy %}
{{ policy.group("manual", "select") }}`.*`[]DIRECT`[]REJECT
{% endif %}
{{ policy.group("google", "select") }}{{ policy.members(["overseas", "global"]) }}{{ policy.members(primary) }}{{ policy.members(reserve) }}
{{ policy.group("crypto_exchanges", "select") }}{{ policy.members(["global", "domestic", "overseas"]) }}{{ policy.members(primary) }}{{ policy.members(reserve) }}

{{ policy.group("spotify", "select") }}{{ policy.members(["global", "domestic", "overseas", "hk_fallback", "hk_auto"]) }}
{{ policy.group("youtube", "select") }}{{ policy.members(["global", "overseas"]) }}{{ policy.members(bulk) }}
{{ policy.group("onedrive", "select") }}{{ policy.members(["global", "overseas"]) }}{{ policy.members(bulk) }}
{{ policy.group("microsoft", "select") }}{{ policy.members(["domestic", "global", "overseas"]) }}
{{ policy.group("icloud_private_relay", "select") }}{{ policy.members(["global", "domestic", "apple", "overseas"]) }}
{{ policy.group("apple", "select") }}{{ policy.members(["domestic", "global", "overseas"]) }}
{{ policy.group("paypal", "select") }}`[]DIRECT`!!POOL=^primary$`{{ policy.members(["global", "domestic"]) }}
{{ policy.group("taiwan", "select") }}{{ policy.members(["global", "overseas"]) }}`!!POOL=^primary$&&!!REGION=^tw$`{{ policy.members(["domestic"]) }}
{{ policy.group("provider_restricted_sites", "select") }}{{ policy.members(["global", "overseas"]) }}{{ policy.members(bulk) }}{{ policy.members(["backup_fallback", "backup_auto", "manual"]) }}
{{ policy.group("ip_attribution", "select") }}{{ policy.members(["domestic", "global", "overseas", "manual"]) }}
{{ policy.group("carrier_login", "select") }}{{ policy.members(["domestic", "block", "global"]) }}
{{ policy.group("domestic", "select") }}`[]DIRECT{{ policy.members(["global", "overseas"]) }}
{{ policy.group("block", "select") }}`[]REJECT{{ policy.members(["global", "domestic"]) }}

{% set probe = "https://i.ytimg.com/generate_204" %}
{% set automatic_groups = [
    ("main_auto", "url-test", "!!POOL=^primary$", "300,,100"),
    ("hk_auto", "url-test", "!!POOL=^primary$&&!!REGION=^hk$", "600,,100"),
    ("ea_auto", "url-test", "!!POOL=^primary$&&!!REGION=^(tw|sg|jp|id|ph|my|th|vn|kr|in)$", "600,,100"),
    ("jp_auto", "url-test", "!!POOL=^primary$&&!!REGION=^jp$", "600,,100"),
    ("sg_auto", "url-test", "!!POOL=^primary$&&!!REGION=^sg$", "600,,100"),
    ("tw_auto", "url-test", "!!POOL=^primary$&&!!REGION=^tw$", "600,,100"),
    ("us_auto", "url-test", "!!POOL=^primary$&&!!REGION=^us$", "600,,150"),
    ("traffic_auto", "url-test", "!!POOL=^primary$&&!!SOURCE_TAG=^69yun$", "600,,100"),
    ("special_auto", "url-test", "!!POOL=^backup$&&!!SOURCE_TAG=^yiyuan$", "600,,100"),
    ("backup_auto", "url-test", "!!POOL=^backup$", "600,,100"),
    ("main_fallback", "fallback", "!!POOL=^primary$", "300,,50"),
    ("hk_fallback", "fallback", "!!POOL=^primary$&&!!REGION=^hk$", "300,,50"),
    ("ea_fallback", "fallback", "!!POOL=^primary$&&!!REGION=^(tw|sg|jp|id|ph|my|th|vn|kr|in)$", "300,,50"),
    ("jp_fallback", "fallback", "!!POOL=^primary$&&!!REGION=^jp$", "300,,50"),
    ("tw_fallback", "fallback", "!!POOL=^primary$&&!!REGION=^tw$", "300,,50"),
    ("sg_fallback", "fallback", "!!POOL=^primary$&&!!REGION=^sg$", "300,,50"),
    ("us_fallback", "fallback", "!!POOL=^primary$&&!!REGION=^us$", "300,,150"),
    ("traffic_fallback", "fallback", "!!POOL=^primary$&&!!SOURCE_TAG=^69yun$", "300,,50"),
    ("special_fallback", "fallback", "!!POOL=^backup$&&!!SOURCE_TAG=^yiyuan$", "300,,50"),
    ("backup_fallback", "fallback", "!!POOL=^backup$", "300,,50"),
    ("main_balance", "load-balance", "!!POOL=^primary$", "600,,50"),
    ("ea_balance", "load-balance", "!!POOL=^primary$&&!!REGION=^(tw|sg|jp|id|ph|my|th|vn|kr|in)$", "600,,50"),
    ("traffic_balance", "load-balance", "!!POOL=^primary$&&!!SOURCE_TAG=^69yun$", "600,,50"),
    ("special_balance", "load-balance", "!!POOL=^backup$&&!!SOURCE_TAG=^yiyuan$", "600,,50"),
    ("backup_balance", "load-balance", "!!POOL=^backup$", "600,,50")
] %}
{% for key, kind, selector, timing in automatic_groups %}
{{ policy.group(key, kind) }}`!!OPTIONAL`{{ selector }}`{{ probe }}`{{ timing }}
{% endfor %}
