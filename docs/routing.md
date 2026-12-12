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

Public CDN roots are shared infrastructure, not evidence of download traffic or
location. Prefer verified payload hosts and service-owned suffixes. Keep legacy
network rules in their intended position; moving a broad rule earlier can alter
unrelated traffic even if the new entries are narrow.

The download selector is intentionally direct-first while allowing a manual
proxy choice. Simplification must preserve that choice and the service groups'
boundaries. Exact sources, group members, and order live in
[main.ini](../base/config/main.ini), not a second documentation inventory.
Office's different routing contract is defined in [Office policy](office.md).

## Exclusions and client export

An exclusion belongs to an exact source reference, including its format prefix.
It matches a complete normalized rule, not a domain subtree; removing a parent
suffix does not remove explicit child-host rules. Apply exclusions to that
consumer's rules without mutating the shared raw source cache.

Remote references are valid only when they preserve effective content and
priority. A client fetching the original source can bypass exclusions. Clients
may also evaluate local and remote sections in a different order. Inline the
converted content when either behavior would change the scenario's semantics.
The [rule conversion layer](../src/generator/ruleconvert/ruleset_to_ini.rs)
owns client representation; policies remain scenario-owned.

## Health checks

Balance recovery time against background traffic. Main checks and regional
checks serve different purposes; preserve those choices when tuning schedules.
Lazy checks depend on exporter and client support and cannot be assumed across
formats. The INI timing tuple is `interval,timeout,tolerance`: the first two are
seconds and tolerance is milliseconds; exporters convert to native units.
