{% import "embedded://base/config/rule-resources.tpl" as rule_resources %}
ruleset={{ policy.name("block") }},{{ rule_resources.url("reject") }}
ruleset={{ policy.name("carrier_login") }},{{ rule_resources.url("carrier-login") }}
ruleset={{ policy.name("block") }},{{ rule_resources.url("block-httpdns") }}
ruleset=DIRECT,{{ rule_resources.url("lan") }}
ruleset={{ policy.name("block") }},{{ rule_resources.url("anti-ip-attribution-reject") }}
ruleset={{ policy.name("global") }},{{ rule_resources.url("apple-push") }}

; Game download payloads precede application and shared-CDN rules.
ruleset={{ policy.name("domestic") }},{{ rule_resources.url("game-download") }}
ruleset={{ policy.name("domestic") }},{{ rule_resources.url("game-download-cn") }}
ruleset={{ policy.name("domestic") }},{{ rule_resources.url("attribution-direct") }}
ruleset={{ policy.name("ip_attribution") }},{{ rule_resources.url("ip-attribution-proxy") }}
ruleset={{ policy.name("overseas") }},{{ rule_resources.url("overseas") }}
ruleset={{ policy.name("provider_restricted_sites") }},{{ rule_resources.url("provider-restricted-sites") }}
ruleset={{ policy.name("tiktok_shop") }},{{ rule_resources.url("tiktok-shop") }}
ruleset={{ policy.name("domestic") }},{{ rule_resources.url("domestic") }}
ruleset={{ policy.name("tiktok") }},{{ rule_resources.url("tiktok") }}
ruleset={{ policy.name("icloud_private_relay") }},{{ rule_resources.url("icloud-private-relay") }}
ruleset={{ policy.name("paypal") }},{{ rule_resources.url("paypal") }}
ruleset={{ policy.name("overseas") }},{{ rule_resources.url("openai") }}
ruleset={{ policy.name("overseas") }},{{ rule_resources.url("gemini") }}
ruleset={{ policy.name("overseas") }},{{ rule_resources.url("claude") }}
ruleset={{ policy.name("crypto_exchanges") }},{{ rule_resources.url("binance") }}
ruleset={{ policy.name("crypto_exchanges") }},{{ rule_resources.url("okx") }}
ruleset={{ policy.name("global") }},{{ rule_resources.url("gog") }}
ruleset={{ policy.name("overseas") }},[]DOMAIN-SUFFIX,payment-website-pci.ol.epicgames.com
ruleset={{ policy.name("youtube") }},{{ rule_resources.url("youtube") }}
ruleset={{ policy.name("google") }},{{ rule_resources.url("google") }}
ruleset={{ policy.name("social") }},{{ rule_resources.url("zalo") }}
ruleset={{ policy.name("social") }},{{ rule_resources.url("line") }}
ruleset={{ policy.name("social") }},{{ rule_resources.url("whatsapp") }}
ruleset={{ policy.name("spotify") }},{{ rule_resources.url("spotify") }}
ruleset={{ policy.name("onedrive") }},{{ rule_resources.url("onedrive") }}
ruleset={{ policy.name("microsoft") }},{{ rule_resources.url("microsoft") }}
ruleset={{ policy.name("apple") }},{{ rule_resources.url("apple") }}
ruleset={{ policy.name("telegram") }},{{ rule_resources.url("telegram", request.target) }}
ruleset={{ policy.name("taiwan") }},[]DOMAIN-SUFFIX,tw
ruleset={{ policy.name("global") }},{{ rule_resources.url("global") }}
ruleset={{ policy.name("ip_attribution") }},{{ rule_resources.url("ip-attribution-extra") }}

; Business-specific rules above take precedence over generic domestic rules.
ruleset={{ policy.name("domestic") }},{{ rule_resources.url("lanzouyun") }}
ruleset={{ policy.name("domestic") }},{{ rule_resources.url("china") }}
{% if request.target == "clash" and request.new_name != false %}
ruleset={{ policy.name("domestic") }},[]GEOSITE,geolocation-cn
{% endif %}
ruleset={{ policy.name("domestic") }},[]GEOIP,CN,no-resolve
ruleset={{ policy.name("global") }},[]FINAL

