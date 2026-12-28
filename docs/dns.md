# DNS boundaries

## Scope of protection

The converter controls generated client configuration, not the device's system
resolver, browser settings, or firewall. Full configuration import and actual
VPN/TUN interception are separate from generating a subscription. Node-only
subscriptions carry no routing or DNS policy.

Distinguish encryption, resolver identity, and transport route. Encrypted direct
queries remain visible to the selected resolver. Bootstrap and proxy-node
resolution must work before the proxy is established; routing them through the
same unresolved proxy creates a dependency cycle. The configured direct and
proxied query paths are intentional and need separate verification.

## Generation-time validation

Mihomo bases opt into the converter's `x-subconverter.dns-guard`. It validates
encrypted upstreams and the generated DNS egress graph, including missing or
cyclic group references and the absence of a viable proxy path. Guarded empty
groups reject instead of acquiring an implicit direct fallback. The converter
removes its metadata from the output. For Shadowrocket delivery, the
built-in `PROXY` selector counts as a proxy path only when the generated
configuration includes an exported proxy. Other Clash clients still require
a declared node or group for that name.

This is a static check, not runtime failover. Declared providers do not prove
that working nodes exist, and a valid group does not establish live connectivity.
An explicit direct choice remains a user choice. Keep the guard scoped to
opted-in bases; other clients and custom bases do not inherit its guarantees.
The [guard implementation](../src/generator/exports/clash_dns.rs) is authoritative
for the validation rules.

## Client and device boundaries

Native clients have different bootstrap, encrypted-DNS fallback, proxy-routing,
and UDP behavior. Some fallback controls live in the application rather than
the imported file. Inspect the effective base and client settings instead of
copying Mihomo's guarantees onto another format. Personal rewrites and MITM do
not extend DNS interception.

Client compatibility exclusions may bypass fake-IP mapping and the configured
encrypted DNS path. Treat the active exclusions as configuration details; do
not claim every query uses the configured resolver.

Shadowrocket receives the standard Clash YAML base with explicit encrypted
resolvers. YAML configuration and Subscribe imports consume different parts of
the same response; Subscribe alone does not apply DNS policy. Its importer has
not been verified to preserve every DNS field or native INI control. Do not infer
system-DNS exclusion, DNS hijacking, proxy-bound queries, or encrypted-fallback
enforcement from the YAML keys. Check the effective imported DNS settings and
device behavior. Selection and device-test scope are recorded in [Client
targets](client-targets.md).

Desktop interception can use the [Mihomo TUN overlay](../base/snippets/mihomo-tun.yaml)
through the client's supported merge mechanism. Keep device-specific overlays
out of shared subscription defaults. System proxy mode alone does not establish
whole-device DNS interception. Port-53 interception does not capture independent
DoH/DoT, and client-wide overrides can replace subscription settings.

Use the client references when changing native DNS behavior:
[Surge](https://manual.nssurge.com/profile/general.html),
[Loon](https://nsloon.app/en/docs/DNS/),
[Quantumult X](https://github.com/crossutility/Quantumult-X/blob/master/sample.conf),
and [Surfboard](https://getsurfboard.com/zh-Hans/docs/ai-profile-guide/reference/).

## Verification boundary

Generated-output tests establish settings and reference validity. Runtime claims
require checking the effective device configuration and physical network traffic
with caches cleared. Exercise normal operation, proxy failure, encrypted-resolver
failure, and IPv6-capable networks. Distinguish expected bootstrap/node queries
from application queries when inspecting DNS ports and unexpected direct DoH.
A leak-test website is partial evidence, not a substitute for failure testing.
