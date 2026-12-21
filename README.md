<p align="center">
  <img src="apps/control-plane/public/brand-icon.svg" alt="MySub" width="72" height="72" />
</p>

# MySub

Self-hosted subscription aggregation and conversion, based on `subconverter-rs`.
Manage subscription sources, routing configs, and client output from a web panel
on Cloudflare Workers. Share one alias across devices and review downloads in
Pull Logs.

## Deploy

Use the [Deploy Cloudflare workflow](.github/workflows/deploy-cloudflare.yml):

1. Fork the repository and provision the Cloudflare resources referenced in the
   [control-plane settings](apps/control-plane/wrangler.jsonc) and
   [converter settings](workers/converter/wrangler.toml). Update the bindings for
   your account.
2. Protect the admin UI and `/api/admin/*` with Cloudflare Access, leaving public
   subscription URLs accessible to clients.
3. Add the secrets referenced by the workflow to its GitHub `production`
   environment, then run **Deploy Cloudflare** in Actions.

The workflow builds and deploys both services.

## Use

Open `/admin` and set up:

1. **Sources** — add upstream subscription URLs.
2. **Configs** — choose routing settings with a Ref such as
   `embedded://base/config/beginner.ini`, or an HTTP(S) config URL.
3. **Profiles** — combine sources with a Config and select the output **Target**.
4. **Aliases** — bind an alias to a Profile and import `https://<your-domain>/<alias>`
   into your client.

Choose `auto` to select output from the client's User-Agent, or choose a fixed
Target. Unrecognized Auto clients receive HTTP 400; use a fixed Target for them.

Use a full configuration to import routing and DNS settings; node subscriptions
contain nodes only. With `auto` or `shadowrocket`, the same alias URL works for
Shadowrocket configuration import and Subscribe. Subscribe imports nodes; import
the configuration to apply routing. With beginner or office, keep routing on
Configuration and select the node on the home screen. Main retains its groups.

Use **Pull Logs** to inspect downloads, delivered formats, and errors. Records
retain the Profile and Config names from the time of the request.

### Preserve the Quantumult X MITM certificate

Save your existing certificate on the Alias to keep it across full
configuration updates.

1. Use a Config whose Quantumult X base has a `[mitm]` section, such as
   `embedded://base/config/main.ini`.
2. In **Aliases**, open **Advanced** for the Alias. Under **Quantumult X
   Configuration**, choose **Add Configuration**. Copy the matching
   `passphrase` and `p12` values from `[mitm]` in your current Quantumult X
   configuration, then choose **Save Configuration**.
3. Import or update the full configuration in Quantumult X using
   `https://<your-domain>/<alias>?target=quanx&list=false`.

Use **Replace Configuration** to update the certificate or **Delete
Configuration** to return to the template's MITM settings.

The full configuration includes the CA private key. Keep the Alias URL private.
See [Quantumult X MITM delivery](docs/delivery.md#quantumult-x-mitm-settings).

## Rule updates

Built-in server-generated configurations use third-party rules bundled with the
converter. These rules update with converter releases, and devices receive them
through their existing Alias URLs. Quantumult X native configurations update
their remote rules on the device. [Configuration guide](docs/configs.md#third-party-rule-management)

## Guides

- [Configurations](docs/configs.md) — scenario selection, client templates, and
  config reference updates.
- [Office](docs/office.md) — lightweight proxy use and proxy exit checks.
- [Routing](docs/routing.md) — service groups, downloads, and health checks.
- [DNS](docs/dns.md) — client setup and verification.
- [Client targets](docs/client-targets.md) — Auto behavior and full configuration
  support.

## License

[GPL-3.0-or-later](LICENSE).
