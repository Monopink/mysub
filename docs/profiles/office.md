# Office Profile

Office routes domestic traffic and selected sync services directly by default.
Business service rules precede generic domestic matching, and Global is the
final fallback. AI services use a dedicated policy; selected social services
have their own policy. The profile keeps the current node-name selectors for
its Hong Kong, East Asia, Japan, and Emby groups.

The Office profile does not use Personal and Shared source pools. Its
configuration and generated routing behavior are covered by
[`integration_office_routing.rs`](../../tests/integration_office_routing.rs).
Generated output checks do not establish client device routing or DNS behavior;
see the [DNS boundary](../dns.md#client-and-device-boundaries).
