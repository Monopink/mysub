import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import test from "node:test";
import ts from "typescript";

const require = createRequire(import.meta.url);

async function load(relativePath, bindings = {}) {
  const source = await readFile(new URL(relativePath, import.meta.url), "utf8");
  const { outputText } = ts.transpileModule(source, {
    compilerOptions: {
      module: ts.ModuleKind.CommonJS,
      target: ts.ScriptTarget.ES2022,
    },
  });
  const module = { exports: {} };
  new Function("require", "module", "exports", outputText)(
    (id) => {
      if (Object.hasOwn(bindings, id)) return bindings[id];
      if (id.startsWith("@/") || id === "next/server") {
        throw new Error(`Missing test binding: ${id}`);
      }
      return require(id);
    },
    module,
    module.exports
  );
  return module.exports;
}

let validate = async () => Response.json({});
const sourceAdmin = await load("../src/modules/subscription/interface/adminSources.ts", {
  "next/server": { NextResponse: { json: (body, init) => Response.json(body, init) } },
  "@opennextjs/cloudflare": {
    getCloudflareContext: async () => ({
      env: { CONVERTER_SERVICE: { fetch: (...args) => validate(...args) } },
    }),
  },
});

const exampleSourceInput = "socks://proxy.example:1080#Example-Node";

function legacySource(overrides = {}) {
  return {
    id: "direct-node",
    name: "Direct node",
    enabled: true,
    kind: "node",
    input: exampleSourceInput,
    tags: ["main", " legacy "],
    updatedAt: "2026-12-23T00:00:00.000Z",
    nodeName: "legacy override",
    ...overrides,
  };
}

test("admin Source projection preserves typed input and tags and removes stale fields", () => {
  const stored = legacySource();
  const projected = sourceAdmin.adminSource(stored);

  assert.equal(projected.input, stored.input);
  assert.equal(projected.input.endsWith("#Example-Node"), true);
  assert.deepEqual(projected, {
    id: stored.id,
    name: stored.name,
    enabled: stored.enabled,
    kind: "node",
    input: stored.input,
    tags: stored.tags,
    updatedAt: stored.updatedAt,
  });
});

test("Source writes preserve URI fragments, type and normalized tags", async () => {
  const input = legacySource().input;
  const parsed = await sourceAdmin.readSourceWrite(
    new Request("https://admin.example/api", {
      method: "POST",
      body: JSON.stringify({
        name: "  Direct node  ",
        enabled: true,
        kind: "node",
        input: ` ${input} `,
        tags: [" main ", "", "main", "media"],
      }),
    })
  );

  assert.deepEqual(parsed, {
    name: "Direct node",
    enabled: true,
    kind: "node",
    input,
    tags: ["main", "media"],
  });
});

test("Source write validation returns safe field errors", async () => {
  const invalidRequests = [
    [null, "source request must be a JSON object"],
    [{ name: " ", enabled: true, kind: "node", input: exampleSourceInput, tags: [] }, "source name is required"],
    [{ name: "Direct node", enabled: "true", kind: "node", input: exampleSourceInput, tags: [] }, "source enabled must be a boolean"],
    [{ name: "Direct node", enabled: true, kind: "unknown", input: exampleSourceInput, tags: [] }, "source kind must be node or subscription"],
    [{ name: "Direct node", enabled: true, kind: "node", input: " ", tags: [] }, "source input is required"],
    [{ name: "Direct node", enabled: true, kind: "node", input: exampleSourceInput, tags: "main" }, "source tags must be an array of strings"],
  ];

  for (const [body, expectedError] of invalidRequests) {
    const result = await sourceAdmin.readSourceWrite(
      new Request("https://admin.example/api", {
        method: "POST",
        body: JSON.stringify(body),
      })
    );
    assert.deepEqual(result, { error: expectedError });
  }

  const malformed = await sourceAdmin.readSourceWrite(
    new Request("https://admin.example/api", { method: "POST", body: "{" })
  );
  assert.deepEqual(malformed, { error: "source request must contain valid JSON" });
});

