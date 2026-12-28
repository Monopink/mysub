# Cloudflare deployment

The control plane serves the admin UI and public subscription URLs. It calls
the private converter through a Service Binding. To run just the converter
locally, see [Standalone Converter](conversion.md#standalone-converter).

## 1. Prepare Cloudflare resources

Fork the repository and enable GitHub Actions. Choose a hostname for the
control plane and check the [control plane bindings](../apps/control-plane/wrangler.jsonc)
and [converter settings](../workers/converter/wrangler.toml).

- Create a Workers KV namespace for `MYSUB_KV`. Save the **namespace ID**
  for GitHub Actions. Leave `REPLACE_WITH_PROD_NAMESPACE_ID` in the repository.
  The workflow replaces it during deployment.
- Create the R2 bucket named by `NEXT_INC_CACHE_R2_BUCKET` for OpenNext's
  cache. The default name is `my-sub-control-plane-opennext-cache`.
- If you rename the Workers, update `CONVERTER_SERVICE` to point to the
  converter and `WORKER_SELF_REFERENCE` to point to the control plane.
  The default names are `my-sub-converter` and `my-sub-control-plane`.

For a **new, empty namespace** only, create `meta:version` with the JSON value
`{"schema_version":"2.0.0"}` before first use. The workflow leaves KV data
untouched. The [runtime check](../apps/control-plane/src/modules/subscription/infrastructure/kvClient.ts)
expects the [configured schema](../apps/control-plane/src/modules/subscription/infrastructure/kvKeys.ts).
If an existing namespace has a missing or incompatible marker, back up the
data and resolve the mismatch before deployment. Changing the marker alone
cannot migrate existing records.

## 2. Protect the admin UI and API

Create a Cloudflare Access application for the control plane hostname.
Cover `/admin` and `/api/admin` and their subpaths with the same application
audience. Allow only your administrators. The
[admin authentication code](../apps/control-plane/src/modules/subscription/interface/adminAuth.ts)
checks the Access token on both pages and API requests.

Keep `/<alias>` accessible to subscription clients without an Access login.
Use long, unpredictable Alias values. Anyone who knows the URL can retrieve
the subscription. Protect KV backups and Pull Logs, which can contain full
Aliases and client identifiers.

## 3. Configure GitHub Actions

In your fork, add these secrets to the `production` environment.

| Secret | Value |
| --- | --- |
| `CLOUDFLARE_API_TOKEN` | API token authorized to deploy the Workers and configure their bindings |
| `CLOUDFLARE_ACCOUNT_ID` | Account containing both Workers, KV and R2 |
| `MYSUB_KV_NAMESPACE_ID` | ID of the KV namespace created above |
| `CF_ACCESS_TEAM_DOMAIN` | Access team hostname such as `example.cloudflareaccess.com`, without `https://` |
| `CF_ACCESS_AUD` | Application audience (AUD) tag from the Access application |

The [Deploy Cloudflare workflow](../.github/workflows/deploy-cloudflare.yml)
checks that these secrets are present before deploying either Worker. Its
**Deploy Control Plane** step lists optional runtime settings. Omitted
optional secrets keep their existing Cloudflare values.

## 4. Deploy and verify

Push to `main` or choose **Run workflow** on `main` in GitHub Actions.
Pushes containing only Markdown, `docs/` or root `public/` changes skip
deployment. A separate workflow checks rule changes. Manual runs on other
refs skip both jobs.

1. The build job checks published rules, tests the Rust core and control
   plane, runs type checking and builds both Workers without production
   credentials. It packages the WASM and `.open-next` output together.
2. The production job downloads that run's builds and deploys the converter
   first. A failure stops the remaining steps. A newer push does not cancel
   an active deployment.
3. Route the chosen hostname to the control plane. Sign in at `/admin/aliases`
   and confirm that signed-out users cannot read admin pages or APIs.
4. [Create a subscription](../README.md#create-a-subscription) or use existing
   Aliases. Request a full configuration and a node list without an admin
   session. In **Pull Logs**, click **Search** and check **Details** for the
   expected Profile, output format and source status.

## Recovery

The two deployments are separate. If the control plane fails after the
converter succeeds, inspect the serving versions of both Workers. Retry
the failed job if the release is still current and the failure was transient.
Otherwise restore the last compatible Worker versions in Cloudflare or
push a revert to `main`. A routine code rollback leaves KV data in place.
