# V2 Cloudflare release runbook

This release is a planned maintenance window for the existing `my-sub-converter`
and `my-sub-control-plane` Workers and the existing production KV namespace.
It does not create a parallel Worker or use a compatibility window.
Keep the same `CONVERTER_SERVICE` binding from the control plane to
`my-sub-converter`.

## Configure the production KV namespace

Read the namespace ID from the live control plane's `SUB_KV` binding.
Use that same ID for the `MYSUB_KV_NAMESPACE_ID` GitHub Actions secret
and the local PowerShell variable `$env:MYSUB_KV_NAMESPACE_ID` used below.
V2 binds this namespace as `MYSUB_KV`. The deployment needs only the
production namespace ID.

## Prepare before opening maintenance

1. Select and record the exact release commit. Record the currently serving
   **Worker Version ID** for each Worker so rollback pairs those versions with
   the matching KV backup. A deployment ID is not a Worker Version ID.
2. Dispatch workflow phase `prepare` at that commit. It tests and builds both
   Workers without Cloudflare credentials and uploads a tar archive that
   includes the hidden `.open-next` build files. Record the artifact run ID
   and commit SHA.

## Start maintenance and back up KV

1. Close subscription ingress at the edge and block admin mutations. Cover
   every public ingress, including any enabled `workers.dev` URL. Keep both
   gates closed until final verification and allow in-flight requests and
   background writes to finish before taking the backup.
2. Verify that `$env:MYSUB_KV_NAMESPACE_ID` matches the live `SUB_KV` binding
   before exporting the complete namespace by ID to a protected offline
   backup. Keep the export, its timestamp, namespace identity, and checksum
   together. Preserve expiration information for expiring keys. Keep the
   backup, mapping and generated files outside Git.
3. Prepare a mapping file from the backup. Every stored `source:<id>` must have
   an explicit `kind` (`subscription` or `node`) and a complete `tags` array.
   Every stored `profile:<id>` must map to the exact intended Config reference.
   Resolve Main to `embedded://base/config/personal.ini` and Universal to
   `embedded://base/config/shared.ini` only after checking the production IDs.
   Keep all source IDs, profile IDs, source ordering, Alias records, and CA
   ownership intact.

Example mapping file:

```json
{
  "sources": {
    "saved-a": { "kind": "subscription", "tags": ["primary", "provider-a"] },
    "saved-b": { "kind": "subscription", "tags": ["backup"] },
    "saved-e": { "kind": "node", "tags": [] }
  },
  "scenarios": {
    "prof-main": { "templateRef": "embedded://base/config/personal.ini" },
    "prof-universal": { "templateRef": "embedded://base/config/shared.ini" }
  }
}
```

## Offline preflight and apply files

Use the production KV export only on the operator workstation. The migration
tool never connects to Cloudflare or writes to a namespace. Its adapter is
`createMigrationPlan(entries, mapping)` followed by
`writeApplyFiles(plan, outputDir)` in
`apps/control-plane/scripts/kv-migration.mjs`; `entries` is an array of
`{ key, value }` records, where `value` may be a raw JSON string.

```powershell
Set-Location apps/control-plane
npm run kv:migration -- plan --input D:\secure\mysub-prod-backup.json --mapping D:\secure\mysub-v2-mapping.json --out D:\secure\mysub-v2-plan.json
npm run kv:migration -- apply --plan D:\secure\mysub-v2-plan.json --out D:\secure\mysub-v2-apply
```

Inspect the plan and `verify.json` against the backup and the approved mapping.
The preflight stops on missing or extra source IDs, missing or extra profile
scenario mappings, ambiguous shared-template mappings, unknown source kinds,
missing inputs, broken Profile-to-Template/Source references, or invalid
Personal/Shared source roles. Preflight trims tags, drops empty tags and
deduplicates them before validating roles. The plan writes those same tags.
For each enabled subscription referenced by a
Personal or Shared Profile, its explicit tags must contain exactly one of
`primary` and `backup`; an enabled Profile requires at least one enabled
primary. Backup is optional. Node sources carry neither role; disabled
subscriptions keep their Profile references and do not need an active role.
Other Profile types receive no Personal/Shared role policy. `01-data-put.json`
contains converted Source and Template records. `02-version-put.json` contains
the `meta:version` marker and must be applied last. Existing legacy cache keys
are left in place; the V2 output namespace does not read them.

