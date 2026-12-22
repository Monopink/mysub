{% import "embedded://base/policy/render.tpl" as policy %}
[custom]
enable_rule_generator=false
quanx_rule_base={{ quanx_rule_base }}
quanx_node_delivery=remote
{% for key in excluded_native_policies %}
exclude_proxy_group={{ policy.name(key) }}
{% endfor %}
add_emoji=false
remove_old_emoji=false
