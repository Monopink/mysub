# Routing Contracts

Rules are evaluated in order. The first matching rule selects its policy.
Preserve order and explicit policy assignments across source normalization,
exclusions, and client export.

## Exclusions

An exclusion belongs to an exact source reference, including its format
prefix. It matches a complete normalized rule. Excluding a suffix rule does
not remove separate child-host rules. Exclusions apply to the consumer's
rules without modifying the shared source cache.

## Rule Delivery

YAML export writes explicit `[]` inline rules with their assigned policies.
External rulesets go through the target's rule type filter. An eligible
native Quantumult X or Surge 3+ ruleset can forward the original HTTP(S) URL
for the client to download. Sources requiring conversion or exclusions go
through the server rule loader and cache. Remote delivery must preserve the
effective rule content and evaluation order.

Native Quantumult X bases can declare device-updated resources directly.
Use a uniform policy assignment when supplying `force-policy`, which applies
to every rule in the resource. Keep independently assigned policies in
separate resources. Check local and remote precedence in the actual client.

## Health Checks

The INI timing tuple is `interval,timeout,tolerance`. The first two values
are seconds and tolerance is milliseconds. Exporters translate this tuple
into native settings. Lazy checks depend on client support. Successful probes
establish reachability to the probe URL.
