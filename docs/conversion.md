# Converter design

The converter packages rule snapshots and compiles node selectors ahead of the
node loops. The deployment workflow verifies the snapshots and publishes the
converter before the control plane. [Deploy Cloudflare](../.github/workflows/deploy-cloudflare.yml)

## Rules and requests

The Rust converter owns conversion. It resolves the effective output, loads the
scenario and nodes, and passes ordered rules to the target exporter when a full
configuration calls for them. The control plane uses the service binding and
owns the delivered response cache and pull logs. [Client targets](client-targets.md)
· [Subscription delivery](delivery.md)

Built-in server-generated configurations load rule snapshots with the embedded
resource loader. Each deployment has reproducible rule inputs, and target
exporters use the existing normalizers to preserve source-specific behavior.
Use rule-preparation timings and artifact size to evaluate a pre-parsed bundle.
[Ruleset loader](../src/rulesets/ruleset.rs) · [Resource loader](../src/resources/mod.rs)
· [Third-party rule management](configs.md#third-party-rule-management)

The snapshot supplies the source data. The scenario owns assignment, priority,
and exclusions. Preserve rule type and matching options, including `no-resolve`,
through normalization and target export. Report rule overlaps for review and
require evidence of equivalent behavior before automatically removing a rule
covered by a broader rule. [Routing contracts](routing.md)

## Compiled node selectors

After target and configuration selection, source filtering, renaming, and group
generation prepare their selectors before their node loops. The compiled
selector keeps the node-field condition and remark pattern together. Exporters
evaluate group selectors against the node names they actually export.
[Matcher](../src/utils/matcher.rs) · [Node renaming](../src/utils/node_manip.rs)
· [Group generation](../src/generator/config/group.rs)

Use `regex` for ordinary patterns and `fancy-regex` where the expression
requires lookaround or other supported extensions. Reuse compiled fixed
patterns. Bound any cross-request cache for dynamic patterns, and distinguish
entries by their pattern and matching options. Cover full versus partial
matches, case sensitivity, replacement behavior, and rule execution order in
tests.

## Validation

- Compare routing and group output for the same inputs before and after the
  change. Cover Main's service and download priorities, Office's allowlist,
  exact exclusions, native Quantumult X, and node-list output. Verify
  device-side rule precedence and DNS separately. [Main routing](../tests/main_routing.rs)
  · [Office routing](../tests/office_routing.rs) · [Quantumult X](../tests/quanx_export.rs)
  · [DNS verification](dns.md#verification-boundary)
- Generate a built-in configuration with the rule hosts unavailable and the
  node source available. Check that a new rule revision requires conversion,
  a response with an unexpected revision is ineligible for caching, and a
  partial result cannot replace a complete entry. [Delivery contract](delivery.md#rule-version-and-completeness)
- The deployment workflow runs the native Rust suite, including integration
  tests and documentation examples, before publishing the converter.
- Verify native and WASM builds. Measure cold conversion, warm conversion, and
  delivery-cache hits with fixed inputs. Track upstream node download time,
  rule preparation, node processing, serialization, and WASM size separately.

## Reference implementations

- The C++ fork compiles patterns on first use and reuses them across nodes.
  Its wrapper keeps separate compiled forms for full matching and multiline
  behavior. [Regex wrapper](https://github.com/zsokami/subconverter/blob/aeef3c8cd31671876da83687fa9657d9e9c75b97/src/config/regmatch.h)
  · [Group generation](https://github.com/zsokami/subconverter/blob/aeef3c8cd31671876da83687fa9657d9e9c75b97/src/generator/config/subexport.cpp)
- Mannix is a reference for individual rule additions. Review entries in the
  context of this project's policy order and DNS behavior. [Mannix configuration](https://github.com/zsokami/ACL4SSR/blob/fc97035ad0376c0dd375a8f89fb6ddb46c94a0d6/ACL4SSR_Online_Full_Mannix.ini)
- `cvt` fetches rules during an update job and packages the generated result for
  delivery. Its generated YAML binds rules to its own policy groups. Preserve
  this project's per-scenario composition and per-target export when applying
  the same build-time approach. [Rule generation](https://github.com/zsokami/cvt/blob/73f84d3b145883cb658720f5e1c5166313b4ec1f/scripts/update_rules.ts)
