# Profile Routing

## Source Pools and Regions

Personal and Shared classify managed sources through the common
[`source-selection.tpl`](../../base/config/source-selection.tpl). Each
subscription must have exactly one configured role tag. Single-node sources
use the `individual` pool and do not need a role. Classification is first
match: excluded notice entries, individual nodes, Emby-only entries, backup
sources, primary entries over 2x, then the remaining primary entries.

Region classification uses the original node name and is first match. The
all-region text rules run before any flag-only rule. Within the text rules,
Indonesia precedes India so `印度尼西亚` is not classified as India. Main Auto,
Main Fallback, and Main Balance select every Primary node, including nodes with
an unlisted region. Other generated regional groups require both the `primary`
pool and their region. Backup and Special groups remain manual choices.
Traffic groups require the primary pool and the `69yun` source tag; Special
groups require the backup pool and `yiyuan`. Global and Overseas also include
single-node sources directly.

Global and Overseas place the required Main Fallback first. Their first
effective path stays in Primary when the converter prunes empty regional,
Traffic, and Special groups and their references. Backup remains a manual
choice. Empty selector fields select no nodes. Business selectors add direct
members from Primary, with region restrictions for TikTok and Taiwan.

## Shared Policy

Personal, Shared, and Nobase share a generated policy with service overrides
before general domestic matching and a proxy fallback. Known downloads use the
domestic selector. Account, authentication, payment, API, and media traffic
follow the associated service policy. Keep explicit proxy exceptions before
domestic matching and scope download rules to verified payload hosts.

Personal uses a primary domestic list and targeted supplements. The shared
generated policy and Lite add a GeoSite domestic fallback in modern Clash
output before GeoIP CN. That path requires a compatible GeoSite database.
Telegram destination IP rules use `no-resolve` in Clash. Main uses a Microsoft
artifact that omits `edgesuite.net`. The
[rule template](../../base/config/main-rules.tpl) owns the exact order and
sources.

## Office

Office has its own source-name groups and rule policy. Domestic and selected
sync traffic use direct routing by default; the final fallback is Global.
Its region and media groups remain independent from Personal and Shared source
pools. See the [Office configuration](../../base/config/office.ini) and
[Office routing test](../../tests/integration_office_routing.rs).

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
