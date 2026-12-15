# Configuration composition

Scenario policy lives in [base/config](../base/config), client bases in
[base/base](../base/base), and reusable rules in [base/rules](../base/rules).
Keep one scenario definition across output formats. A rule source's directory
or input syntax does not restrict its eventual client format.

## Policy and client defaults

Scenario configs own node selection, policy groups, and ordered routing rules.
Client bases own native syntax, DNS, and network defaults. Template arguments
connect the two, such as binding DNS to a scenario's actual group name.
Keep business groups out of shared bases so routing changes apply consistently
across clients. Target selection and base inheritance are defined in
[Client targets](client-targets.md).

External configs are rendered before format detection, parsing, and imports.
The template sees global variables and the effective `request.target` after
Auto resolution. Its parsed template arguments then supply `local` variables
to the client base. This follows the upstream
[external-template contract](https://github.com/tindy2013/subconverter/blob/a0d4eab28cb8b6c782d4ce5c3a918de4829b4a72/README-cn.md#模板).

Use explicit template branches when a scenario needs different selection
policies across clients. Exporters preserve those policies rather than infer
them from group count or rewrite generated rules. Keep upstream inheritance:
an empty external ruleset or group list retains its global list. Scenarios
that omit groups must account for any global groups; omission does not clear
them. Rendering errors fail the external-config load rather than parsing both
branches as settings; external-load failure behavior belongs to
[Client targets](client-targets.md).

Shared bases provide general defaults without personal scripts, rewrites,
MITM, or scheduled tasks. Keep such additions in an explicitly selected
scenario base. Main's Quantumult X additions live in
[quanx-main.conf](../base/base/quanx-main.conf); other scenarios use the shared
base. Its policy declarations supply icons for matching generated group names;
group type, membership, timing, and routing still come from the scenario config.

Personal resources must use the client's native syntax unless a parser is
explicitly required. Keep certificate material and passphrases on the device.
Generating a remote resource reference does not validate its later availability
or script behavior.

## Resources and deployment

Workers load repository assets through `embedded://base/...`; filesystem paths
are for native deployments within the configured resource scope. The
[resource loader](../src/resources/mod.rs) owns path interpretation and access.

Embedded configs, bases, and rules are build inputs. Rebuild and deploy the
converter to publish changes. Renaming a file does not update persisted Config
Refs or external configs that refer to it; coordinate resource availability and
stored references when deploying.

A stable resource reference can serve changed content without changing the
control plane's cache identity. Allow for refresh or invalidation and confirm
the delivered result during deployment verification. Cache semantics belong to
[Subscription delivery](delivery.md).
