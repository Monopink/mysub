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

Main, universal, and nobase compose the generated
[rule order](../base/config/main-rules.tpl) and
[policy groups](../base/config/main-groups.tpl) through the
[shared template](../base/config/shared.ini). The
[policy catalog](../base/config/main-policies.tpl) maps stable keys to names
used in rules, group members, Universal exclusions, and the DNS exit. Nobase
omits scenario base references and inherits any configured global base. When
neither level supplies a base, configure DNS and VPN/TUN interception on the
device as needed.

Each `exclude_proxy_group` in `[custom]` names an exact policy to omit.
For generated configurations, the converter applies the exclusions after list
imports and ruleset exclusion validation. It removes the group, its rulesets,
and `[]` references in other groups. Surviving rules, groups, and members
keep their order.

Shared bases provide general defaults without personal scripts, rewrites,
MITM, or scheduled tasks. Keep such additions in an explicitly selected
scenario base.

Personal resources use the client's native syntax unless conversion is
required. Keep certificate material and passphrases on the device by default.

## Policy group icons

Built-in scenarios use plain English group names. Automatic node pools use
`Auto`, `Fallback`, and `Balance` to identify their selection strategy. The
built-in Clash base supplies [Qure Color](../base/config/qure-icons.tpl) URLs
from a fixed revision. The exporter applies these URLs to generated groups
that survive exclusions. Quantumult X defines its native policies with
`img-url` from the same icon set. Nobase receives icons when it inherits the
built-in Clash base. Icon display depends on the client frontend.

## Quantumult X native scenarios

Main and universal select their native bases in their scenario entries. Apple TV
selects its [own native base](../base/base/quanx-apple-tv.conf) from its
[scenario](../base/config/apple-tv.ini). These Quantumult X branches disable
server-side rule generation. Nobase uses the shared generated policy and
delivers nodes inline for Quantumult X.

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

The external `[custom]` setting `quanx_node_delivery` controls where the
client gets converted nodes. `inline` is the default and writes nodes to
`[server_local]`. `main`, `universal`, and `apple-tv` use `remote`. Remote
bases declare `[server_local]` and provide an absolute HTTP(S) resource in
`[server_remote]`. The exporter leaves the local section empty.

The built-in remote templates use `node_list_url`. Public delivery derives
it from the alias URL with the resolved target and `list=true`. Standalone
conversion derives it from the conversion request URL. The node list response
contains only node entries. Dynamic selectors can match resource tags so
membership tracks resource updates on the device. See
[Client targets](client-targets.md) for request overrides.

Built-in bases declare the 12 sections shown in the
[official Quantumult X sample](https://raw.githubusercontent.com/crossutility/Quantumult-X/107f2fe25357cb7728544e0ade12b19bb657236e/sample.conf).
The template controls section structure. Optional features change section
contents.

A device that updates its entire Quantumult X profile through an Alias
can opt into keeping its existing CA in the Alias settings. Import the
matching `passphrase` and `p12` together from the trusted device configuration.
The exporter replaces these two fields in the selected base's `[mitm]` section
and preserves the base's hostname and certificate-validation policy. See
[Subscription delivery](delivery.md) for credential handling and deployment.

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

### Third-party rule management

The [rule lock file](../base/rules/rules.lock.json) owns the upstream references
for third-party routing rules used by built-in scenarios. Stable IDs map to
the upstream repository and file path. The catalog distinguishes Surge-style
lists and Clash classical YAML by file extension. Bundled rules record the
locked commit and the digest of each snapshot under `base/rules/vendor/`.
Device-only entries record the branch behind their update URLs.

Run `python scripts/rule_snapshots.py update --repository OWNER/REPO --commit SHA`
to update a source's snapshots at a specific commit. The command also records
its accompanying license. Review the diff and commit the snapshots and lock file
together. `python scripts/rule_snapshots.py check` verifies the local copies and
template references offline. CI builds from those files, so rule updates ship
with converter releases and a Git revert restores the previous snapshot inputs.

Built-in templates use `rule_snapshot(id)` for bundled rules and `rule_url(id)`
for device-fetched rules. Native Quantumult X templates specify their update
intervals and parser options. Publish project-hosted device resources separately.
A Config saved in the admin panel can select an HTTP(S) template for the converter
to load at request time. [Converter design](conversion.md)
