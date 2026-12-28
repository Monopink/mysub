# Cloudflare deployment

The [Deploy Cloudflare workflow](../.github/workflows/deploy-cloudflare.yml)
runs on pushes to `main`. To redeploy the current commit, choose **Run workflow**
on `main` in GitHub Actions. Manual runs on other refs skip both jobs.

## Production setup

Configure the `production` environment in GitHub Actions. Set
`CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_ACCOUNT_ID`, `MYSUB_KV_NAMESPACE_ID`,
`CF_ACCESS_TEAM_DOMAIN` and `CF_ACCESS_AUD`. The workflow checks that these
values are present before deploying either Worker. It sends the control
plane's runtime secrets with its deployment. Omitted optional secrets keep
their existing Cloudflare values.

Check the [control plane bindings](../apps/control-plane/wrangler.jsonc)
against your account. `CONVERTER_SERVICE` points to `my-sub-converter`.
`MYSUB_KV` uses the production namespace ID. The workflow does not read,
initialize or migrate KV data.

For a **new, empty namespace** only, create `meta:version` with the JSON value
`{"schema_version":"2.0.0"}` before first use. An existing V2 namespace
needs no change. If an existing namespace has a missing or incompatible
marker, back up the data and resolve the schema mismatch before deployment.
Changing the marker alone cannot migrate existing records. The
[runtime schema check](../apps/control-plane/src/modules/subscription/infrastructure/kvClient.ts)
rejects missing, malformed and unsupported versions.

## Release and recovery

1. The build job checks published rules, tests the Rust core and control
   plane, runs type checking and builds both Workers without production
   credentials. It packages the WASM and `.open-next` output together.
2. The production job downloads that run's builds and deploys the converter
   first. A failure stops the remaining steps. A newer push does not cancel
   an active deployment.
3. After deployment, check admin access and pull a full configuration and a
   node list through existing Aliases. Verify the deliveries in Pull Logs.

The two deployments are separate. If the control plane fails after the
converter succeeds, inspect the serving versions of both Workers. Retry
the failed job if the release is still current and the failure was transient.
Otherwise restore the last compatible Worker versions in Cloudflare or
push a revert to `main`. A routine code rollback leaves KV data in place.

## Converter compatibility

V2 removes GitHub Gist uploads. The converter ignores legacy `upload` and
`upload_path` query parameters. A successful response confirms conversion
only. Callers that previously relied on an upload must save the response body.

Rust callers must remove references to the upload API, including
`UploadStatus` and `upload_status`. The unused `SubconverterConfig.token`
field and `SubconverterConfigBuilder::token()` method were also removed.
The HTTP `token` parameter and its authorization checks are unchanged.
