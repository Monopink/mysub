{% import "embedded://base/config/qure-icons.tpl" as qure %}
{% set icon_root = qure.root %}
{% set regions = [
    ("United States", "美国", "🇺🇸|🇺🇲", "United_States.png"),
    ("Hong Kong", "香港", "🇭🇰", "Hong_Kong.png"),
    ("Taiwan", "台湾|臺灣", "🇹🇼", "Taiwan.png"),
    ("Japan", "日本", "🇯🇵", "Japan.png"),
    ("Singapore", "新加坡", "🇸🇬", "Singapore.png"),
] %}
{% set region_names = "香港|澳门|澳門|台湾|臺灣|日本|新加坡|美国|韓國|韩国|印尼|印度|印度尼西亚|菲律宾|泰国|马来西亚|越南|乌克兰|英国|法国|土耳其|德国|俄罗斯|莫斯科|沙特阿拉伯|巴西|荷兰|加拿大|墨西哥|尼日利亚|巴基斯坦|意大利|新西兰|柬埔寨|阿根廷|埃及|智利|波兰" %}
{% macro region(terms, flags) -%}
(?i)^(?!.*(?:emby|免流|免费))(?:(?=.*(?:{{ terms }}))|(?:(?!.*(?:{{ region_names }}))(?=.*(?:{{ flags }})))).*$
{%- endmacro %}
{% set asia = region("香港|台湾|臺灣|日本|新加坡", "🇭🇰|🇹🇼|🇯🇵|🇸🇬") %}
{% set emby = "(?i)emby" %}
