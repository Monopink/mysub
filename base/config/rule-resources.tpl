{% set entries = {
    "reject": {
        "name": "Reject",
        "url": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/reject.list"
    },
    "carrier-login": {
        "name": "Carrier Login",
        "url": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/carrier-login.list"
    },
    "block-httpdns": {
        "name": "BlockHttpDNS",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/BlockHttpDNS/BlockHttpDNS.list"
    },
    "lan": {
        "name": "LAN",
        "url": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/lan.list"
    },
    "anti-ip-attribution-reject": {
        "name": "IP Attribution Reject",
        "url": "https://raw.githubusercontent.com/SunsetMkt/anti-ip-attribution/main/generated/rule-set-reject.list"
    },
    "game-download": {
        "name": "Game Download",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Game/GameDownload/GameDownload.list"
    },
    "game-download-cn": {
        "name": "Game Download CN",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Game/GameDownloadCN/GameDownloadCN.list"
    },
    "attribution-direct": {
        "name": "Attribution Direct",
        "url": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/attribution-direct.list"
    },
    "ip-attribution-proxy": {
        "name": "IP Attribution Proxy",
        "url": "https://raw.githubusercontent.com/SunsetMkt/anti-ip-attribution/main/generated/rule-set-proxy.list"
    },
    "overseas": {
        "name": "Overseas",
        "url": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/overseas.list"
    },
    "provider-restricted-sites": {
        "name": "Provider Restricted Sites",
        "url": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/provider-restricted-sites.list"
    },
    "tiktok-shop": {
        "name": "TikTok Shop",
        "url": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/tiktok-shop.list"
    },
    "domestic": {
        "name": "Domestic",
        "url": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/domestic.list"
    },
    "tiktok": {
        "name": "TikTok",
        "url": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/tiktok.list"
    },
    "icloud-private-relay": {
        "name": "iCloud Private Relay",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/iCloudPrivateRelay/iCloudPrivateRelay.list"
    },
    "paypal": {
        "name": "PayPal",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/PayPal/PayPal.list"
    },
    "openai": {
        "name": "OpenAI",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/OpenAI/OpenAI.list"
    },
    "gemini": {
        "name": "Gemini",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Gemini/Gemini.list"
    },
    "claude": {
        "name": "Claude",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Claude/Claude.list"
    },
    "binance": {
        "name": "Binance",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Binance/Binance.list"
    },
    "okx": {
        "name": "OKX",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/OKX/OKX.list"
    },
    "gog": {
        "name": "GOG",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Gog/Gog.list"
    },
    "youtube": {
        "name": "YouTube",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/YouTube/YouTube.list"
    },
    "google": {
        "name": "Google",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Google/Google.list"
    },
    "zalo": {
        "name": "Zalo",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Zalo/Zalo.list"
    },
    "line": {
        "name": "Line",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Line/Line.list"
    },
    "whatsapp": {
        "name": "WhatsApp",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Whatsapp/Whatsapp.list"
    },
    "spotify": {
        "name": "Spotify",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Spotify/Spotify.list"
    },
    "onedrive": {
        "name": "OneDrive",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/OneDrive/OneDrive.list"
    },
    "microsoft": {
        "name": "Microsoft",
        "url": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/microsoft.list"
    },
    "apple": {
        "name": "Apple",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/Apple/Apple.list"
    },
    "apple-push": {
        "name": "Apple Push",
        "url": "https://raw.githubusercontent.com/ttyyss2233/Tool/refs/heads/main/shadowrocket/rules/apns.list"
    },
    "telegram": {
        "name": "Telegram",
        "url": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/telegram-classical.list",
        "targets": {
            "clash": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/telegram-clash.list",
            "quanx": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/telegram-quanx.list"
        }
    },
    "global": {
        "name": "Global",
        "url": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/global.list"
    },
    "ip-attribution-extra": {
        "name": "IP Attribution Extra",
        "url": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/ip-attribution-extra.list"
    },
    "lanzouyun": {
        "name": "LanZouYun",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/LanZouYun/LanZouYun.list"
    },
    "china": {
        "name": "China",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/China/China.list"
    },
    "ip-check": {
        "name": "IP Check",
        "url": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/ip-check.list"
    },
    "maoxiong-emby": {
        "name": "Maoxiong Emby",
        "url": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/maoxiong-emby.list"
    },
    "secondary-emby": {
        "name": "69yun Emby",
        "url": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/69yun-emby.list"
    },
    "apple-tv-media": {
        "name": "Apple Media",
        "url": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/apple-tv-media.list"
    },
    "apple-tv-direct": {
        "name": "Apple Direct",
        "url": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/apple-tv-direct.list"
    },
    "bilibili": {
        "name": "BiliBili",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Clash/BiliBili/BiliBili.list"
    },
    "block-httpdns-qx": {
        "name": "BlockHttpDNS",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/QuantumultX/BlockHttpDNS/BlockHttpDNS.list"
    },
    "advertising-qx": {
        "name": "Advertising",
        "url": "https://raw.githubusercontent.com/ConnersHua/RuleGo/master/Surge/Ruleset/Extra/Reject/Advertising.list"
    },
    "privacy-qx": {
        "name": "Privacy",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/QuantumultX/Privacy/Privacy.list"
    },
    "adrules-qx": {
        "name": "AdRules",
        "url": "https://raw.githubusercontent.com/Cats-Team/AdRules/main/qx.conf"
    },
    "ip-attribution-qx": {
        "name": "IP Attribution",
        "url": "https://raw.githubusercontent.com/SunsetMkt/anti-ip-attribution/main/generated/quantumultx.list"
    },
    "google-region": {
        "name": "Google Region",
        "url": "https://raw.githubusercontent.com/Monopink/mysub/main/public/rules/google-region.list"
    },
    "openai-qx": {
        "name": "OpenAI",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/QuantumultX/OpenAI/OpenAI.list"
    },
    "claude-qx": {
        "name": "Claude",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/QuantumultX/Claude/Claude.list"
    },
    "gemini-qx": {
        "name": "Gemini",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/QuantumultX/Gemini/Gemini.list"
    },
    "tiktok-qx": {
        "name": "TikTok",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/QuantumultX/TikTok/TikTok.list"
    },
    "spotify-qx": {
        "name": "Spotify",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/QuantumultX/Spotify/Spotify.list"
    },
    "line-qx": {
        "name": "Line",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/QuantumultX/Line/Line.list"
    },
    "zalo-qx": {
        "name": "Zalo",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/QuantumultX/Zalo/Zalo.list"
    },
    "whatsapp-qx": {
        "name": "WhatsApp",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/QuantumultX/Whatsapp/Whatsapp.list"
    },
    "streaming-se": {
        "name": "StreamingSE",
        "url": "https://raw.githubusercontent.com/ddgksf2013/Filter/master/StreamingSE.list"
    },
    "apple-qx": {
        "name": "Apple",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/QuantumultX/Apple/Apple.list"
    },
    "paypal-qx": {
        "name": "PayPal",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/QuantumultX/PayPal/PayPal.list"
    },
    "direct-qx": {
        "name": "Direct",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/QuantumultX/Direct/Direct.list"
    },
    "china-media-qx": {
        "name": "ChinaMedia",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/QuantumultX/ChinaMedia/ChinaMedia.list"
    },
    "china-qx": {
        "name": "China",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/QuantumultX/China/China.list"
    },
    "youtube-qx": {
        "name": "YouTube",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/QuantumultX/YouTube/YouTube.list"
    },
    "bilibili-qx": {
        "name": "BiliBili",
        "url": "https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/QuantumultX/BiliBili/BiliBili.list"
    }
} %}

{% macro url(key, target="default") -%}
{%- set resource = entries[key] -%}
{%- if resource.targets is defined -%}
{%- if target in resource.targets -%}
{{- resource.targets[target] -}}
{%- else -%}
{{- resource.url -}}
{%- endif -%}
{%- else -%}
{{- resource.url -}}
{%- endif -%}
{%- endmacro %}

{% macro name(key) -%}
{{- entries[key].name -}}
{%- endmacro %}
