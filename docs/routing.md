# Routing contracts

Routing is ordered: the first matching rule determines the policy. Preserve
that order across loading, source normalization, exclusions, and client export.
A later default policy does not make an earlier rule redundant when it exposes
a different user-selectable group or protects a deliberate policy boundary.

## Main policy boundaries

Specific application and overseas overrides precede generic domestic rules and
the final policy. Known download payloads can precede application rules, but
account, authentication, payment, API, and media traffic retain their application
policy unless an explicit override applies.

Main uses a primary domestic domain list, targeted supplements, and a China
GeoIP check against an available destination IP. Unmatched traffic uses the
default proxy group. Keep explicit proxy overrides for hosts that would
otherwise match a later domestic policy.

The shared policy and Beginner add a GeoSite domestic fallback before the GeoIP
check in modern Clash output. This covers domains missed by the subscription
lists while preserving earlier application rules. Use a Mihomo client with a
GeoSite database that contains the configured category.

In Clash output, Telegram's destination IP rules use `no-resolve` to match an
available IP without forcing DNS before the domestic fallback.

Public CDN roots are shared infrastructure, not evidence of download traffic or
location. Prefer verified payload hosts and service-owned suffixes. Keep legacy
network rules in their intended position; moving a broad rule earlier can alter
unrelated traffic even if the new entries are narrow.

Known downloads use the domestic selector, which defaults to direct. Exact
sources and order live in the [main rule template](../base/config/main-rules.tpl).
Group members live in the [main group template](../base/config/main-groups.tpl).
Office's different routing contract is defined in [Office policy](office.md).

## Exclusions and client export

YAML export writes explicit `[]` inline rules with their configured policy.
Templates select which client-specific inline rules to declare. External
rulesets go through the target's rule type filter.

An exclusion belongs to an exact source reference, including its format prefix.
It matches a complete normalized rule, not a domain subtree; removing a parent
suffix does not remove explicit child-host rules. Apply exclusions to that
consumer's rules without mutating the shared raw source cache.

Built-in scenarios can use `rule_snapshot(id)` in both the ruleset and its
exclusion. The catalog resolves both references to the same typed source.
Main associates its `edgesuite.net` exclusion with the Microsoft rule ID,
which stays stable across upstream updates. [Rule management](configs.md#third-party-rule-management)

For server-generated rules, remote references are valid only when they preserve
effective content and priority. A client fetching the original source can bypass
exclusions or evaluate local and remote sections in a different order. Inline the
converted content when either behavior would change the scenario's semantics.
When a native Quantumult X or Surge 3+ ruleset needs no exclusions or
conversion, the converter can emit the original HTTP(S) URL for the client to
download. Rulesets that require server-side processing use the rule loader
and cache.
The [rule conversion layer](../src/generator/ruleconvert/ruleset_to_ini.rs)
owns client representation; policies remain scenario-owned.

Quantumult X native scenarios use device-updated resources. Native policy
exclusions can omit a resource reference, while the device still fetches and
parses the retained resources. The configured resource parser can convert
shared policy-free Surge-style domain rules. Use a resource policy parameter to
assign their policy and an anchored `regout` to remove an exact upstream rule
on the device. `force-policy` overrides every rule in a resource, including
direct and reject entries; use it only for uniform sources. Keep resources with
distinct policies independently switchable. Local and remote precedence must
be verified in the client. Native ownership is described in
[Configuration composition](configs.md).

Keep narrow exceptions ahead of broad rules and preserve explicit IP policy
overrides before the fallback. Service lists, group names, and exact ordering
belong in the configuration sources. Region-specific egress does not determine
an account's service region.

## Apple TV policy

The [Apple TV scenario](../base/config/apple-tv.ini) has separate YouTube
and Emby failover groups. Both Emby groups match the Emby label in node names.
Validate each candidate against the corresponding server. Apple Media starts
on the direct path and can switch to a separate regional Apple proxy. Explicit
Apple proxy overrides should match verified service hosts and precede the
media rules. Ordinary Apple services and BiliBili take the direct path.

Validate playback, reconnect after a node failure, and sleep/wake on tvOS.
The checks in an automatic group establish reachability to the probe. Playback
also depends on the service, account and usable throughput.

## Health checks

Balance recovery time against background traffic. Main checks and regional
checks serve different purposes; preserve those choices when tuning schedules.
Lazy checks depend on exporter and client support and cannot be assumed across
formats. The INI timing tuple is `interval,timeout,tolerance`: the first two are
seconds and tolerance is milliseconds; exporters convert to native units.
