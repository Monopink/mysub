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

const sourceAdmin = await load("../src/modules/subscription/interface/adminSources.ts", {
  "next/server": { NextResponse: { json: (body, init) => Response.json(body, init) } },
});

const exampleSourceUrl = "socks://proxy.example:1080#Example-Node";

function legacySource(overrides = {}) {
  return {
    id: "direct-node",
    name: "Direct node",
    enabled: true,
    url: exampleSourceUrl,
    updatedAt: "2026-12-23T00:00:00.000Z",
    tags: ["legacy"],
    nodeName: "legacy override",
    ...overrides,
  };
}

test("admin Source projection preserves the full URL and removes stale fields", () => {
  const stored = legacySource();
  const projected = sourceAdmin.adminSource(stored);

  assert.equal(projected.url, stored.url);
  assert.equal(projected.url.endsWith("#Example-Node"), true);
  assert.deepEqual(projected, {
    id: stored.id,
    name: stored.name,
    enabled: stored.enabled,
    url: stored.url,
    updatedAt: stored.updatedAt,
  });
});

test("Source writes preserve URL fragments and normalize surrounding whitespace", async () => {
  const url = legacySource().url;
  const parsed = await sourceAdmin.readSourceWrite(
    new Request("https://admin.example/api", {
      method: "POST",
      body: JSON.stringify({ name: "  Direct node  ", enabled: true, url: ` ${url} ` }),
    })
  );

  assert.deepEqual(parsed, { name: "Direct node", enabled: true, url });
});

test("Source write validation returns safe field errors", async () => {
  const invalidRequests = [
    [null, "source request must be a JSON object"],
    [{ name: " ", enabled: true, url: exampleSourceUrl }, "source name is required"],
    [{ name: "Direct node", enabled: "true", url: exampleSourceUrl }, "source enabled must be a boolean"],
    [{ name: "Direct node", enabled: true, url: "not a URL" }, "source URL is invalid"],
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

test("Source list and detail APIs omit legacy fields from stored records", async () => {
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
  assert.equal(JSON.stringify(itemBody).includes("legacy"), false);
});

test("Source create and update preserve the submitted URL fragment", async () => {
  const url = legacySource().url;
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
    body: JSON.stringify({ name: "Direct node", enabled: true, url }),
  });

  const createResponse = await collection.POST(request());
  const updateResponse = await item.PUT(
    new Request("https://admin.example/api", {
      method: "PUT",
      body: JSON.stringify({ name: "Renamed node", enabled: false, url }),
    }),
    { params: Promise.resolve({ sourceId: "direct-node" }) }
  );

  assert.equal(createResponse.status, 201);
  assert.equal((await createResponse.json()).url, url);
  assert.equal(updateResponse.status, 200);
  assert.equal((await updateResponse.json()).url, url);
  assert.equal(writes[0].url, url);
  assert.equal(writes[1].url, url);
  assert.equal("tags" in writes[0], false);
  assert.equal("nodeName" in writes[0], false);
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
          url: legacySource().url,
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
