# Routing Contracts

Rules are evaluated in order. The first matching rule selects its policy.
Preserve order and explicit policy assignments across source normalization
and client export.

## Rule Delivery

YAML export writes explicit `[]` inline rules with their assigned policies.
Clash, Shadowrocket through its Clash-compatible importer, Quantumult X, and Surge 3 or later use the target's native
remote rule mechanism for compatible source formats. The configuration URL is
passed through unchanged. MySub-maintained rules use files under
`public/rules/`; compatible clients download those files directly. Targets
without a native provider load and convert rules on the server.

Native Quantumult X bases can declare device-updated resources directly.
Use a uniform policy assignment when supplying `force-policy`, which applies
to every rule in the resource. Keep independently assigned policies in
separate resources. Check local and remote precedence in the actual client.

## Health Checks

The INI timing tuple is `interval,timeout,tolerance`. The first two values are
seconds and tolerance is milliseconds. Exporters translate this tuple into
native settings. Lazy checks depend on client support. Successful probes
establish reachability to the probe URL.
