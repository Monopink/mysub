import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import test from "node:test";
import ts from "typescript";

const require = createRequire(import.meta.url);

async function loadRoute(overrides = {}) {
  const calls = [];
  const source = await readFile(
    new URL("../src/app/api/admin/cache/route.ts", import.meta.url),
    "utf8"
  );
  const { outputText } = ts.transpileModule(source, {
    compilerOptions: {
      module: ts.ModuleKind.CommonJS,
      target: ts.ScriptTarget.ES2022,
    },
  });
  const targetsSource = await readFile(
    new URL("../src/modules/subscription/infrastructure/converterTargets.ts", import.meta.url), "utf8",
  );
  const targetsModule = { exports: {} };
  new Function("require", "exports", ts.transpileModule(targetsSource, {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  }).outputText)((id) => id === "@opennextjs/cloudflare" ? {
    getCloudflareContext: async () => ({
      env: { CONVERTER_SERVICE: { fetch: async () => Response.json({
        items: ["auto", "clash", "stash", "quanx"],
        sourceUserAgents: { clash: "clash.meta", stash: "clash.meta", quanx: "Quantumult X" },
      }) } },
    }),
  } : require(id), targetsModule.exports);
  const defaultBindings = {
    "next/server": { NextResponse: { json: (body, init) => Response.json(body, init) } },
    "@/modules/subscription/interface/adminAuth": {
      requireAdminAccess: async (request) => {
        calls.push(["auth", request]);
        return { ok: true, identity: { subject: "admin", email: "admin@example.test" } };
      },
    },
    "@/modules/subscription/interface/container": {
      getSubscriptionService: () => ({
        getSource: async (id) => {
          calls.push(["getSource", id]);
          return id === "source-1"
            ? { id, kind: "subscription", input: "https://feed.example/private?key=hidden" }
            : null;
        },
        getAlias: async (alias) => {
          calls.push(["getAlias", alias]);
          return alias === "alias-1" ? { alias } : null;
        },
      }),
    },
    "@/modules/subscription/infrastructure/sourceCache": {
      getCacheGeneration: async () => "global-token",
      getSourceLastSuccessAt: async () => 1_800_000_000_000,
      invalidateCacheGeneration: async (...args) => {
        calls.push(["invalidate", ...args]);
        return "generation-token";
      },
      readSourceSnapshot: async (_source, headers, globalGeneration) => {
        calls.push(["read", headers.get("user-agent"), globalGeneration]);
        return { sourceId: "source-1", headers };
      },
      loadSourceSnapshot: async (context, validate, options) => {
        calls.push(["load", context, validate, options]);
        assert.equal(await validate("synthetic subscription"), true);
        return { outcome: "new" };
      },
    },
    "@/modules/subscription/interface/subscriptionRender": {
      validateFetchedSubscription: async (body) => body === "synthetic subscription",
    },
    "@/modules/subscription/infrastructure/converterTargets": targetsModule.exports,
  };
  const bindings = { ...defaultBindings, ...overrides };
  const module = { exports: {} };
  new Function("require", "module", "exports", outputText)(
    (id) => {
      if (Object.hasOwn(bindings, id)) return bindings[id];
      return require(id);
    },
    module,
    module.exports
  );
  return { route: module.exports, calls };
}

test("cache POST authenticates before parsing the request body", async () => {
  let parsed = false;
  const { route, calls } = await loadRoute({
    "@/modules/subscription/interface/adminAuth": {
      requireAdminAccess: async () => ({
        ok: false,
        response: Response.json({ error: "unauthorized" }, { status: 401 }),
      }),
    },
  });
  const request = new Request("https://admin.example/api/admin/cache", { method: "POST" });
  request.json = async () => {
    parsed = true;
    throw new Error("body should not be read");
  };
  const response = await route.POST(request);
  assert.equal(response.status, 401);
  assert.equal(parsed, false);
  assert.equal(calls.length, 0);
});

test("cache POST strictly validates scope and requires existing entities", async () => {
  const { route, calls } = await loadRoute();
  const extraField = await route.POST(
    new Request("https://admin.example/api/admin/cache", {
      method: "POST",
      body: JSON.stringify({ scope: "global", unexpected: true }),
    })
  );
  assert.equal(extraField.status, 400);

  const missingAlias = await route.POST(
    new Request("https://admin.example/api/admin/cache", {
      method: "POST",
      body: JSON.stringify({ scope: "alias", id: "missing" }),
    })
  );
  assert.equal(missingAlias.status, 404);
  assert.deepEqual(calls.at(-1), ["getAlias", "missing"]);
});

test("cache invalidation write failures are surfaced as service unavailable", async () => {
  const { route } = await loadRoute({
    "@/modules/subscription/infrastructure/sourceCache": {
      getCacheGeneration: async () => "0",
      getSourceLastSuccessAt: async () => null,
      invalidateCacheGeneration: async () => {
        throw new Error("storage detail must not leak");
      },
      readSourceSnapshot: async () => null,
      loadSourceSnapshot: async () => null,
    },
  });
  const response = await route.POST(
    new Request("https://admin.example/api/admin/cache", {
      method: "POST",
      body: JSON.stringify({ scope: "global" }),
    })
  );
  assert.equal(response.status, 503);
  assert.deepEqual(await response.json(), { error: "cache invalidation failed" });
});

