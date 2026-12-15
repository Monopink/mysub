# Client targets

## Ownership and selection

A Profile selects one Target. Rust owns the supported formats and client
recognition; the control plane obtains choices and resolution results from the
converter. Configs supply conversion settings and template references, not
persisted format capabilities. Selecting a supported Target does not certify
that every source node or template can be exported to it.
Capability discovery validates Profile choices and must not become a Config-save
dependency.

Auto resolves the original downloading client's User-Agent through the shared
registry. Upstream behavior is the compatibility baseline, with native
Shadowrocket output as a deliberate extension. An empty or unmapped UA returns
HTTP 400. A fixed Target is not overridden by the UA. Client identity recognition
for logging is separate from having an Auto mapping.

The [UA registry](../src/utils/useragent.rs) defines matching order, literal
prefixes, case sensitivity, and version behavior. Auto controls version and
field style, including resetting request options that its mapping leaves unset.
Fixed outputs use their explicit options and defaults. Template context reflects
the effective output decision. Keep these semantics shared by resolution and
conversion.

## Templates and output modes

Full output starts with the global base for its format. An accepted external
Config reference overrides that base; an absent or unusable local/embedded
reference retains the global value. Accepting an HTTP(S) URL does not guarantee
it can be downloaded. Once selected, base download and rendering failures are
conversion errors, not reasons to switch Target.

Failure to load the external Config itself retains global settings, following
upstream. Omitting a base does not clear an inherited base. With no base at
either level, generation may still produce nodes, groups, and rules; a successful
response alone does not establish that DNS settings were included.

Simple node subscriptions and node-list mode skip full configuration templates
and routing rules. Applicable node transformations still run. An external
Config supplies groups and rules instead of accumulating request-supplied ones.
Resource packaging is described in [Configuration composition](configs.md).

## Native Shadowrocket

Auto recognition of Shadowrocket and explicit `shadowrocket` select the same
native full configuration pipeline, including its own base, nodes, groups, and
rules. Native Shadowrocket and Surge have independent exporters and template
selection even when they share INI mechanics. `mixed` remains a node-subscription
output and is not the Shadowrocket Auto mapping.

Native rules can reference built-in `PROXY` to follow the home-screen selection,
or named groups to use configuration-owned selection. The scenario explicitly
chooses between them through [configuration composition](configs.md).
Selection policy and node serialization are independent. Use Configuration
routing for these rules to apply; global proxy mode bypasses the scenario policy.

The native exporter must reject unsupported node features with enough identity
to locate the node. Keep capability details in the exporter and tests. Full
configuration behavior requires the client's configuration import and device
validation; see [DNS boundaries](dns.md).

Cache and logging consequences of the effective Target belong to
[Subscription delivery](delivery.md).

## Compatibility references

These fixed revisions define the comparison baseline, not a claim of currency:

- [C++ Auto resolution and external inheritance](https://github.com/tindy2013/subconverter/blob/a0d4eab28cb8b6c782d4ce5c3a918de4829b4a72/src/handler/interfaces.cpp).
- [C++ format export](https://github.com/tindy2013/subconverter/blob/a0d4eab28cb8b6c782d4ce5c3a918de4829b4a72/src/generator/config/subexport.cpp).
- [Rust upstream entry](https://github.com/lonelam/subconverter-rs/blob/09160e690d96de90556bc9f599b9896f06b99e9c/src/api/sub.rs).
- [Native Shadowrocket field reference](https://github.com/LOWERTOP/Shadowrocket/blob/57ef0b35d008f3560dc288f7766b7c2c3e7a5d2f/lazy.conf).
