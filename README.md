<p align="center">
  <img src="apps/control-plane/public/brand-icon.svg" alt="MySub" width="72" height="72" />
</p>

# MySub

English · [简体中文](README.zh-CN.md)

MySub is a self-hosted subscription manager for proxy clients. Combine remote
subscriptions and individual nodes, choose routing policies for each device,
and deliver node lists or complete configurations through stable URLs.

Give your phone and tablet access to two subscriptions and a private relay.
Share just the two subscriptions with your family. When a provider changes
its URL, update it once in MySub. Everyone keeps their existing link.

[Deploy on Cloudflare](docs/deployment.md) · [Create a subscription](#create-a-subscription) · [Run the standalone converter](docs/conversion.md#standalone-converter)

![Demo profiles for personal, family, TV and work devices, with separate subscription links](docs/images/profiles.png)

## Manage subscriptions

- **Choose what to share.** Each Profile selects its own sources, configuration
  and output options. Filter, rename and sort nodes independently for each use.
  Optional tags such as `primary` and `backup` help group the selected nodes.
- **Keep device URLs stable.** Give each device its own Alias. Several Aliases
  can share one Profile. Point one Alias at a different Profile to change just
  that device's setup.
- **Adapt to each client.** Set a fixed format or let `auto` identify the
  client by its User-Agent. Choose which subscriptions contribute usage and
  expiry information when providers supply it.
- **Check what devices receive.** Preview a Profile with a recent or custom
  User-Agent. Inspect the detected format, eligible nodes and policy groups.
  Pull Logs show what happened on each request, including cache hits and errors.
- **Handle upstream outages.** MySub caches source data and generated responses
  separately. Refresh a single subscription, reuse a valid snapshot during a
  temporary failure, or deliver a partial result when enough sources remain.

### Preview the Everyday profile for Mihomo

The demo uses two subscriptions and a private relay. Expand a group in the
preview to see which nodes it contains.

![Profile preview showing Mihomo detection, source counts and the members of Main Auto and Backup Auto](docs/images/preview.png)

### Inspect a subscription update in Pull Logs

In this demo, an unrecognized browser gets HTTP 400 from `demo-phone`.
Mihomo requests the same URL and gets HTTP 200. Open **Details** to see
how MySub generated the response. Here it reused both subscription snapshots
and built a new configuration that also includes the private relay.

![Pull Logs showing two clients and an unrecognized browser, with source and cache details for Mihomo](docs/images/pull-logs.png)

## Configurations and clients

Start with **Lite** for manual node selection, **Personal** for service and
region routing, or **Shared** for a smaller set of groups. The
[configuration catalog](docs/profiles/README.md) also covers office and media
devices. You can supply your own [external Config](docs/configs.md).

Full configurations can include routing rules, DNS settings and health checks.
For example, Shadowrocket can use the same Auto URL for **Configuration** and
**Subscribe**. Native Quantumult X configurations can update node and rule
resources independently and keep an existing MITM certificate per Alias.
See [client targets](docs/client-targets.md) for differences between formats.

## Deploy

- **Managed subscriptions** — Follow the [Cloudflare guide](docs/deployment.md)
  to set up the admin UI, storage and subscription URLs. GitHub Actions tests,
  builds and deploys both Workers on pushes to `main`.
- **Standalone conversion** — Run the [native Rust converter](docs/conversion.md#standalone-converter)
  as a local HTTP service or write a one-off conversion to a file.

## Create a subscription

After deploying the admin UI, try a complete Mihomo configuration.

1. In **Sources**, add a subscription URL or an individual node.
2. In **Configs**, create a Config named `Lite` with **Ref** set to
   `embedded://base/config/lite.ini`.
3. In **Profiles**, select the source and `Lite`, then set **Target** to
   `clash`. To include usage and expiry, also select the subscription under
   **Sub Info Sources**.
4. In **Aliases**, create an Alias for that Profile. Copy its URL into Mihomo
   and refresh the subscription. Treat the URL as a credential.
5. In **Pull Logs**, click **Search** and open **Details** on the request
   to check the delivered format.

To try `auto`, open **Preview** on the Profile, choose `auto` and enter
`mihomo/1.19.34` or select a recent User-Agent. Run the preview, then save
`auto` in the Profile if you want clients to select their own format.
Unrecognized User-Agents receive HTTP 400 in Auto mode.

## Further reading

- [Conversion](docs/conversion.md) · [Config format and resources](docs/configs.md)
- [Routing and health checks](docs/routing.md) · [DNS behavior](docs/dns.md)
- [Caching, pull logs and Quantumult X certificates](docs/delivery.md)

## Credits and license

MySub originated from `subconverter-rs`, a Rust implementation of
Subconverter, and is now maintained independently. Thanks to the contributors
of both projects.

[GPL-3.0-or-later](LICENSE)
