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
