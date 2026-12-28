# Configuration Composition

An external Config declares node selection, group members, rule order, and
client base references. Client bases use native syntax for network settings
and any native policies. Keep routing decisions in the configuration.

## Rendering and Inheritance

The converter renders an external template before format detection, parsing,
and imports. External templates see global variables and the effective
`request.target` after Auto resolution. The parsed template arguments supply
`local` variables to the selected client base. The
[fixed C++ reference](https://github.com/tindy2013/subconverter/blob/a0d4eab28cb8b6c782d4ce5c3a918de4829b4a72/README-cn.md#模板)
describes the upstream external-template contract.

Empty external rule and group lists inherit global settings. A template can
select a different base or policy for a target. The
[target contract](client-targets.md) describes base inheritance and rendering
failures.

## Group Members

Selectors match the nodes and final names exported for the target. Literal
members use `[]` before the proxy or group name. To omit a group whose
effective member list is empty and which has no providers, use `!!OPTIONAL`
in the INI selector fields or `omit_if_empty: true` in YAML
(`omit_if_empty = true` in TOML). Resolution drops references from other
generated group members. An active generated ruleset targeting an omitted
group fails conversion.

For example, the second group below offers its regional pool when available
and has an explicit all-node selector. The regional pool itself has only
matching nodes.

```ini
[custom]
custom_proxy_group=Regional`url-test`!!OPTIONAL`(JP|Japan)`https://example.com/generate_204`300
custom_proxy_group=Select`select`[]Regional`.+
```

An INI `exclude_proxy_group` names an exact policy to remove after imports.
For generated policies it removes the group, its rulesets, and `[]` references
while preserving the order of surviving entries.

Set group icons with `!!ICON=<url>` in the INI selector fields or `icon` in
YAML and TOML. Clash emits `icon`. Loon and Quantumult X emit
`img-url`. Native bases can use their own icon syntax.

## Quantumult X

Quantumult X uses the `[policy]` entries from the selected base when present.
The converter generates groups from the external configuration or inherited
global settings only when the base has no native policies. Excluding every
native policy does not enable generated groups. Native `exclude_proxy_group`
entries remove the named policies, their member references, and their rule and
resource assignments. A remote resource with mixed retained and excluded
policy assignments needs separate resource entries.

`quanx_node_delivery` controls node delivery independently. `inline` writes
nodes to `[server_local]`. `remote` requires a base that declares
`[server_local]` and an absolute HTTP(S) resource in `[server_remote]`. The
exporter leaves the local section empty. `node_list_url` provides the
node-only URL derived from the public Alias or standalone request. A base
can use a resource tag to track nodes updated by the device.

Personal and Shared Quantumult X profiles assign each eligible node to one
resource. The Manual policy includes all of them. Global and Overseas also
list nodes from the `individual` resource directly. Alongside `primary` and
`backup`, `unassigned` carries ordinary subscription nodes with neither
grouping tag. `media` is reserved for the Maoxiong Emby policy.
`media-other` keeps other explicitly classified media nodes available for
manual selection without adding them to that policy. The full profile links
only nonempty resources. Refresh it after changing tags to pick up new
resource URLs and changes to the available policies. Apple TV keeps its
separate native resource behavior. Each native template reserves catalog
policy names in its active language so node naming stays consistent across
full and derived resource output.

`enable_rule_generator` controls server-side rule generation independently.
Native rule resources use the client's own syntax and update behavior. See
[routing](routing.md) for the server-side processing boundary and
[delivery](delivery.md#quantumult-x-mitm-settings) for Alias CA settings.

## Resources

The [resource loader](../src/resources/mod.rs) interprets `embedded://base/...`,
HTTP(S) references, and scoped local paths in native deployments. Embedded
templates and client bases are converter build inputs. Rule resources are
registered in [`base/config/rule-resources.tpl`](../base/config/rule-resources.tpl);
configuration templates reference them by key and keep policy assignments and
ordering at the use site. Clients with a compatible native provider receive the
registered URL directly; other targets load and convert the resource during
conversion. Policy names and icons remain in `base/policy/catalog.tpl`;
Quantumult X resource tags are registered with their URLs.
Project-maintained rule files live under [`public/rules/`](../public/rules/).
The artifact catalog at
[`scripts/rule-artifacts.json`](../scripts/rule-artifacts.json) records only
published files and their generation inputs. Changes anywhere under `public/`
do not trigger deployment.

The [configuration catalog](profiles/README.md#rule-maintenance) describes how
published artifacts are maintained.

The system includes an [example external configuration](../base/config/example_external_config.ini)
and [optional fragments](../base/snippets) for adaptations such as desktop
Mihomo TUN. Keep private additions in a selected base or on the device.
