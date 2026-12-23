# Subscription delivery

The [delivery handler](../apps/control-plane/src/modules/subscription/interface/subscriptionRender.ts)
coordinates resolution, conversion, caching, and logging. Target semantics are
owned by [Client targets](client-targets.md).

## Resolution and cache identity

Resolve the effective output through Rust before cache lookup, using the same
resolution contract as conversion. Keep the downloading client's User-Agent
separate from the User-Agent used to fetch upstream subscriptions: the latter
may affect source content but must not identify the downloading client.

Cache identity must distinguish alias, effective format, and every input that
can alter conversion results. Version and field-style decisions matter even
when the format name is unchanged. Config/source revisions, conversion options,
and the source-fetch UA also affect whether cached output is reusable.
Cache full configurations and node lists separately. Resolve public overrides
before building the cache signature, and include the delivery origin because
native configurations may embed the alias URL.
The signature includes the conversion revision returned by the Worker. It
fingerprints the converter's build inputs, embedded assets, and effective
Worker preferences. This invalidates cached representations across a revision
change, including node lists. Resolution returns the revision without
loading a request's external configuration.

Fresh responses can be reused; stale responses can be served within policy while
refreshing in the background. A failed refresh must not replace usable content
with an error response. Expired or mismatched entries require a new conversion.
Keep public intermediaries from sharing an alias response across clients when
its representation can vary by UA.

Content changes behind stable resource references are not necessarily visible
to the cache signature. Publishing new converter assets and refreshing cached
output are separate steps; resource deployment is described in
[Configuration composition](configs.md).

### Response completeness

The control plane compares the revision from target resolution with the
conversion response. A revision mismatch during rollout makes the response
ineligible for delivery and caching.

Missing required rulesets fail conversion and appear in the pull diagnostics.
The generated ruleset total includes forwarded URLs. Fetch counters track
server-side loads.
Only complete, revision-matched output can replace a cache entry. A refresh
failure leaves the previous complete entry eligible for delivery within its
signature and age policy. Return a conversion error when no eligible entry is
available. [Converter design](conversion.md)

## Request-time log snapshots

Capture resolved human-readable names and the delivery decision during the
request, including cache hits. Logs distinguish the requested Target from the
actual selected output and retain the resolved client identity.
Record the effective node-list mode in the request-time snapshot.

Record only what was known at the failure stage: a resolution failure has no
selected Target, while a later conversion failure retains its selection.
Historical values remain snapshots after entity edits or deletion. Missing
values stay unknown; current entity lookups or newer UA rules must not invent
historical information.

## Managed sources and conversion errors

The admin Source list and editor show the saved Source URL. Pull logs may
include request-time source metadata and safe diagnostics, but never the full
URL, source credentials, or raw parser errors.

For a direct SOCKS source, use
`socks://<standard-base64(username:secret)>@host:port#remark`. Omit the
credentials and `@` for an unauthenticated node. The URL fragment supplies the
node remark before Profile rename, emoji, and sorting rules apply.

Alias responses preserve 4xx status codes and map every 5xx failure to HTTP
500. Error responses use `Cache-Control: no-store`. A missing Alias returns
404 with `Not Found`; the exact target validation error returns 400 with
`Invalid target!`. Other error bodies are empty. Converter error codes,
messages, and diagnostic headers are never returned to Alias clients. Failures
before a request reaches the alias route are controlled by the hosting and
edge layers.

Successful alias responses contain the generated client configuration and
only the headers needed to deliver it. They do not expose quota metadata,
cache state, converter revisions, ruleset diagnostics, or request IDs.

The converter sends internal diagnostic headers to the control plane over
the Service Binding. The control plane keeps validated codes, stages, source
identity, source status, and converter status in PullLog. Converter 5xx
statuses are recorded there as diagnostics while the Alias response uses 500.
Request IDs remain available in PullLog and are not returned to alias clients.

## Quantumult X MITM settings

From the Aliases list, select **Advanced** for the Alias to add, replace, or
delete its **Quantumult X Configuration**. The control plane stores the CA
pair as submitted in the Alias's KV record, alongside its update timestamp.
The pair stays with the Alias when its Profile changes and is removed with the
Alias. Inputs must be nonempty single-line strings within the field limits.
Verify the certificate and passphrase on the device.

Use the existing Alias URL for full-profile updates. The query
`?target=quanx&list=false` explicitly selects a complete Quantumult X
profile. Treat the Alias URL as a credential because anyone with the Alias
can request that profile and receive the CA private key. Use an unguessable
Alias and HTTPS. Restrict access to KV and its exports, which contain the CA
credentials and Alias values. Keep full URLs and credential values out of
request and error logs, including external log sinks.

After resolving the effective target and list mode, the control plane
sends the CA through the internal request body only for full Quantumult X
profiles. These responses bypass the KV body cache. Node lists
(`?target=quanx&list=true`) and other formats follow the ordinary cache
policy. Clearing the certificate restores template-only generation once
the Alias change propagates through KV.
Deploy the converter before the control plane.
