ruleset={{ policy.name("block") }},embedded://base/rules/clash/reject.list
ruleset={{ policy.name("carrier_login") }},embedded://base/rules/common/carrier_login.list
ruleset={{ policy.name("block") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/BlockHttpDNS/BlockHttpDNS.list
ruleset=DIRECT,embedded://base/rules/common/lan.list
ruleset={{ policy.name("block") }},https://raw.githubusercontent.com/SunsetMkt/anti-ip-attribution/main/generated/rule-set-reject.list

; Game download payloads precede application and shared-CDN rules.
ruleset={{ policy.name("domestic") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Game/GameDownload/GameDownload.list
ruleset={{ policy.name("domestic") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Game/GameDownloadCN/GameDownloadCN.list
ruleset={{ policy.name("domestic") }},https://raw.githubusercontent.com/SunsetMkt/anti-ip-attribution/main/generated/rule-set-direct.list
ruleset={{ policy.name("ip_attribution") }},https://raw.githubusercontent.com/SunsetMkt/anti-ip-attribution/main/generated/rule-set-proxy.list
ruleset={{ policy.name("overseas") }},embedded://base/rules/common/overseas.list
ruleset={{ policy.name("provider_restricted_sites") }},embedded://base/rules/common/provider_restricted_sites.list
ruleset={{ policy.name("tiktok_shop") }},embedded://base/rules/clash/tiktok_shop.list
ruleset={{ policy.name("domestic") }},embedded://base/rules/clash/domestic.list
ruleset={{ policy.name("tiktok") }},embedded://base/rules/clash/tiktok.list
ruleset={{ policy.name("icloud_private_relay") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/iCloudPrivateRelay/iCloudPrivateRelay.list
ruleset={{ policy.name("paypal") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/PayPal/PayPal.list
ruleset={{ policy.name("overseas") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/OpenAI/OpenAI.list
ruleset={{ policy.name("overseas") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Gemini/Gemini.list
ruleset={{ policy.name("overseas") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Claude/Claude.list
ruleset={{ policy.name("crypto_exchanges") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Binance/Binance.list
ruleset={{ policy.name("crypto_exchanges") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/OKX/OKX.list
ruleset={{ policy.name("global") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Gog/Gog.list
ruleset={{ policy.name("overseas") }},[]DOMAIN-SUFFIX,payment-website-pci.ol.epicgames.com
ruleset={{ policy.name("youtube") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/YouTube/YouTube.list
ruleset={{ policy.name("google") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Google/Google.list
ruleset={{ policy.name("social") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Zalo/Zalo.list
ruleset={{ policy.name("social") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Line/Line.list
ruleset={{ policy.name("social") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Whatsapp/Whatsapp.list
ruleset={{ policy.name("spotify") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Spotify/Spotify.list
ruleset={{ policy.name("onedrive") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/OneDrive/OneDrive.list
ruleset={{ policy.name("microsoft") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Microsoft/Microsoft.list
ruleset={{ policy.name("apple") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Apple/Apple.list
ruleset={{ policy.name("telegram") }},{{ telegram_source }}
ruleset={{ policy.name("taiwan") }},[]DOMAIN-SUFFIX,tw
ruleset={{ policy.name("global") }},embedded://base/rules/clash/global.list
ruleset={{ policy.name("ip_attribution") }},embedded://base/rules/clash/ip_attribution_extra.list

; Business-specific rules above take precedence over generic domestic rules.
ruleset={{ policy.name("domestic") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/LanZouYun/LanZouYun.list
ruleset={{ policy.name("domestic") }},https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/China/China.list
{% if request.target == "clash" and request.new_name != false %}
ruleset={{ policy.name("domestic") }},[]GEOSITE,geolocation-cn
{% endif %}
ruleset={{ policy.name("domestic") }},[]GEOIP,CN,no-resolve
ruleset={{ policy.name("global") }},[]FINAL

ruleset_exclude=https://raw.githubusercontent.com/SunsetMkt/anti-ip-attribution/main/generated/rule-set-direct.list`DOMAIN-SUFFIX,akamaized.net
ruleset_exclude=https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Microsoft/Microsoft.list`DOMAIN-SUFFIX,edgesuite.net
