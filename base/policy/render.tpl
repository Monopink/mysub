{% import "embedded://base/policy/catalog.tpl" as catalog %}
{% import "embedded://base/policy/qure-icons.tpl" as qure %}

{% macro name(key) -%}
{%- if key == "manual" and (native_proxy or request.target not in ["clash", "clashr"]) -%}
{{ native_proxy or "PROXY" }}
{%- else -%}
{%- set group = catalog.groups[key] -%}
{{ group.zh if policy_language == "zh" and group.zh is defined else group.en }}
{%- endif -%}
{%- endmacro %}

{% macro icon(key) -%}
{{ qure.root }}{{ catalog.groups[key].icon }}
{%- endmacro %}

{% macro group(key, kind) -%}
custom_proxy_group={{ name(key) }}`{{ kind }}`!!ICON={{ icon(key) }}
{%- endmacro %}

{% macro members(keys) -%}
{%- for key in keys -%}
`[]{% if key in ["DIRECT", "REJECT", "PROXY"] %}{{ key }}{% else %}{{ name(key) }}{% endif %}
{%- endfor -%}
{%- endmacro %}
