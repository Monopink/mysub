{% set policies = {
    "global": ("Global", "Global.png"),
    "overseas": ("Overseas", "Airport.png"),
    "domestic": ("Domestic", "Direct.png"),
    "block": ("Block", "Advertising.png"),
    "manual": ("Manual", "Static.png"),
    "tiktok_shop": ("TikTok Shop", "TikTok_1.png"),
    "tiktok": ("TikTok", "TikTok_1.png"),
    "telegram": ("Telegram", "Telegram.png"),
    "social": ("Social", "Line.png"),
    "google": ("Google", "Google_Search.png"),
    "crypto_exchanges": ("Exchanges", "Cryptocurrency.png"),
    "spotify": ("Spotify", "Spotify.png"),
    "youtube": ("YouTube", "YouTube.png"),
    "onedrive": ("OneDrive", "OneDrive.png"),
    "microsoft": ("Microsoft", "Microsoft.png"),
    "icloud_private_relay": ("iCloud Private Relay", "Apple.png"),
    "apple": ("Apple", "Apple.png"),
    "paypal": ("PayPal", "PayPal.png"),
    "taiwan": ("Taiwan", "Taiwan.png"),
    "provider_restricted_sites": ("Restricted Sites", "Reject.png"),
    "ip_attribution": ("IP Attribution", "Domestic.png"),
    "carrier_login": ("Carrier Login", "Hijacking.png"),
    "main_auto": ("Main Auto", "Auto.png"),
    "hk_auto": ("HK Auto", "Hong_Kong.png"),
    "ea_auto": ("EA Auto", "Asia_Map.png"),
    "jp_auto": ("JP Auto", "Japan.png"),
    "sg_auto": ("SG Auto", "Singapore.png"),
    "tw_auto": ("TW Auto", "Taiwan.png"),
    "us_auto": ("US Auto", "United_States.png"),
    "traffic_auto": ("Traffic Auto", "Auto.png"),
    "special_auto": ("Special Auto", "Auto.png"),
    "backup_auto": ("Backup Auto", "Auto.png"),
    "main_fallback": ("Main Fallback", "Available.png"),
    "hk_fallback": ("HK Fallback", "Hong_Kong.png"),
    "ea_fallback": ("EA Fallback", "Asia_Map.png"),
    "jp_fallback": ("JP Fallback", "Japan.png"),
    "tw_fallback": ("TW Fallback", "Taiwan.png"),
    "sg_fallback": ("SG Fallback", "Singapore.png"),
    "us_fallback": ("US Fallback", "United_States.png"),
    "traffic_fallback": ("Traffic Fallback", "Available.png"),
    "special_fallback": ("Special Fallback", "Available.png"),
    "backup_fallback": ("Backup Fallback", "Available.png"),
    "main_balance": ("Main Balance", "Round_Robin.png"),
    "ea_balance": ("EA Balance", "Asia_Map.png"),
    "traffic_balance": ("Traffic Balance", "Round_Robin.png"),
    "special_balance": ("Special Balance", "Round_Robin.png"),
    "backup_balance": ("Backup Balance", "Round_Robin.png")
} %}
{% macro name(key) -%}
{{ policies[key][0] }}
{%- endmacro %}
{% macro members(keys) -%}
{% for key in keys -%}
`[]{% if key == "manual" and request.target == "shadowrocket" %}PROXY{% elif key == "DIRECT" or key == "REJECT" %}{{ key }}{% else %}{{ name(key) }}{% endif %}
{%- endfor %}
{%- endmacro %}
