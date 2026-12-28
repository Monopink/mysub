# Client targets

## Ownership and selection

A Profile supplies the default Target. Public alias requests may override
`target` and `list`: request value takes precedence over the saved Profile, then
the converter default. Overrides are request-scoped; reject duplicate or invalid
values and do not expose other saved Profile fields.

Rust owns the supported formats and client recognition; the control plane
obtains choices and resolution results from the
converter. Configs supply conversion settings and template references, not
persisted format capabilities. Selecting a supported Target does not certify
that every source node or template can be exported to it.
Capability discovery validates Profile choices and must not become a Config-save
dependency.

Auto resolves the original downloading client's User-Agent through the shared
registry. An empty or unmapped UA returns HTTP 400. A fixed Target is not
overridden by the UA. Client identity recognition for logging is separate from
having an Auto mapping. Shadowrocket is recognized as a client identity, but its
effective Auto target is `clash`.

Mihomo, Clash Meta, FlClash, and Stash Auto mappings use the generic Clash
exporter. Shadowrocket also uses that exporter and the standard Clash base.
Auto mappings can supply a client-specific Clash field-style preference; fixed
Clash output uses the configured Clash preference unless the request sets an
explicit option. Group members are emitted as explicit proxy names in the Clash
`proxy-groups` list.

The [UA registry](../src/utils/useragent.rs) defines matching order, literal
prefixes, case sensitivity, and version behavior. Auto controls version and
field style, including resetting request options that its mapping leaves unset.
Fixed outputs use their explicit options and defaults. Template context reflects
the effective output decision. Keep these semantics shared by resolution and
conversion.

## Templates and output modes

Full output starts with the global base for its format. A loaded external Config
that names a base must resolve that reference; an unavailable local, embedded,
or remote base is a conversion error. If the external Config omits its base,
the global base remains selected. With no base at either level, generation may
still produce nodes, groups, and rules; a successful response alone does not
establish that DNS settings were included.

An explicitly requested external Config that cannot be loaded is a conversion
error. It does not fall back to the global Config. Accepting an HTTP(S) Config
or base URL does not guarantee it can be downloaded, and a selected base
download or rendering failure is a conversion error rather than a reason to
switch Target.

Simple node subscriptions and node-list mode skip full configuration templates
and routing rules. Applicable node transformations still run. An external
Config supplies groups and rules instead of accumulating request-supplied ones.
Resource packaging is described in [Configuration composition](configs.md).

## Proxy selection

The shipped templates use the `native_proxy` template variable for clients
with a built-in proxy selector. Quantumult X uses `proxy`. A recognized
Shadowrocket client receiving Clash YAML uses `PROXY`, including when the
request explicitly selects Clash. These outputs omit the extra Manual group.
Clash and ClashR otherwise retain `Manual` or `手动选择`. Other generated
formats that need an explicit selector use a group named `PROXY`.

## Shadowrocket delivery

Shadowrocket Auto uses the standard `clash` exporter and Clash base. There is no
separate Shadowrocket target, serializer, rule dialect, or base. This keeps the
same alias URL usable for both Shadowrocket Configuration import and Subscribe:
the full Clash YAML supplies nodes, groups, rules, and Clash remote rule
providers, while `list=true` remains the explicit node-list mode.

`mixed` remains a separate node-subscription output and is not the Shadowrocket
Auto mapping. Surge keeps its independent INI exporter.

One full YAML response supplies nodes, optional groups, and rules. The same alias
URL supports configuration import and Subscribe without distinguishing request
purpose. Subscribe consumes nodes; configuration import applies routing and
client settings. Node-list mode produces only the YAML `proxies` field and
skips base/rule loading. Native INI templates and managed INI headers are not
part of this output contract.

Rules use named groups to apply configuration-owned selection. The scenario
explicitly chooses the policy through [configuration composition](configs.md).
Selection policy and node serialization are independent.
Group patterns expand against the actual exported node names. Groups with no
matching nodes or provider contain `REJECT`; they do not acquire an implicit
direct connection.

With the shipped preference file, full Clash-family output uses modern YAML
fields such as `ws-opts`; list mode emits only the `proxies` field and skips
template and rule loading. These are generated-output guarantees. Client
acceptance of a field or runtime DNS behavior still requires device
verification.

Unsupported node options are skipped by default and recorded in conversion
diagnostics. The request's `strict=true` option makes those compatibility
failures fail conversion; it does not change the target selection. Keep
protocol mappings in the shared serializers and capability checks in the
exporter. Generated fields do not establish device support for every protocol
or option; see [DNS boundaries](dns.md) for runtime validation.

Both Shadowrocket import paths and DNS behavior are pending V2 device
verification. Record import and update results separately for Configuration
and Subscribe using the same Alias URL.

Cache and logging consequences of the effective Target belong to
[Subscription delivery](delivery.md).

Deployments that already persist `target=shadowrocket` must update those
Profiles to `target=clash` before switching the converter. Config references
to `shadowrocket_rule_base` must likewise be moved to `clash_rule_base`; runtime
aliases are intentionally not retained.

## Compatibility references

These fixed revisions define the comparison baseline, not a claim of currency:

- [C++ Auto resolution and external inheritance](https://github.com/tindy2013/subconverter/blob/a0d4eab28cb8b6c782d4ce5c3a918de4829b4a72/src/handler/interfaces.cpp).
- [C++ format export](https://github.com/tindy2013/subconverter/blob/a0d4eab28cb8b6c782d4ce5c3a918de4829b4a72/src/generator/config/subexport.cpp).
- [Rust upstream entry](https://github.com/lonelam/subconverter-rs/blob/09160e690d96de90556bc9f599b9896f06b99e9c/src/api/sub.rs).
- [Shadowrocket maintainer reference](https://github.com/LOWERTOP/Shadowrocket/blob/57ef0b35d008f3560dc288f7766b7c2c3e7a5d2f/README.md).
