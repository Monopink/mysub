# Subscription delivery

The [delivery handler](../apps/control-plane/src/modules/subscription/interface/subscriptionRender.ts)
coordinates resolution, conversion, caching, and logging. Target semantics are
owned by [Client targets](client-targets.md).

## Resolution and cache identity

Resolve the effective output through Rust before cache lookup, using the same
resolution contract as conversion. Keep the downloading client's User-Agent
separate from the User-Agent used to fetch upstream subscriptions: the latter
may affect source content but must not identify the downloading client.

The control plane stores subscription source snapshots separately from final
output. A source snapshot key fingerprints the stable source ID, source
`updatedAt`, kind and input, source-fetch headers, and the global and
source-specific cache generations. Source bodies are accepted only after the
Converter validates them. The body version also fingerprints the fetched body,
status, content type, and retained response headers. Single-node sources do not
use this source cache.

Source snapshots are fresh for five minutes and usable through one hour by
default. `SUB_CACHE_FRESH_SECONDS` and `SUB_CACHE_STALE_SECONDS` override those
limits; stale duration is never shorter than fresh duration. A refresh failure
can fall back to a snapshot that is still within the stale limit. An expired
snapshot is unusable. Each isolate checks refresh tickets inside the same
per-key lock used for the snapshot write. Other isolates can observe a
different refresh order and may temporarily serve an older generation until
KV propagates. A 401 or 403 drops the snapshot for that request and advances
the source generation. If writing that revocation fails, the detecting
isolate fences the old generation and retries the write on a later read.
Other isolates enforce revocation once KV exposes the new generation. A
generation read error makes delivery fail closed.

Final output identity fingerprints the global, Alias and per-source generations, Alias
identity and update time, resolved Profile and template, conversion request
query, Converter revision, resource selection, public subscription URL,
source-fetch User-Agent, and ordered source records with their snapshot keys
and content versions. This separates Alias outputs and covers effective
conversion inputs, including source order, source metadata, options, target,
and node-list mode. Clash and ClashR output keys also include the recognized
client name so Shadowrocket's built-in selector cannot leak into other
Clash configurations. Source snapshots still use the source-fetch UA.
Full configurations, node lists, and each Quantumult X
resource therefore have separate entries. The delivery origin is part of the
public URL and distinguishes native configurations that embed the Alias URL.

The Converter revision fingerprints the converter's build inputs, embedded
assets, and effective Worker preferences. It invalidates cached
representations across a revision change, including node lists. Resolution
returns the revision without loading a request's external configuration.

Fresh responses can be reused; stale responses can be served within policy while
refreshing in the background. A failed refresh must not replace usable content
with an error response. Expired or mismatched entries require a new conversion.
Keep public intermediaries from sharing an alias response across clients when
its representation can vary by UA.

The output entry's fresh period is five minutes by default. Its maximum age is
the lesser of the one-hour output limit and the expiration of every source
snapshot it uses. A matching stale output may be returned while a background
delivery refresh runs. Source snapshots are checked before output lookup; if
they are stale, the output is served and refresh is scheduled. On a cache miss,
the request refreshes stale or missing source snapshots inline. If an upstream
fetch or validation fails, a still-usable source fallback can be used directly.

Partial conversion may be returned when at least one source remains and the
conversion succeeds, but it is marked partial and is not written to the output
cache. A partial result does not replace a previous complete output. Complete
output is written only when all configured subscription sources have usable
snapshots, the conversion succeeds, and its revision matches target
resolution. A generation change affecting the data in use makes that result
unavailable. Ordinary snapshot and output cache writes and last-success
timestamp writes are best effort for public delivery. An administrative
refresh reports success only for variants whose snapshot write succeeded.

Content changes behind stable resource references are not necessarily visible
to the cache signature. Publishing new converter assets and refreshing cached
output are separate steps; resource deployment is described in
[Configuration composition](configs.md).

### Invalidation scopes

The subscription Source action force-fetches and validates once per distinct
effective source User-Agent. It uses the same target defaults and environment
overrides as public delivery. A valid response replaces its variant's snapshot
and a changed content version invalidates dependent output. A transient
failure preserves that variant's valid snapshot. A 401 or 403 invalidates all
variants of the source. A single-node Source action advances its source
generation and invalidates all output that references it.

An Alias action increments that Alias's generation, invalidating its output
variants without invalidating shared source snapshots. A global action
increments the global generation, making both source snapshot and output
identities change for subsequent requests. These generation checks prevent an
in-flight operation that observes a changed generation from being delivered or
committed as current; they do not synchronously remove stored KV values.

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

Capture the resolved Alias, Profile and template names, Alias description,
request ID, request target, selected target and target source, resolved client
name/version, effective node-list mode, and requested Quantumult X resource
during the request. The same request-time context is used for cache hits and
for a background-refresh log spawned by that request. The request log records
its own latency; the separate refresh log records refresh latency and marks
the output-cache state as `refresh`.