function createAdminBindings(service) {
  return {
    "next/server": { NextResponse: { json: (body, init) => Response.json(body, init) } },
    "@/modules/subscription/interface/container": {
      getSubscriptionService: () => service,
    },
    "@/modules/subscription/interface/adminAuth": {
      requireAdminAccess: async () => ({ ok: true, identity: { subject: "admin", email: "admin@example.com" } }),
    },
    "@/modules/subscription/interface/adminIds": {
      generateEntityId: () => "source_generated",
    },
    "@/modules/subscription/interface/adminSources": sourceAdmin,
  };
}

test("Source list and detail APIs preserve typed fields and omit legacy fields", async () => {
  const stored = legacySource();
  const service = {
    listSources: async () => [stored],
    getSource: async () => stored,
  };
  const collection = await load("../src/app/api/admin/sources/route.ts", createAdminBindings(service));
  const item = await load("../src/app/api/admin/sources/[sourceId]/route.ts", createAdminBindings(service));

  const listResponse = await collection.GET(new Request("https://admin.example/api"));
  const itemResponse = await item.GET(new Request("https://admin.example/api"), {
    params: Promise.resolve({ sourceId: stored.id }),
  });

  const listBody = await listResponse.json();
  const itemBody = await itemResponse.json();
  assert.deepEqual(listBody, { items: [sourceAdmin.adminSource(stored)] });
  assert.deepEqual(itemBody, sourceAdmin.adminSource(stored));
  assert.equal(JSON.stringify(listBody).includes("legacy override"), false);
  assert.equal("nodeName" in itemBody, false);
});

test("Source create and update preserve typed fields and submitted URI fragment", async () => {
  const input = legacySource().input;
  const writes = [];
  const service = {
    upsertSource: async (input) => {
      writes.push(input);
      return legacySource(input);
    },
    getSource: async () => legacySource(),
  };
  const collection = await load("../src/app/api/admin/sources/route.ts", createAdminBindings(service));
  const item = await load("../src/app/api/admin/sources/[sourceId]/route.ts", createAdminBindings(service));
  const request = () => new Request("https://admin.example/api", {
    method: "POST",
    body: JSON.stringify({ name: "Direct node", enabled: true, kind: "node", input, tags: ["main"] }),
  });

  const createResponse = await collection.POST(request());
  const updateResponse = await item.PUT(
    new Request("https://admin.example/api", {
      method: "PUT",
      body: JSON.stringify({ name: "Renamed node", enabled: false, kind: "node", input, tags: ["backup", "direct"] }),
    }),
    { params: Promise.resolve({ sourceId: "direct-node" }) }
  );

  assert.equal(createResponse.status, 201);
  assert.equal((await createResponse.json()).input, input);
  assert.equal(updateResponse.status, 200);
  assert.equal((await updateResponse.json()).input, input);
  assert.equal(writes[0].input, input);
  assert.equal(writes[1].input, input);
  assert.equal(writes[0].kind, "node");
  assert.deepEqual(writes[0].tags, ["main"]);
  assert.deepEqual(writes[1].tags, ["backup", "direct"]);
  assert.equal("nodeName" in writes[0], false);
});

test("invalid input is sent by body to Rust and cannot be saved", async (testContext) => {
  testContext.after(() => { validate = async () => Response.json({}); });
  const input = "https://proxy.example/path?credential=synthetic";
  validate = async (address, init) => {
    assert.equal(address, "https://converter.internal/source/validate");
    assert.equal(init.method, "POST");
    assert.deepEqual(JSON.parse(init.body), { kind: "node", input });
    return Response.json({ error: input }, { status: 400 });
  };
  const collection = await load("../src/app/api/admin/sources/route.ts", createAdminBindings({
    upsertSource: async () => { assert.fail("invalid input was saved"); },
  }));
  const response = await collection.POST(new Request("https://admin.example/api", {
    method: "POST",
    body: JSON.stringify({ name: "Node", enabled: true, kind: "node", input, tags: [] }),
  }));
  assert.equal(response.status, 400);
  assert.deepEqual(await response.json(), { error: "invalid node URI", details: { field: "input" } });
});

