[custom]
enable_rule_generator=false
quanx_rule_base={{ quanx_rule_base }}
quanx_node_delivery=remote
{% for name in excluded_native_policies %}
exclude_proxy_group={{ name }}
{% endfor %}
add_emoji=false
remove_old_emoji=false
