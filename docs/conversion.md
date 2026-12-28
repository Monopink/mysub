# Converter design

The converter compiles node selectors ahead of the node loops. The deployment
workflow publishes the converter before the control plane. The rule artifact
generator validates each output before writing it.
[Deploy Cloudflare](../.github/workflows/deploy-cloudflare.yml)

## Standalone Converter

From the repository root, run the native HTTP service with the converter
preferences:

```sh
cargo run --locked --features web-api --bin subconverter -- --config base/config/my-sub-pref.ini --address 127.0.0.1 --port 25500
```

To write converted nodes to a file, supply an encoded source URL to `/sub`
using `--url` and select an output file:

```sh
cargo run --locked --features web-api --bin subconverter -- --config base/config/my-sub-pref.ini \
  --url '/sub?target=clash&list=true&url=https%3A%2F%2Fexample.com%2Fsubscription' \
  --output nodes.yaml
```

Supply an external Config through the `config` query parameter for full
policy output. A native Quantumult X template using a request-derived remote
node URL needs a reachable HTTP service for later device updates.

The converter returns the converted content in the response body. Save that
body if you need a copy. Legacy `upload` and `upload_path` parameters are
ignored. GitHub Gist uploads are no longer supported. The HTTP `token`
parameter still controls authorization.

## Rules and requests

The Rust converter owns conversion. It resolves the effective output, loads the
scenario and nodes, and passes ordered rules to the target exporter when a full
configuration calls for them. The control plane uses the service binding and
owns the delivered response cache and pull logs. [Client targets](client-targets.md)
· [Subscription delivery](delivery.md)

Settings may be loaded from YAML, TOML, or INI. Their omitted values must map to
the same runtime defaults; the shipped [Native preference file](../base/config/my-sub-pref.ini)
keeps each option under the section consumed by the INI loader. Native server
worker count is `advanced.max_concurrent_threads`, defaults to four, and must
be greater than zero. Invalid values fail settings loading with the option
name before the server starts.

Built-in configurations reference rules by stable ID. Compatible clients fetch
upstream URLs or published artifacts directly; other targets use the server
resource loader and existing normalizers.
[Ruleset loader](../src/rulesets/ruleset.rs) · [Resource loader](../src/resources/mod.rs)
· [Third-party rule maintenance](profiles/README.md#rule-maintenance)

The scenario owns policy assignment and priority. Published artifacts contain
any target-specific processing needed before clients fetch them.
[Routing contracts](routing.md)

## Compiled node selectors

After target and configuration selection, source filtering, renaming, and group
generation prepare their selectors before their node loops. The compiled
selector keeps the node-field condition and remark pattern together. Each
exporter passes its available nodes to the shared group resolver. Repeated
selectors reuse the same match result for that conversion. Exporters serialize
resolved members and translate target-specific group types and options.
[Matcher](../src/utils/matcher.rs) · [Node renaming](../src/utils/node_manip.rs)
· [Group generation](../src/generator/config/group.rs)

Use `regex` for ordinary patterns and `fancy-regex` where the expression
requires lookaround or other supported extensions. Reuse compiled fixed
patterns. Bound any cross-request cache for dynamic patterns, and distinguish
entries by their pattern and matching options. Cover full versus partial
matches, case sensitivity, replacement behavior, and rule execution order in
tests.

## Validation

- Compare routing and group output for fixed inputs. Cover rule order,
  published artifact formats, empty optional groups, target-specific node
  filtering, native policies, and node-only output. Device behavior has a
  separate [verification guide](profiles/routing.md#device-checks).
- Generate a built-in configuration with the rule hosts unavailable and the
  node source available. Check that a new conversion revision requires conversion,
  a response with an unexpected revision is ineligible for caching, and a
  partial result cannot replace a complete entry. [Delivery contract](delivery.md#response-completeness)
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
