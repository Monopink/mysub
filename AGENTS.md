# Repository guidance

## Architecture

The control plane in `apps/control-plane` owns persistence, authentication,
subscription delivery, caching, and pull logs. The converter in
`workers/converter` is stateless and uses the Rust core in `src/`.
Keep storage access in the control plane and conversion logic in Rust.

Use the Service Binding for internal conversion. Deploy the converter before
control-plane changes that depend on its contract; the
[deployment workflow](.github/workflows/deploy-cloudflare.yml) defines the sequence.
Enforce admin authentication on server pages and APIs while keeping public
subscription delivery independent of an admin session.

## Technical references

Read the relevant contract before changing behavior. Each topic has one owner:

| Area | Reference |
| --- | --- |
| Scenario composition, template scope, embedded resources | [Configuration composition](docs/configs.md) |
| Target ownership, Auto compatibility, template inheritance | [Client targets](docs/client-targets.md) |
| Rule order, download boundaries, exclusions, health checks | [Routing](docs/routing.md) |
| Office profile routing policy | [Office profile](docs/profiles/office.md) |
| DNS guarantees, client differences, device verification | [DNS boundaries](docs/dns.md) |
| Cache identity, refresh behavior, request-time log snapshots | [Subscription delivery](docs/delivery.md) |

## Configuration and Conversion Boundaries

- Keep conversion behavior generic. The Rust core owns parsing, transformation,
  target-format semantics, and serialization; it must not depend on business
  profile names or profile-specific routing policy.
- Keep profile names, policy group names, routing rules, icons, and profile
  defaults in `base/config/`, `base/policy/`, and `base/rules/`. Profile
  requirements belong to those configuration resources.
- Target-specific code may implement client format semantics, such as native
  policy handling or node delivery, when those semantics apply to the target
  format generally. Do not add profile-specific behavior to target code.
- Keep persistence, authentication, subscription delivery, and cache ownership
  in the control plane. Keep the converter stateless.

## Test Boundaries

- Keep system tests independent of shipped profiles. Use inline or synthetic
  configuration fixtures to test generic conversion, delivery, and target
  behavior.
- Keep tests that validate shipped profile contents and policy decisions in
  profile-focused tests.
- Put tests whose expected behavior depends on both a shipped profile and the
  conversion or delivery system in explicitly named integration test files
  (`tests/integration_*.rs`). Do not mix those cases into system-only tests.
- When a profile can be validated without exercising conversion or delivery,
  test its configuration directly; do not use a system integration test for a
  configuration-only assertion.

## Working conventions

- Keep [README.md](README.md) focused on introduction, deployment, and use.
  Technical docs explain durable contracts, rationale, and limits. Update the
  owning document and link to it from related topics instead of repeating it.
- Treat source, manifests, configuration, and workflows as authoritative for
  versions, defaults, supported formats, UA mappings, and settings. Reference
  them instead of maintaining parallel lists or code walkthroughs.
- Describe the current design. Keep upstream compatibility references pinned
  to commits; retain migration instructions only when a deployed transition
  requires them.
- Validate the affected boundary with the nearest existing tests. For changes
  to shared Rust code, check the relevant native and WASM builds. Distinguish
  generated-output checks from runtime behavior verified on a device.