Record only what was known at the failure stage: a resolution failure has no
selected Target, while a later conversion failure retains its selection.
Historical values remain snapshots after entity edits or deletion. Missing
values stay unknown; current entity lookups or newer UA rules must not invent
historical information. Pull logs also record status, result size, error and
validated diagnostics such as stage/code, source status and node counts,
groups, ruleset counters, source/output cache state, partial status,
generation ID, generation time, and elapsed conversion time when available.
The cache diagnostic labels distinguish output `fresh`, `stale`, `miss`, and
`bypass`. Source status records distinguish newly fetched, fresh, fallback,
authentication failure, and missing sources. On output hits, `sourceCache`
is `not-used` because the request did not load sources for conversion.
`generatedSourceCache` and `generatedSources` preserve the original
generation's statuses and node counts.

Pull logs are best-effort: a storage write failure does not change the
subscription response. They snapshot request-time names and selection, not a
complete copy of every conversion input or cache signature. Fields not known
at the failure stage remain null or absent. PullLog is an internal business
record protected by admin authentication. It stores the full Alias value for
query and association. Access to PullLog or its exports grants access to
those Alias credentials. PullLog stores the downloading client's User-Agent
as received, including on failed requests, alongside any recognized client
name and version. Admins can view and copy it in Pull Logs details. Older
entries with no User-Agent remain empty.

Treat the header as untrusted, sensitive text. It can contain device details
or credentials and expires with the log entry. PullLog does not separately
collect source URLs, node passwords, raw queries, subscription bodies or CA.
Keep full Aliases, raw User-Agent values and credentials out of runtime logs
and external log sinks.

## Managed sources and conversion errors

Each Source has an explicit kind, input, and a list of administrator tags
that may be empty. A Profile selects enabled sources in its saved order.
The converter receives their stable IDs, kinds, tags and inputs in the
Service Binding request body. Personal and Shared use `primary` and `backup`
for [grouping](profiles/routing.md#source-pools-and-regions). Changing those
tags can change groups and Quantumult X resource membership while preserving
the set of eligible nodes. Pull logs retain safe source metadata.

Select `subscription` to fetch an HTTP(S) URL. Select `node` to parse an
HTTP(S), SOCKS5 or other supported proxy URI locally. A direct HTTP proxy can
use `http://proxy.example:8080#Home`. The URI fragment supplies the remark
before conversion filters, renames, and sorts the nodes. Source saves validate
the input through the Service Binding. The authenticated Source editor uses
the same parser for a no-store preview with protocol, address, port, an
authentication indicator, TLS and a redacted remark. URI-like remarks are
replaced as a whole, including when their URI delimiters are percent-encoded.

Profile preview accepts a custom User-Agent or a recent value from Pull Logs.
The admin-only suggestions use distinct header values from the last seven
days and prioritize the current Profile. Auto needs a recognizable client
User-Agent. Fixed targets accept an empty value. The preview sends the
selected value in its request body and leaves the saved Profile unchanged.

Pull Logs displays request and generation times in the administrator's browser
timezone. Date filters cover local calendar days, including daylight-saving
changes. The client sends exact start-inclusive and end-exclusive instants;
the control plane reads the intersecting UTC date partitions and filters by
those instants. Storage timestamps remain UTC. Requests without explicit
instants keep the API's UTC calendar-day behavior.

The authenticated admin preview resolves a target and reads or refreshes
subscription snapshots. When at least one input is available, it sends all
authorized source descriptors and the usable contents to the Converter.
Preview returns the resolved target and client, each source's status and
node counts before and after filtering, counts by skip reason, and group
membership names. Names that resemble sensitive
values are redacted. The response is private and `no-store`; preview does not
write a final output-cache entry or alter one. Its `partial` flag reports
whether every configured source was included in the preview conversion.

Alias responses preserve 4xx status codes and map every 5xx failure to HTTP
500. Error responses use `Cache-Control: no-store`. A missing Alias returns
404 with `Not Found`; the exact target validation error returns 400 with
`Invalid target!`. Other error bodies are empty. Converter error codes,
messages, and diagnostic headers are never returned to Alias clients. Failures
before a request reaches the alias route are controlled by the hosting and
edge layers.

Successful Alias responses can include `Subscription-UserInfo` when the
Converter reports usage and the Profile allows it. The Converter aggregates
usage according to `appendInfo` and `appendInfoN`. The control plane accepts
only the numeric `upload`, `download`, `total` and optional `expire` fields
in the Converter's canonical format. Full configurations, node lists and
Quantumult X resources share this behavior. Anyone with the Alias can see
the Profile's reported usage. Set `appendInfo` to false to hide it.

Fresh and stale output entries retain the usage header with the body it
describes. PullLog excludes usage values. Alias responses omit cache state,
converter revisions, ruleset diagnostics and request IDs.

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
runtime request and error logs, including external log sinks. Treat the
administrator-only PullLog as a credential-bearing internal record.

After resolving the effective target and list mode, the control plane
sends the CA through the internal request body only for full Quantumult X
profiles. These responses bypass the KV body cache. Node lists
(`?target=quanx&list=true`) and other formats follow the ordinary cache
policy. Clearing the certificate restores template-only generation once
the Alias change propagates through KV.
Deploy the converter before the control plane.
