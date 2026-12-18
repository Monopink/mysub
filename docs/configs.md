# Configuration composition

Scenario policy lives in [base/config](../base/config), client bases in
[base/base](../base/base), and reusable rules in [base/rules](../base/rules).
Keep one scenario entry across formats when its policy is shared. Use an
explicit native configuration when a client needs a different policy model.

## Policy and client defaults

Scenario configs own node selection, policy groups, and rule order. A template
branch may select a complete native configuration for a client with a distinct
policy model. Client bases own syntax and network defaults; template arguments
connect settings such as DNS to scenario groups. Keep business groups in the
scenario. Target selection and base inheritance are defined in
[Client targets](client-targets.md).

External configs are rendered before format detection, parsing, and imports.
The template sees global variables and the effective `request.target` after
Auto resolution. Its parsed template arguments then supply `local` variables
to the client base. This follows the upstream
[external-template contract](https://github.com/tindy2013/subconverter/blob/a0d4eab28cb8b6c782d4ce5c3a918de4829b4a72/README-cn.md#模板).

Use template branches when a scenario needs different client policies. Empty
external rule or group lists inherit global values; omission does not clear
them. External-config fallback and selected-base failures are defined in
[Client targets](client-targets.md).

The [universal INI](../base/config/universal.ini) includes the
[main INI](../base/config/main.ini). Each `exclude_proxy_group` in `[custom]`
names an exact policy to omit. For generated configurations, the converter
applies the exclusions after list imports and ruleset exclusion validation.
It removes the group, its rulesets, and `[]` references in other groups.
Surviving rules, groups, and members keep their order.

Shared bases provide general defaults without personal scripts, rewrites,
MITM, or scheduled tasks. Keep such additions in an explicitly selected
scenario base.

Personal resources use the client's native syntax unless conversion is
required. Keep certificate material and passphrases on the device.

## Quantumult X native scenarios

Main and universal select complete native bases with `quanx_rule_base` in their
Quantumult X branches. Those branches disable server-side rule generation;
other clients retain scenario-generated policy.

The [universal base](../base/base/quanx-universal.conf) includes the
[main base](../base/base/quanx-main.conf) with personal add-ons disabled.
The Quantumult X branch in `universal.ini` lists the native policy names to
exclude. The exporter removes their definitions, member references, and
associated local rules and remote resources from the parsed native base.
Explicit remote assignments use `force-policy` or the parser's `policy` and
`pset` options. A resource mapping to both excluded and retained policies
must be split into independently selectable resources before it can be
pruned.

The Quantumult X exporter treats `[policy]` as a whole section: generated
groups replace it, while an empty external group list inherits global groups.
A native profile using `exclude_proxy_group` derives its groups from the
selected base instead of inheriting global groups.

Native bases can use `[server_remote]` to load nodes. Public delivery supplies
the alias URL with the resolved Target and `list=true`; standalone conversion
uses its configured source. Request overrides are defined in
[Client targets](client-targets.md).

With `[server_remote]`, `[server_local]` controls whether converted local nodes
are also included. Dynamic selectors should match resource tags so membership
tracks device-side resource updates.

## Resources and deployment

Reusable rules use policy-free Surge-style lines under `base/rules/common`.
Scenario configs assign policies and order. The configured Quantumult X
resource parser can consume these shared domain rules with a resource policy
parameter. Keep a format-specific source under `base/rules/clash` or
`base/rules/quanx` when its rules need client-specific syntax or matching
behavior. Prefix a source with its format, such as `quanx:`, when the converter
reads a non-default syntax.

Workers load repository assets through `embedded://base/...`; filesystem paths
are for native deployments within the configured resource scope. The
[resource loader](../src/resources/mod.rs) owns path interpretation and access.

Embedded configs, bases, and rules are build inputs. Rebuild and deploy the
converter to publish changes. Update stored Config references when renaming
assets.

Device-fetched resources must also be published at the URLs used by native
bases; embedding a file does not publish it. Cache refresh behavior belongs to
[Subscription delivery](delivery.md).
