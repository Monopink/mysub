# Office policy

[office.ini](../base/config/office.ini) is a proxy allowlist for essential
operations and light office use. Unlisted traffic goes direct, including
nonessential and high-volume services. Direct connection failure does not
escalate to proxying or blocking.

## Allowlist boundary

Add dependencies based on observed requests needed for an intended function.
Prefer exact hosts; use suffixes only for service-owned domains. A missing
resource does not justify proxying an entire vendor, shared login domain, or
public CDN. Search result destinations are evaluated independently of the
search service.

Domain routing cannot distinguish purpose, path, or transfer size on the same
host. Allowed services can still transfer large attachments or media, and shared
hosts can serve unrelated functions. This policy is not a quota or content filter.

## Exit checks and node choice

Proxy exit checks use the same selected node as office traffic. Keep their rules
separate from general speed-test and download lists so checking location does
not broaden the allowlist. Main's IP-attribution policy serves another purpose.
Inspect the client's actual matched rule when interpreting a reported address.

Manual node selection is intentional: avoid adding scheduled checks or automatic
groups that create background traffic without an office requirement.

Office policy requires a full configuration running in rule mode. Node-only
subscriptions and global proxy mode cannot enforce its boundary. Output-mode
semantics are defined in [Client targets](client-targets.md); DNS routing and
device interception are covered by [DNS boundaries](dns.md).
