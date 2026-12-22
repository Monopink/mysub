{% import "embedded://base/policy/catalog.tpl" as catalog %}
{% import "embedded://base/policy/qure-icons.tpl" as qure %}

{% macro name(key) -%}
{%- set group = catalog.groups[key] -%}
{{ group.zh if policy_language == "zh" and group.zh is defined else group.en }}
{%- endmacro %}

{% macro icon(key) -%}
{{ qure.root }}{{ catalog.groups[key].icon }}
{%- endmacro %}

{% macro group(key, kind) -%}
custom_proxy_group={{ name(key) }}`{{ kind }}`!!ICON={{ icon(key) }}
{%- endmacro %}

{% macro members(keys) -%}
{%- for key in keys -%}
`[]{% if key == "manual" and request.target == "shadowrocket" %}PROXY{% elif key in ["DIRECT", "REJECT", "PROXY"] %}{{ key }}{% else %}{{ name(key) }}{% endif %}
{%- endfor -%}
{%- endmacro %}
