# Configuration Catalog

| Profile | Entry in `base/config/` | Routing and selection |
| --- | --- | --- |
| Personal | [personal.ini](../../base/config/personal.ini) | Full English routing policy, personal service groups, LAN and controller enabled, and the Personal Quantumult X base. |
| Shared | [shared.ini](../../base/config/shared.ini) | Reduced Chinese routing policy with personal groups omitted, LAN and controller disabled, and the Shared Quantumult X base. |
| Office | [office.ini](../../base/config/office.ini) | Domestic and selected sync traffic use direct routing by default. See [Office policy](office.md). |
| Lite | [lite.ini](../../base/config/lite.ini) | Uses a single [proxy selector](../client-targets.md#proxy-selection) for outbound traffic. |
| Apple TV | [apple-tv.ini](../../base/config/apple-tv.ini) | English groups with separate media and Emby policies. See [Apple TV policy](routing.md#apple-tv). |
| Nobase | [nobase.ini](../../base/config/nobase.ini) | Personal policy and English groups without client base references. The active converter settings supply any inherited client base. |

## Resources

Select `embedded://base/config/<file>` as the Config in MySub. These templates
use the `embedded://` loader for repository templates and declare complete
upstream or published rule URLs directly. Project-maintained rules live under
[`public/rules/`](../../public/rules/).

Personal, Shared, and Nobase share generated groups, rules, source pools, and
regions through [`profile-common.tpl`](../../base/config/profile-common.tpl).
Edit translated labels and default icons in the
[policy catalog](../../base/policy/catalog.tpl). It uses `iCloud 专用代理`
for iCloud Private Relay in Chinese. Icons resolve through the
[render helpers](../../base/policy/render.tpl) and [Qure Color catalog](../../base/policy/qure-icons.tpl).
Display depends on the client.

Personal, Shared, and Apple TV select native Quantumult X bases. Their
`[server_remote]` updates the node list and `[filter_remote]` updates rule
resources on the device. Shared uses the reduced native base and lists policies
to omit from that profile. For per-device network settings, see
[DNS boundaries](../dns.md).

## Rule Maintenance

The [artifact catalog](../../scripts/rule-artifacts.json) records published
outputs and their generation inputs. Configuration files own the rule URLs,
including direct upstream URLs and links to `public/rules/`.

- Run `python scripts/rule_artifacts.py update` to rebuild generated artifacts
  from their upstream sources, or pass `--rule ID` to update one. Each generated
  artifact is validated before it is written.
- Run `python scripts/rule_artifacts.py check` to verify configuration
  references and published files offline.
- The [deployment workflow](../../.github/workflows/deploy-cloudflare.yml)
  runs on every push to `main`, including changes under `public/`.

See [profile routing and device checks](routing.md) for policy maintenance.
