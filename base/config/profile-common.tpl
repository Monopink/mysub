{% import "embedded://base/policy/render.tpl" as policy %}
[custom]
{% include "embedded://base/config/source-selection.tpl" %}
require_proxy_group={{ policy.name("global" if native_proxy else "manual") }}
{% if native_proxy %}
reserve_node_name={{ native_proxy }}
{% endif %}
exclude_proxy_group={{ policy.name("carrier_login") }}
exclude_proxy_group={{ policy.name("icloud_private_relay") }}
{% for key in excluded_policies %}
exclude_proxy_group={{ policy.name(key) }}
{% endfor %}

{% include "embedded://base/config/main-rules.tpl" %}

enable_rule_generator=true
overwrite_original_rules=true
proxy_group_lazy=true
{% include "embedded://base/config/main-groups.tpl" %}

{% if not omit_client_base %}
clash_rule_base=embedded://base/base/clash.yaml
surge_rule_base=embedded://base/base/surge.conf
loon_rule_base=embedded://base/base/loon.conf
quanx_rule_base=embedded://base/base/quanx.conf
surfboard_rule_base=embedded://base/base/surfboard.conf
{% endif %}

add_emoji=false
remove_old_emoji=false
