# Profile Routing

## Shared Policy

Main, Universal, and Nobase share a generated policy with service overrides
before general domestic matching and a proxy fallback. Known downloads use the
domestic selector. Account, authentication, payment, API, and media traffic
follow the associated service policy. Keep explicit proxy exceptions before
domestic matching and scope download rules to verified payload hosts.

Main uses a primary domestic list and targeted supplements. The shared
generated policy and Lite add a GeoSite domestic fallback in modern Clash
output before GeoIP CN. That path requires a compatible GeoSite database.
Telegram destination IP rules use `no-resolve` in Clash. Main identifies an
exact `edgesuite.net` exclusion by the Microsoft rule ID. The
[rule template](../../base/config/main-rules.tpl) owns the exact order and
sources.

## Apple TV

Apple TV has separate YouTube and Emby failover groups. Both Emby groups match
the Emby label in node names. Apple Media starts direct and offers a separate
regional proxy. Explicit Apple proxy exceptions precede the media rules.
Ordinary Apple services and BiliBili take the direct path. Verify playback,
reconnect after a node failure, and sleep/wake on tvOS. A successful probe
establishes reachability to its URL.

## Device Checks

Use a full configuration and the client's rule-routing mode. Check the
resolved rule and selected exit on the device. Check local and remote rule
precedence in Quantumult X and distinguish automatic group probe results from
service availability. Use the [DNS verification guide](../dns.md#verification-boundary)
for interception, encrypted resolver, and failure checks.