test("alias action invalidates only the existing alias generation", async () => {
  const { route, calls } = await loadRoute();
  const response = await route.POST(
    new Request("https://admin.example/api/admin/cache", {
      method: "POST",
      body: JSON.stringify({ scope: "alias", id: "alias-1" }),
    })
  );
  assert.equal(response.status, 200);
  assert.deepEqual(await response.json(), { scope: "alias", outcome: "invalidated" });
  assert.deepEqual(
    calls.filter(([kind]) => kind === "invalidate"),
    [["invalidate", "alias", "alias-1"]]
  );
});

test("source action refreshes effective source UA variants without invalidating the snapshot", async (t) => {
  const previousDefault = process.env.SUB_SOURCE_UA_DEFAULT;
  const previousClash = process.env.SUB_SOURCE_UA_TARGET_CLASH;
  const previousStash = process.env.SUB_SOURCE_UA_TARGET_STASH;
  process.env.SUB_SOURCE_UA_DEFAULT = "default-fetcher";
  process.env.SUB_SOURCE_UA_TARGET_CLASH = "clash-fetcher";
  process.env.SUB_SOURCE_UA_TARGET_STASH = "default-fetcher";
  try {
    const { route, calls } = await loadRoute();
    const response = await route.POST(
      new Request("https://admin.example/api/admin/cache", {
        method: "POST",
        body: JSON.stringify({ scope: "source", id: "source-1" }),
      })
    );
    assert.equal(response.status, 200);
    assert.deepEqual(await response.json(), {
      scope: "source",
      id: "source-1",
      outcome: "refreshed",
      refreshedVariants: 2,
      lastSuccessAt: 1_800_000_000_000,
    });
    const operations = calls.filter(([kind]) => kind !== "auth");
    assert.deepEqual(operations[0], ["getSource", "source-1"]);
    assert.ok(operations.every(([kind]) => kind !== "invalidate"));
    assert.deepEqual(
      operations.filter(([kind]) => kind === "read").map(([, ua]) => ua),
      ["clash-fetcher", "default-fetcher"]
    );
    assert.equal(operations.filter(([kind]) => kind === "load").length, 2);
  } finally {
    if (previousDefault === undefined) delete process.env.SUB_SOURCE_UA_DEFAULT;
    else process.env.SUB_SOURCE_UA_DEFAULT = previousDefault;
    if (previousClash === undefined) delete process.env.SUB_SOURCE_UA_TARGET_CLASH;
    else process.env.SUB_SOURCE_UA_TARGET_CLASH = previousClash;
    if (previousStash === undefined) delete process.env.SUB_SOURCE_UA_TARGET_STASH;
    else process.env.SUB_SOURCE_UA_TARGET_STASH = previousStash;
  }
});

test("source refresh uses converter default headers when no override is configured", async (t) => {
  for (const key of ["SUB_SOURCE_UA_DEFAULT", "SUB_SOURCE_UA_TARGET_CLASH",
    "SUB_SOURCE_UA_TARGET_STASH", "SUB_SOURCE_UA_TARGET_QUANX"]) {
    const previous = process.env[key];
    delete process.env[key];
    t.after(() => { if (previous !== undefined) process.env[key] = previous; });
  }
  const { route, calls } = await loadRoute();
  const response = await route.POST(new Request("https://admin.example/api/admin/cache", {
    method: "POST",
    body: JSON.stringify({ scope: "source", id: "source-1" }),
  }));
  assert.equal(response.status, 200);
  assert.deepEqual(calls.filter(([kind]) => kind === "read").map(([, ua]) => ua),
    ["clash.meta", "Quantumult X"]);
  assert.ok(calls.filter(([kind]) => kind === "load")
    .every(([, , , options]) => options.force && options.requireWrite));
});
test("source refresh failure returns a safe outcome without source details", async () => {
  const { route } = await loadRoute({
    "@/modules/subscription/infrastructure/sourceCache": {
      getCacheGeneration: async () => "global-token",
      getSourceLastSuccessAt: async () => null,
      invalidateCacheGeneration: async () => "source-token",
      readSourceSnapshot: async () => ({ sourceId: "source-1" }),
      loadSourceSnapshot: async () => ({ outcome: "auth" }),
    },
  });
  const response = await route.POST(
    new Request("https://admin.example/api/admin/cache", {
      method: "POST",
      body: JSON.stringify({ scope: "source", id: "source-1" }),
    })
  );
  assert.equal(response.status, 502);
  assert.deepEqual(await response.json(), {
    error: "source refresh failed",
    outcome: "auth",
    refreshedVariants: 0,
  });
});

test("source cache status authenticates and checks that the source exists", async () => {
  const { route } = await loadRoute();
  const response = await route.GET(
    new Request("https://admin.example/api/admin/cache?scope=source&id=source-1")
  );
  assert.equal(response.status, 200);
  assert.deepEqual(await response.json(), { lastSuccessAt: 1_800_000_000_000 });
});
