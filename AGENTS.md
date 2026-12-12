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
| Office proxy allowlist and exit checks | [Office policy](docs/office.md) |
| DNS guarantees, client differences, device verification | [DNS boundaries](docs/dns.md) |
| Cache identity, refresh behavior, request-time log snapshots | [Subscription delivery](docs/delivery.md) |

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
