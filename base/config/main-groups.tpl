{% set primary = ["main_fallback", "main_auto", "main_balance", "ea_fallback", "ea_auto", "ea_balance", "hk_fallback", "hk_auto",
    "jp_fallback", "jp_auto", "tw_fallback", "tw_auto", "sg_fallback", "sg_auto", "us_fallback", "us_auto", "manual"] %}
{% set reserve = ["traffic_fallback", "traffic_auto", "traffic_balance", "special_fallback", "special_auto", "special_balance",
    "backup_fallback", "backup_auto", "backup_balance"] %}
{% set bulk = ["traffic_fallback", "traffic_auto", "traffic_balance", "special_fallback", "special_auto", "special_balance"] %}
{{ policy.group("global", "select") }}{{ policy.members(primary) }}{{ policy.members(reserve) }}`[]DIRECT`(LAN)
{{ policy.group("overseas", "select") }}{{ policy.members(["ea_fallback", "ea_auto", "ea_balance", "us_fallback", "us_auto",
    "jp_fallback", "jp_auto", "tw_fallback", "tw_auto", "sg_fallback", "sg_auto", "manual"]) }}{{ policy.members(reserve) }}`[]DIRECT`(LAN)

{{ policy.group("tiktok_shop", "select") }}{{ policy.members(["global", "domestic", "tiktok", "overseas"]) }}
{{ policy.group("tiktok", "select") }}{{ policy.members(["overseas"]) }}`(泰国|菲律宾|印度尼|印尼|马来|越南){{ policy.members([
    "sg_fallback", "sg_auto", "ea_fallback", "ea_auto", "jp_fallback", "jp_auto", "tw_fallback", "tw_auto", "us_fallback", "us_auto", "manual"]) }}
{{ policy.group("telegram", "select") }}{{ policy.members(["global", "overseas"]) }}{{ policy.members(bulk) }}
{{ policy.group("social", "select") }}{{ policy.members(["overseas", "global", "domestic"]) }}`(泰国|菲律宾|印度尼|印尼|马来|越南|新加坡)

{{ policy.group("manual", "select") }}`.*`[]DIRECT`[]REJECT
{{ policy.group("google", "select") }}{{ policy.members(["overseas", "global"]) }}{{ policy.members(primary) }}{{ policy.members(reserve) }}
{{ policy.group("crypto_exchanges", "select") }}{{ policy.members(["global", "domestic", "overseas"]) }}{{ policy.members(primary) }}{{ policy.members(reserve) }}

{{ policy.group("spotify", "select") }}{{ policy.members(["global", "domestic", "overseas", "hk_fallback", "hk_auto"]) }}
{{ policy.group("youtube", "select") }}{{ policy.members(["global", "overseas"]) }}{{ policy.members(bulk) }}
{{ policy.group("onedrive", "select") }}{{ policy.members(["global", "overseas"]) }}{{ policy.members(bulk) }}
{{ policy.group("microsoft", "select") }}{{ policy.members(["domestic", "global", "overseas"]) }}
{{ policy.group("icloud_private_relay", "select") }}{{ policy.members(["global", "domestic", "apple", "overseas"]) }}
{{ policy.group("apple", "select") }}{{ policy.members(["domestic", "global", "overseas"]) }}
{{ policy.group("paypal", "select") }}`[]DIRECT`.+{{ policy.members(["global", "domestic"]) }}
{{ policy.group("taiwan", "select") }}{{ policy.members(["global", "overseas"]) }}`(🇹🇼|台湾|TW|Taiwan){{ policy.members(["domestic"]) }}
{{ policy.group("provider_restricted_sites", "select") }}{{ policy.members(["global", "overseas"]) }}{{ policy.members(bulk) }}{{ policy.members(["backup_fallback", "backup_auto", "manual"]) }}
{{ policy.group("ip_attribution", "select") }}{{ policy.members(["domestic", "global", "overseas", "manual"]) }}
{{ policy.group("carrier_login", "select") }}{{ policy.members(["domestic", "block", "global"]) }}
{{ policy.group("domestic", "select") }}`[]DIRECT{{ policy.members(["global", "overseas"]) }}
{{ policy.group("block", "select") }}`[]REJECT{{ policy.members(["global", "domestic"]) }}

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
{{ policy.group(key, kind) }}`{{ pattern }}`{{ probe }}`{{ timing }}
{% endfor %}
