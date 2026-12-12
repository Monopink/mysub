# Main routing profile

`base/config/main.ini` evaluates rules in their configured order. An earlier
match takes precedence over later application or fallback rules.

## Download traffic

The `🌊 下载` selector starts with `🧱 墙内`. It also offers `DIRECT`, `🌐 墙外`,
and `🛫 海外`, so downloads can be switched to a proxy without editing rules.

After blocking and LAN rules, main loads the upstream `GameDownload` and
`GameDownloadCN` lists, including Steam/Epic payload hosts and their domestic
CDN endpoints.

`base/rules/clash/download.list` is the shared local download list. It includes
Microsoft installers and Office CDN, JetBrains installers, Apple updates, and
the existing Adobe and Steam rules. Main loads it at its original position,
after the IP-attribution and explicit overseas overrides, before application and
general domestic rules. This preserves the priority of its legacy Steam IP
ranges and network domains, whose coverage extends beyond verified payloads.

The same list is referenced by `universal` and `nobase` through embedded
resources, and by `main-backup` through the repository's raw URL. These profiles
also load the added software/update rules; earlier rules in each profile still
take precedence. The raw URL reflects the merged list after it is published to
the referenced branch.

Account, payment, API, music, and video traffic continues to use its application
policy unless a specific existing override matches. Public CDN roots are not
download rules.

Application rules precede main's generic local domestic list. For example,
TikTokShop's seller portal follows `🛍️ TikTokShop`. Explicit overseas overrides
such as `sg.larksuite.com` still precede the domestic fallback.

## Source-specific exclusions

An INI external profile can exclude exact rules from a particular ruleset:

```ini
[custom]
ruleset=Example,https://example.com/rules.list
ruleset_exclude=https://example.com/rules.list`DOMAIN-SUFFIX,shared-cdn.example
```

Repeat `ruleset_exclude` for additional rules. The source must exactly match a
configured `ruleset` reference, including any format prefix. Imports are expanded
before validation. A malformed entry or an unconfigured source fails profile
loading instead of silently ignoring the exclusion.

Comparison occurs after source format conversion, before the destination group
is attached. Whitespace around comma-separated fields and `//` inline comments
are ignored; rule types, values, and options must otherwise match exactly.
Excluding a parent suffix does not exclude explicit child host rules. The raw
source cache is preserved for other profiles. Upstream additions continue to
update normally; new broad rules require review.

Main excludes these shared CDN suffixes only from the indicated sources:

| Source | Excluded rule |
| --- | --- |
| anti-ip-attribution direct | `DOMAIN-SUFFIX,akamaized.net` |
| Microsoft | `DOMAIN-SUFFIX,edgesuite.net` |
| ProxyGFWlist | `DOMAIN-SUFFIX,akamaihd.net` |
| ProxyGFWlist | `DOMAIN-SUFFIX,akamaized.net` |

Other rules from those sources remain active. Spotify precedes Microsoft so its
explicit CDN hosts retain the Spotify policy.

TOML ruleset objects support the equivalent `exclude_rules` array. The
`ruleset_exclude` directive above belongs to the INI external profile format.

## Health checks

Main opts into `proxy_group_lazy=true` in `[custom]`. Unused automatic groups can
skip periodic health checks. Omitting this option preserves the existing profile
defaults; it does not change the global lazy setting.

| Group type | Interval | Tolerance |
| --- | --- | --- |
| Main URL test | 300 seconds | 100 ms |
| Other URL tests | 600 seconds | 100 ms, or 150 ms for US |
| Fallback | 300 seconds | Existing values |
| Load balance | 600 seconds | Not used to choose by latency |

The INI group timing tuple is `interval,timeout,tolerance`: interval and timeout
are in seconds; tolerance is in milliseconds. An empty timeout uses 5 seconds.
Clash YAML exports that timeout as `5000` milliseconds.

## Scope and verification

The GoogleSearch, GoogleVoice, and GoogleCNProxyIP references were removed from
main because earlier rules in the same groups already covered their entries at
the time of review. Other domestic IP/media lists and ad/privacy coverage remain.
This change improves policy precision and reduces health-check traffic; it is
not intended to substantially shrink the multi-megabyte ad/privacy rule output.

`cargo test --test main_routing` checks generated YAML using local upstream
fixtures. It covers download precedence, application boundaries, CDN exclusions,
final fallback order, and health-check settings. It does not test live CDN
reachability, real node latency, or device DNS interception. DNS protection and
client setup are documented in [dns.md](dns.md).

Main declares an independent `shadowrocket_rule_base` for native Shadowrocket delivery. The
same external rules and groups are converted to the selected representation;
client-specific fields and health-check behavior still depend on the exporter
and client. Upstream Auto selection, global template inheritance, cache isolation,
and export limitations are documented in [client-targets.md](client-targets.md).
Auto maps Shadowrocket to a mixed node subscription; choose the explicit
`shadowrocket` Target to receive this native routing configuration.
