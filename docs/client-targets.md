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
registry. Upstream behavior is the compatibility baseline, with dedicated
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

## Shadowrocket YAML

Auto recognition of Shadowrocket and explicit `shadowrocket` select the same
dedicated YAML exporter and base. It shares typed node, group, and ordered-rule
serialization with Clash, while retaining its own output policy and validation.
It does not invoke the Mihomo exporter, DNS guard, legacy field style, or script
mode. Surge keeps its independent INI exporter. `mixed` remains a node-subscription
output and is not the Shadowrocket Auto mapping.

One full YAML response supplies nodes, optional groups, and rules. The same alias
URL supports configuration import and Subscribe without distinguishing request
purpose. Subscribe consumes nodes; configuration import applies routing and
client settings. Node-list mode produces only the YAML `proxies` field and
skips base/rule loading. Native INI templates and managed INI headers are not
part of this output contract.

Rules can reference built-in `PROXY` to follow the home-screen selection,
or named groups to use configuration-owned selection. The scenario explicitly
chooses between them through [configuration composition](configs.md).
Selection policy and node serialization are independent. Use Configuration
routing for these rules to apply; global proxy mode bypasses the scenario policy.
Group patterns expand against the actual exported node names. Groups with no
matching nodes or provider contain `REJECT`; they do not acquire an implicit
direct connection.

Unrepresentable nodes fail conversion with their identity instead of silently
disappearing. Keep protocol mappings in the shared serializers and capability
checks in the exporter. Generated fields do not establish device support for
every protocol or option; see [DNS boundaries](dns.md) for runtime validation.

Device tests confirmed that the same YAML URL imports configuration and
Subscribe nodes, ungrouped rules follow the home-screen node through `PROXY`,
and grouped YAML imports. Actual grouped routing still needs working-node
verification; DNS import and failure behavior were outside those tests.

Cache and logging consequences of the effective Target belong to
[Subscription delivery](delivery.md).

## Compatibility references

These fixed revisions define the comparison baseline, not a claim of currency:

- [C++ Auto resolution and external inheritance](https://github.com/tindy2013/subconverter/blob/a0d4eab28cb8b6c782d4ce5c3a918de4829b4a72/src/handler/interfaces.cpp).
- [C++ format export](https://github.com/tindy2013/subconverter/blob/a0d4eab28cb8b6c782d4ce5c3a918de4829b4a72/src/generator/config/subexport.cpp).
- [Rust upstream entry](https://github.com/lonelam/subconverter-rs/blob/09160e690d96de90556bc9f599b9896f06b99e9c/src/api/sub.rs).
- [Shadowrocket maintainer reference](https://github.com/LOWERTOP/Shadowrocket/blob/57ef0b35d008f3560dc288f7766b7c2c3e7a5d2f/README.md).
