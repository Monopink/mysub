import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import ts from "typescript";

// Load the production TypeScript without requiring a separate test runner or Node 22.
const source = await readFile(
  new URL("../src/modules/subscription/interface/http.ts", import.meta.url),
  "utf8"
);
const { outputText } = ts.transpileModule(source, {
  compilerOptions: {
    module: ts.ModuleKind.ESNext,
    target: ts.ScriptTarget.ES2022,
  },
});
const { clientIpFromHeaders } = await import(
  `data:text/javascript;base64,${Buffer.from(outputText).toString("base64")}`
);

const cases = [
  {
    name: "records IPv4 when only the Cloudflare header is present",
    headers: { "cf-connecting-ip": "203.0.113.7" },
    expected: "203.0.113.7",
  },
  {
    name: "records IPv6 when only the Cloudflare header is present",
    headers: { "cf-connecting-ip": "2001:db8::7" },
    expected: "2001:db8::7",
  },
  {
    name: "prefers Cloudflare over both proxy headers",
    headers: {
      "cf-connecting-ip": "203.0.113.7",
      "x-forwarded-for": "198.51.100.8, 192.0.2.9",
      "x-real-ip": "192.0.2.10",
    },
    expected: "203.0.113.7",
  },
  {
    name: "trims surrounding whitespace",
    headers: { "cf-connecting-ip": "  2001:db8::7  " },
    expected: "2001:db8::7",
  },
  {
    name: "uses the first forwarded address before the real-IP header",
    headers: {
      "x-forwarded-for": " 203.0.113.7 , 198.51.100.8",
      "x-real-ip": "192.0.2.9",
    },
    expected: "203.0.113.7",
  },
  {
    name: "accepts IPv6 as the first forwarded address",
    headers: { "x-forwarded-for": "2001:db8::7, 198.51.100.8" },
    expected: "2001:db8::7",
  },
  {
    name: "uses the real-IP header when the other headers are absent",
    headers: { "x-real-ip": "203.0.113.7" },
    expected: "203.0.113.7",
  },
  {
    name: "accepts IPv6 from the real-IP header",
    headers: { "x-real-ip": "::ffff:203.0.113.7" },
    expected: "::ffff:203.0.113.7",
  },
  {
    name: "falls back from an empty Cloudflare header",
    headers: {
      "cf-connecting-ip": " ",
      "x-forwarded-for": "203.0.113.7",
    },
    expected: "203.0.113.7",
  },
  {
    name: "falls back from an invalid Cloudflare header",
    headers: {
      "cf-connecting-ip": "not-an-ip",
      "x-forwarded-for": "203.0.113.7",
    },
    expected: "203.0.113.7",
  },
  {
    name: "uses real-IP when the higher-priority addresses are invalid",
    headers: {
      "cf-connecting-ip": "999.0.0.1",
      "x-forwarded-for": "unknown, 198.51.100.8",
      "x-real-ip": "203.0.113.7",
    },
    expected: "203.0.113.7",
  },
  {
    name: "does not substitute a later proxy for an invalid first forwarded address",
    headers: { "x-forwarded-for": "unknown, 198.51.100.8" },
    expected: "unknown",
  },
  {
    name: "does not substitute a later proxy for an empty first forwarded address",
    headers: { "x-forwarded-for": ", 198.51.100.8" },
    expected: "unknown",
  },
  {
    name: "returns unknown when no IP headers are present",
    headers: {},
    expected: "unknown",
  },
  {
    name: "returns unknown when all IP headers are empty",
    headers: {
      "cf-connecting-ip": " ",
      "x-forwarded-for": " ",
      "x-real-ip": " ",
    },
    expected: "unknown",
  },
  {
    name: "rejects address lists, ports, and hostnames in single-IP headers",
    headers: {
      "cf-connecting-ip": "203.0.113.7, 198.51.100.8",
      "x-forwarded-for": "203.0.113.7:443, 198.51.100.8",
      "x-real-ip": "localhost",
    },
    expected: "unknown",
  },
];

for (const { name, headers, expected } of cases) {
  test(name, () => {
    assert.equal(clientIpFromHeaders(new Headers(headers)), expected);
  });
}
