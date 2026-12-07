# Converter Worker Settings

The converter worker uses an embedded pref file by default:

- `base/config/my-sub-pref.ini`

No secret is required for normal deployment.

## Optional runtime override

If needed, you can override the embedded pref with:

- `SUBCONVERTER_PREF_CONTENT`

From `workers/converter`:

```bash
wrangler secret put SUBCONVERTER_PREF_CONTENT < ../../base/config/my-sub-pref.ini
```

When this secret is set and non-empty, it takes precedence over the embedded pref.

## DNS templates

Repository bases must use `embedded://base/...` references in Workers.
Missing or unreadable explicit bases return an error rather than generating a
subscription without the requested settings. Changes to embedded bases require
rebuilding and redeploying the converter.

See [DNS configuration and client setup](../../docs/dns.md) for covered profiles,
the optional desktop TUN overlay, and device verification.
