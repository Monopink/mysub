ruleset={{ policy.name("block") }},embedded://base/rules/clash/reject.list
ruleset={{ policy.name("carrier_login") }},embedded://base/rules/common/carrier_login.list
ruleset={{ policy.name("block") }},{{ rule_snapshot("block-http-dns") }}
ruleset=DIRECT,embedded://base/rules/common/lan.list
ruleset={{ policy.name("block") }},{{ rule_snapshot("attribution-reject") }}

; Game download payloads precede application and shared-CDN rules.
ruleset={{ policy.name("domestic") }},{{ rule_snapshot("game-download") }}
ruleset={{ policy.name("domestic") }},{{ rule_snapshot("game-download-cn") }}
ruleset={{ policy.name("domestic") }},{{ rule_snapshot("attribution-direct") }}
ruleset={{ policy.name("ip_attribution") }},{{ rule_snapshot("attribution-proxy") }}
ruleset={{ policy.name("overseas") }},embedded://base/rules/common/overseas.list
ruleset={{ policy.name("provider_restricted_sites") }},embedded://base/rules/common/provider_restricted_sites.list
ruleset={{ policy.name("tiktok_shop") }},embedded://base/rules/clash/tiktok_shop.list
ruleset={{ policy.name("domestic") }},embedded://base/rules/clash/domestic.list
ruleset={{ policy.name("tiktok") }},embedded://base/rules/clash/tiktok.list
ruleset={{ policy.name("icloud_private_relay") }},{{ rule_snapshot("icloud-private-relay") }}
ruleset={{ policy.name("paypal") }},{{ rule_snapshot("paypal") }}
ruleset={{ policy.name("overseas") }},{{ rule_snapshot("openai") }}
ruleset={{ policy.name("overseas") }},{{ rule_snapshot("gemini") }}
ruleset={{ policy.name("overseas") }},{{ rule_snapshot("claude") }}
ruleset={{ policy.name("crypto_exchanges") }},{{ rule_snapshot("binance") }}
ruleset={{ policy.name("crypto_exchanges") }},{{ rule_snapshot("okx") }}
ruleset={{ policy.name("global") }},{{ rule_snapshot("gog") }}
ruleset={{ policy.name("overseas") }},[]DOMAIN-SUFFIX,payment-website-pci.ol.epicgames.com
ruleset={{ policy.name("youtube") }},{{ rule_snapshot("youtube") }}
ruleset={{ policy.name("google") }},{{ rule_snapshot("google") }}
ruleset={{ policy.name("social") }},{{ rule_snapshot("zalo") }}
ruleset={{ policy.name("social") }},{{ rule_snapshot("line") }}
ruleset={{ policy.name("social") }},{{ rule_snapshot("whatsapp") }}
ruleset={{ policy.name("spotify") }},{{ rule_snapshot("spotify") }}
ruleset={{ policy.name("onedrive") }},{{ rule_snapshot("onedrive") }}
ruleset={{ policy.name("microsoft") }},{{ rule_snapshot("microsoft") }}
ruleset={{ policy.name("apple") }},{{ rule_snapshot("apple") }}
ruleset={{ policy.name("telegram") }},{{ telegram_source }}
ruleset={{ policy.name("taiwan") }},[]DOMAIN-SUFFIX,tw
ruleset={{ policy.name("global") }},embedded://base/rules/clash/global.list
ruleset={{ policy.name("ip_attribution") }},embedded://base/rules/clash/ip_attribution_extra.list

; Business-specific rules above take precedence over generic domestic rules.
ruleset={{ policy.name("domestic") }},{{ rule_snapshot("lanzouyun") }}
ruleset={{ policy.name("domestic") }},{{ rule_snapshot("china") }}
{% if request.target == "clash" and request.new_name != false %}
ruleset={{ policy.name("domestic") }},[]GEOSITE,geolocation-cn
{% endif %}
ruleset={{ policy.name("domestic") }},[]GEOIP,CN,no-resolve
ruleset={{ policy.name("global") }},[]FINAL

ruleset_exclude={{ rule_snapshot("attribution-direct") }}`DOMAIN-SUFFIX,akamaized.net
ruleset_exclude={{ rule_snapshot("microsoft") }}`DOMAIN-SUFFIX,edgesuite.net
