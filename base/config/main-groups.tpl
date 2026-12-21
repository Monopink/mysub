{% set primary = ["main_fallback", "main_auto", "main_balance", "ea_fallback", "ea_auto", "ea_balance", "hk_fallback", "hk_auto",
    "jp_fallback", "jp_auto", "tw_fallback", "tw_auto", "sg_fallback", "sg_auto", "us_fallback", "us_auto", "manual"] %}
{% set reserve = ["traffic_fallback", "traffic_auto", "traffic_balance", "special_fallback", "special_auto", "special_balance",
    "backup_fallback", "backup_auto", "backup_balance"] %}
{% set bulk = ["traffic_fallback", "traffic_auto", "traffic_balance", "special_fallback", "special_auto", "special_balance"] %}
custom_proxy_group={{ policy.name("global") }}`select{{ policy.members(primary) }}{{ policy.members(reserve) }}`[]DIRECT`(LAN)
custom_proxy_group={{ policy.name("overseas") }}`select{{ policy.members(["ea_fallback", "ea_auto", "ea_balance", "us_fallback", "us_auto",
    "jp_fallback", "jp_auto", "tw_fallback", "tw_auto", "sg_fallback", "sg_auto", "manual"]) }}{{ policy.members(reserve) }}`[]DIRECT`(LAN)

custom_proxy_group={{ policy.name("tiktok_shop") }}`select{{ policy.members(["global", "domestic", "tiktok", "overseas"]) }}
custom_proxy_group={{ policy.name("tiktok") }}`select{{ policy.members(["overseas"]) }}`(泰国|菲律宾|印度尼|印尼|马来|越南){{ policy.members([
    "sg_fallback", "sg_auto", "ea_fallback", "ea_auto", "jp_fallback", "jp_auto", "tw_fallback", "tw_auto", "us_fallback", "us_auto", "manual"]) }}
custom_proxy_group={{ policy.name("telegram") }}`select{{ policy.members(["global", "overseas"]) }}{{ policy.members(bulk) }}
custom_proxy_group={{ policy.name("social") }}`select{{ policy.members(["overseas", "global", "domestic"]) }}`(泰国|菲律宾|印度尼|印尼|马来|越南|新加坡)

custom_proxy_group={{ policy.name("manual") }}`select`.*`[]DIRECT`[]REJECT
custom_proxy_group={{ policy.name("google") }}`select{{ policy.members(["overseas", "global"]) }}{{ policy.members(primary) }}{{ policy.members(reserve) }}
custom_proxy_group={{ policy.name("crypto_exchanges") }}`select{{ policy.members(["global", "domestic", "overseas"]) }}{{ policy.members(primary) }}{{ policy.members(reserve) }}

custom_proxy_group={{ policy.name("spotify") }}`select{{ policy.members(["global", "domestic", "overseas", "hk_fallback", "hk_auto"]) }}
custom_proxy_group={{ policy.name("youtube") }}`select{{ policy.members(["global", "overseas"]) }}{{ policy.members(bulk) }}
custom_proxy_group={{ policy.name("onedrive") }}`select{{ policy.members(["global", "overseas"]) }}{{ policy.members(bulk) }}
custom_proxy_group={{ policy.name("microsoft") }}`select{{ policy.members(["domestic", "global", "overseas"]) }}
custom_proxy_group={{ policy.name("icloud_private_relay") }}`select{{ policy.members(["global", "domestic", "apple", "overseas"]) }}
custom_proxy_group={{ policy.name("apple") }}`select{{ policy.members(["domestic", "global", "overseas"]) }}
custom_proxy_group={{ policy.name("paypal") }}`select`[]DIRECT`.+{{ policy.members(["global", "domestic"]) }}
custom_proxy_group={{ policy.name("taiwan") }}`select{{ policy.members(["global", "overseas"]) }}`(🇹🇼|台湾|TW|Taiwan){{ policy.members(["domestic"]) }}
custom_proxy_group={{ policy.name("provider_restricted_sites") }}`select{{ policy.members(["global", "overseas"]) }}{{ policy.members(bulk) }}{{ policy.members(["backup_fallback", "backup_auto", "manual"]) }}
custom_proxy_group={{ policy.name("ip_attribution") }}`select{{ policy.members(["domestic", "global", "overseas", "manual"]) }}
custom_proxy_group={{ policy.name("carrier_login") }}`select{{ policy.members(["domestic", "block", "global"]) }}
custom_proxy_group={{ policy.name("domestic") }}`select`[]DIRECT{{ policy.members(["global", "overseas"]) }}
custom_proxy_group={{ policy.name("block") }}`select`[]REJECT{{ policy.members(["global", "domestic"]) }}