test("authenticated single-node preview returns only the redacted summary allowlist", async (testContext) => {
  testContext.after(() => { validate = async () => Response.json({}); });
  const input = "socks5://proxy.example:1080#Node";
  validate = async (address, init) => {
    assert.equal(address, "https://converter.internal/source/validate");
    assert.deepEqual(JSON.parse(init.body), { kind: "node", input });
    return Response.json({
      protocol: "SOCKS5",
      host: "proxy.example",
      port: 1080,
      authenticated: true,
      tls: false,
      remark: "Node token=remark-secret",
      username: "must-not-return",
      raw: input,
    });
  };
  const route = await load("../src/app/api/admin/sources/preview/route.ts", {
    "next/server": { NextResponse: { json: (body, init) => Response.json(body, init) } },
    "@/modules/subscription/interface/adminAuth": {
      requireAdminAccess: async () => ({ ok: true, identity: { subject: "admin" } }),
    },
    "@/modules/subscription/interface/adminSources": sourceAdmin,
  });
  const response = await route.POST(new Request("https://admin.example/api", {
    method: "POST",
    body: JSON.stringify({ kind: "node", input }),
  }));

  assert.equal(response.status, 200);
  assert.equal(response.headers.get("cache-control"), "no-store");
  assert.deepEqual(await response.json(), {
    protocol: "SOCKS5",
    address: "proxy.example",
    port: 1080,
    authenticated: true,
    tls: false,
    remark: "Node token=[redacted]",
  });
});

test("single-node preview hides raw and encoded credential-bearing URI remarks", async (testContext) => {
  testContext.after(() => { validate = async () => Response.json({}); });
  const route = await load("../src/app/api/admin/sources/preview/route.ts", {
    "next/server": { NextResponse: { json: (body, init) => Response.json(body, init) } },
    "@/modules/subscription/interface/adminAuth": {
      requireAdminAccess: async () => ({ ok: true }),
    },
    "@/modules/subscription/interface/adminSources": sourceAdmin,
  });
  const marker = "PREVIEW_URI_SENTINEL";
  const node = `http://fixture-user:${marker}@proxy.example:8080`;
  const uriRemarks = [
    `Copied ${node}`,
    `Copied ${encodeURIComponent(node)} (100% working)`,
    "Imported vmess://opaque-fixture-payload",
  ];
  for (const [remark, expected] of [
    ...uriRemarks.map((remark) => [remark, "[redacted]"]),
    ["家庭代理 100%", "家庭代理 100%"],
  ]) {
    const input = `${node}#${encodeURIComponent(remark)}`;
    validate = async (_address, init) => {
      assert.deepEqual(JSON.parse(init.body), { kind: "node", input });
      return Response.json({
        protocol: "HTTP", host: "proxy.example", port: 8080,
        authenticated: true, tls: false, remark,
      });
    };
    const response = await route.POST(new Request("https://admin.example/api", {
      method: "POST",
      body: JSON.stringify({ kind: "node", input }),
    }));
    assert.equal(response.status, 200);
    const text = await response.text();
    assert.equal(text.includes(marker), false);
    assert.doesNotMatch(text, /fixture-user|opaque-fixture-payload/);
    assert.equal(JSON.parse(text).remark, expected);
  }
});

