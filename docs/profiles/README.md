# Configuration Catalog

| Profile | Entry in `base/config/` | Routing and selection |
| --- | --- | --- |
| Main | [main.ini](../../base/config/main.ini) | Full routing policy with English groups and personal additions in its native Quantumult X base. |
| Universal | [universal.ini](../../base/config/universal.ini) | Shared routing policy with Chinese labels and a reduced native Quantumult X profile. Brand names remain recognizable. |
| Office | [office.ini](../../base/config/office.ini) | Domestic and selected sync traffic use direct routing by default. See [Office policy](office.md). |
| Lite | [lite.ini](../../base/config/lite.ini) | Single `手动选择` selector. On Shadowrocket, use Configuration routing and select a node on the home screen. |
| Apple TV | [apple-tv.ini](../../base/config/apple-tv.ini) | English groups with separate media and Emby policies. See [Apple TV policy](routing.md#apple-tv). |
| Nobase | [nobase.ini](../../base/config/nobase.ini) | English groups and shared generated routing. The active converter settings supply any inherited client base. |

## Resources

Select `embedded://base/config/<file>` as the Config in MySub. These templates
use the `embedded://` loader for repository templates and declare complete
upstream or published rule URLs directly. Project-maintained rules live under
[`public/rules/`](../../public/rules/).

Main, Universal, and Nobase share the group and rule templates included by
[`shared.ini`](../../base/config/shared.ini). Edit translated labels and default
icons in the [policy catalog](../../base/policy/catalog.tpl). It uses
`iCloud 专用代理` for iCloud Private Relay in Chinese. Icons resolve through
the [render helpers](../../base/policy/render.tpl) and [Qure Color catalog](../../base/policy/qure-icons.tpl).
Display depends on the client.

Main, Universal, and Apple TV select native Quantumult X bases. Their
`[server_remote]` updates the node list and `[filter_remote]` updates rule
resources on the device. Universal reuses the Main base with personal add-ons
disabled and lists native policies to omit in its profile. For per-device
network settings, see [DNS boundaries](../dns.md).

## Rule Maintenance

The [artifact catalog](../../scripts/rule-artifacts.json) records published
outputs and their generation inputs. Configuration files own the rule URLs,
including direct upstream URLs and links to `public/rules/`.

- Run `python scripts/rule_artifacts.py update` to rebuild generated artifacts
  from their upstream sources, or pass `--rule ID` to update one. Each generated
  artifact is validated before it is written.
- Run `python scripts/rule_artifacts.py check` to verify configuration
  references and published files offline.
- Changes anywhere under `public/` do not trigger deployment. Configuration and
  converter input changes under `base/` do.

See [profile routing and device checks](routing.md) for policy maintenance.