{% set probe = "https://i.ytimg.com/generate_204" %}
{% set automatic_groups = [
    ("main_auto", "url-test", "(香港|台湾|新加坡|日本|印度尼|印尼|菲律宾|马来|泰国)(.*✨|-)", "300,,100"),
    ("hk_auto", "url-test", "(香港)(.*✨|-)", "600,,100"),
    ("ea_auto", "url-test", "(台湾|新加坡|日本|印度尼|印尼|菲律宾|马来|泰国)(.*✨|-)", "600,,100"),
    ("jp_auto", "url-test", "(日本)(.*✨|-)", "600,,100"),
    ("sg_auto", "url-test", "(新加坡)(.*✨|-)", "600,,100"),
    ("tw_auto", "url-test", "(台湾)(.*✨|-)", "600,,100"),
    ("us_auto", "url-test", "(美国)(.*✨|-)", "600,,150"),
    ("traffic_auto", "url-test", "(.*(香港|台湾|新加坡|日本|印度尼|印尼|菲律宾|韩国|马来|泰国).*✨)", "600,,100"),
    ("special_auto", "url-test", "(\\| 专线|\\| 高级)", "600,,100"),
    ("backup_auto", "url-test", "(免费|\\| 专线|\\| 高级)", "600,,100"),
    ("main_fallback", "fallback", "(香港|台湾|新加坡|日本|印度尼|印尼|菲律宾|马来)(.*✨|-)", "300,,50"),
    ("hk_fallback", "fallback", "(香港)(.*✨|-)", "300,,50"),
    ("ea_fallback", "fallback", "(台湾|新加坡|日本|印度尼|印尼|菲律宾|马来)(.*✨|-)", "300,,50"),
    ("jp_fallback", "fallback", "(日本)(.*✨|-)", "300,,50"),
    ("tw_fallback", "fallback", "(台湾)(.*✨|-)", "300,,50"),
    ("sg_fallback", "fallback", "(新加坡)(.*✨|-)", "300,,50"),
    ("us_fallback", "fallback", "(美国)(.*✨|-)", "300,,150"),
    ("traffic_fallback", "fallback", "((香港|台湾|新加坡|日本|印度尼|印尼|菲律宾|马来).*✨)", "300,,50"),
    ("special_fallback", "fallback", "(\\| 专线|\\| 高级)", "300,,50"),
    ("backup_fallback", "fallback", "(免费|\\| 专线|\\| 高级)", "300,,50"),
    ("main_balance", "load-balance", "(香港|台湾|新加坡|日本|印度尼|印尼|菲律宾|马来|泰国)(.*✨|-)", "600,,50"),
    ("ea_balance", "load-balance", "(台湾|新加坡|日本|印度尼|印尼|菲律宾|马来)(.*✨|-)", "600,,50"),
    ("traffic_balance", "load-balance", "((香港|台湾|新加坡|日本|印度尼|印尼|菲律宾|马来).*✨)", "600,,50"),
    ("special_balance", "load-balance", "(\\| 专线|\\| 高级)", "600,,50"),
    ("backup_balance", "load-balance", "(免费|\\| 专线|\\| 高级)", "600,,50")
] %}
{% for key, kind, pattern, timing in automatic_groups %}
custom_proxy_group={{ policy.name(key) }}`{{ kind }}`{{ pattern }}`{{ probe }}`{{ timing }}
{% endfor %}