test("single-node preview rejects other kinds and malformed converter summaries safely", async (testContext) => {
  testContext.after(() => { validate = async () => Response.json({}); });
  const route = await load("../src/app/api/admin/sources/preview/route.ts", {
    "next/server": { NextResponse: { json: (body, init) => Response.json(body, init) } },
    "@/modules/subscription/interface/adminAuth": {
      requireAdminAccess: async () => ({ ok: true, identity: { subject: "admin" } }),
    },
    "@/modules/subscription/interface/adminSources": sourceAdmin,
  });
  const send = (body) => route.POST(new Request("https://admin.example/api", {
    method: "POST",
    body: JSON.stringify(body),
  }));

  const subscription = await send({ kind: "subscription", input: "https://feed.example/token=secret" });
  assert.equal(subscription.status, 400);
  assert.deepEqual(await subscription.json(), {
    error: "only single-node sources can be previewed",
    details: null,
  });

  validate = async () => Response.json({
    protocol: "HTTP",
    host: "proxy.example",
    port: 70000,
    authenticated: false,
    tls: false,
    remark: "bad",
  });
  const malformed = await send({ kind: "node", input: exampleSourceInput });
  assert.equal(malformed.status, 422);
  assert.deepEqual(await malformed.json(), {
    error: "source preview unavailable",
    details: null,
  });

  validate = async () => Response.json({ error: "credential=converter-secret" }, { status: 400 });
  const rejected = await send({ kind: "node", input: exampleSourceInput });
  assert.equal(rejected.status, 422);
  assert.equal(JSON.stringify(await rejected.json()).includes("converter-secret"), false);
});

test("single-node preview checks admin auth before calling the converter", async (testContext) => {
  testContext.after(() => { validate = async () => Response.json({}); });
  validate = async () => { assert.fail("unauthenticated preview reached the converter"); };
  const route = await load("../src/app/api/admin/sources/preview/route.ts", {
    "next/server": { NextResponse: { json: (body, init) => Response.json(body, init) } },
    "@/modules/subscription/interface/adminAuth": {
      requireAdminAccess: async () => ({
        ok: false,
        response: Response.json({ error: "unauthorized" }, { status: 401 }),
      }),
    },
    "@/modules/subscription/interface/adminSources": sourceAdmin,
  });
  const response = await route.POST(new Request("https://admin.example/api", {
    method: "POST",
    body: JSON.stringify({ kind: "node", input: exampleSourceInput }),
  }));
  assert.equal(response.status, 401);
});

test("Source admin APIs reject unauthenticated requests before reading or writing source data", async () => {
  let reads = 0;
  let writes = 0;
  const service = {
    listSources: async () => { reads += 1; return []; },
    upsertSource: async () => { writes += 1; throw new Error("must not be reached"); },
  };
  const bindings = createAdminBindings(service);
  bindings["@/modules/subscription/interface/adminAuth"] = {
    requireAdminAccess: async () => ({
      ok: false,
      response: Response.json({ error: "unauthorized" }, { status: 401 }),
    }),
  };
  const collection = await load("../src/app/api/admin/sources/route.ts", bindings);

  const getResponse = await collection.GET(new Request("https://admin.example/api"));
  const postResponse = await collection.POST(new Request("https://admin.example/api", {
    method: "POST",
    body: JSON.stringify({
      name: "Direct node",
      enabled: true,
      kind: "node",
      input: exampleSourceInput,
      tags: [],
    }),
  }));

  assert.equal(getResponse.status, 401);
  assert.equal(postResponse.status, 401);
  assert.equal(reads, 0);
  assert.equal(writes, 0);
});

test("unexpected Source storage errors return generic 500 responses", async () => {
  const service = {
    upsertSource: async () => {
      throw new Error("storage failed with sensitive source URL");
    },
  };
  const collection = await load("../src/app/api/admin/sources/route.ts", createAdminBindings(service));
  const originalError = console.error;
  console.error = () => {};
  try {
    const response = await collection.POST(
      new Request("https://admin.example/api", {
        method: "POST",
        body: JSON.stringify({
          name: "Direct node",
          enabled: true,
          kind: "node",
          input: legacySource().input,
          tags: [],
        }),
      })
    );

    assert.equal(response.status, 500);
    assert.deepEqual(await response.json(), {
      error: "failed to create source",
      details: null,
    });
  } finally {
    console.error = originalError;
  }
});