## Deploy and migrate during maintenance

Run the deploy phases manually at the prepared commit.

1. With ingress and admin mutations gated, dispatch phase `converter`, set
   `artifact_run_id` to the prepare run ID and `maintenance_confirmed` true.
   The workflow checks the artifact SHA and deploys the existing
   `my-sub-converter` Worker from those files without rebuilding it. Record and
   verify the serving Worker Version ID in Cloudflare.
2. While ingress and admin writes remain gated, apply `01-data-put.json` to the
   production namespace. Use the namespace ID configured as the
   `MYSUB_KV_NAMESPACE_ID` production secret:

   ```powershell
   npx wrangler kv bulk put D:\secure\mysub-v2-apply\01-data-put.json --remote --namespace-id $env:MYSUB_KV_NAMESPACE_ID
   ```

3. Read back every planned Source and Template key and compare it with the
   corresponding planned value. Compare the Alias records, including complete
   `quanxMitm` fields, against the backup. Verify Profile IDs and ordered
   `sourceIds`. Allow KV changes to propagate while keeping the gates closed.
4. After those checks pass, apply `02-version-put.json` to the same
   namespace. Confirm `meta:version` contains `schema_version` `2.0.0`:

   ```powershell
   npx wrangler kv bulk put D:\secure\mysub-v2-apply\02-version-put.json --remote --namespace-id $env:MYSUB_KV_NAMESPACE_ID
   ```

5. Dispatch phase `control-plane`, set `artifact_run_id` to the same prepare run
   ID, and set `maintenance_confirmed` and `converter_and_kv_verified` true.
   The workflow verifies the artifact SHA and deploys the same prepared control
   plane bundle without rebuilding it. Keep traffic gated during deployment.
6. From an operator access path, verify public health reports schema `2.0.0`,
   admin health succeeds, and
   Cloudflare configuration still binds `CONVERTER_SERVICE` to
   `my-sub-converter` and `MYSUB_KV` to the backed-up production namespace.
   Exercise at least one real Alias full-config delivery and one node-list
   delivery through production, and compare status/content type and expected
   source IDs with the release checklist. Inspect pull logs for the same
   deliveries. Reopen ingress and admin writes only after all checks pass.

## Rollback

Keep the previous workflow's `SUB_KV_NAMESPACE_ID` and
`SUB_KV_PREVIEW_NAMESPACE_ID` secrets available if you need to redeploy
the old revision from source.

Keep ingress and admin writes gated. Restore the backup to the same production
namespace. Remove keys introduced during the release that are absent from the
backup, including `meta:version` if the backup was unmarked, and preserve
expiration for still-live records. Verify the restored key set and schema.
Roll back each Worker to its recorded Worker Version ID using Cloudflare or
`wrangler rollback <version-id>` with the corresponding Worker's configuration.
Verify that the restored control plane's `SUB_KV` binding points to the
backed-up production namespace. Check the matching versions and Alias
delivery through an operator access path before reopening traffic.

The migration plan is one-way; the backup is the rollback source. The schema
guard rejects a missing, malformed, or unsupported marker and never initializes
or upgrades KV at request time. If an interrupted bulk write or read-back
comparison fails, leave both gates closed, restore from backup, and restart
from the recorded previous revisions.

## Converter compatibility

V2 removes GitHub Gist uploads. The converter ignores legacy `upload` and
`upload_path` query parameters. A successful response confirms conversion
only. Callers that previously relied on an upload must save the response body.

Rust callers must remove references to the upload API, including
`UploadStatus` and `upload_status`. The unused `SubconverterConfig.token`
field and `SubconverterConfigBuilder::token()` method were also removed.
The HTTP `token` parameter and its authorization checks are unchanged.
