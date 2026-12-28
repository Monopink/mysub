import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import test from "node:test";
import ts from "typescript";

const require = createRequire(import.meta.url);

async function loadSourceCache(kv) {
  const source = await readFile(
    new URL("../src/modules/subscription/infrastructure/sourceCache.ts", import.meta.url),
    "utf8"
  );
  const { outputText } = ts.transpileModule(source, {
    compilerOptions: {
      module: ts.ModuleKind.CommonJS,
      target: ts.ScriptTarget.ES2022,
    },
  });
  const module = { exports: {} };
  new Function("require", "module", "exports", outputText)(
    (id) => {
      if (id === "@opennextjs/cloudflare") {
        return { getCloudflareContext: async () => ({ env: { MYSUB_KV: kv } }) };
      }
      if (id === "@/modules/subscription/infrastructure/kvClient") {
        return { assertKvSchema: async () => {} };
      }
      if (id.startsWith("@/")) throw new Error(`Missing test binding: ${id}`);
      return require(id);
    },
    module,
    module.exports
  );
  return module.exports;
}

function simulatedKv() {
  const values = new Map();
  const writes = [];
  return {
    values,
    writes,
    async get(key) {
      return values.get(key) ?? null;
    },
    async put(key, value, options) {
      values.set(key, value);
      writes.push({ key, value, options });
    },
  };
}

const source = {
  id: "source-1",
  name: "Example",
  enabled: true,
  kind: "subscription",
  input: "https://upstream.example/list?token=secret",
  tags: ["main"],
  updatedAt: "2026-12-01T00:00:00.000Z",
};

test("cache policy mirrors subscription cache environment and returns fresh objects", async () => {
  const cache = await loadSourceCache(simulatedKv());
  const first = cache.getCachePolicy();
  const second = cache.getCachePolicy();
  assert.deepEqual(first, { freshMs: 300_000, staleMs: 3_600_000, ttlSeconds: 3_600 + 120 });
  assert.notEqual(first, second);

  process.env.SUB_CACHE_FRESH_SECONDS = "900";
  process.env.SUB_CACHE_STALE_SECONDS = "30";
  try {
    assert.deepEqual(cache.getCachePolicy(), {
      freshMs: 900_000,
      staleMs: 900_000,
      ttlSeconds: 1020,
    });
  } finally {
    delete process.env.SUB_CACHE_FRESH_SECONDS;
    delete process.env.SUB_CACHE_STALE_SECONDS;
  }
});

test("canonical digest and header variants have stable isolated identities", async () => {
  const kv = simulatedKv();
  const cache = await loadSourceCache(kv);
  assert.equal(await cache.cacheDigest({ b: 2, a: { y: 1, x: 0 } }), await cache.cacheDigest({ a: { x: 0, y: 1 }, b: 2 }));
  const first = await cache.readSourceSnapshot(source, new Headers({ "x-region": "a" }), "g0");
  const second = await cache.readSourceSnapshot(source, new Headers({ "x-region": "b" }), "g0");
  assert.notEqual(first.key, second.key);
  assert.equal(await cache.getCacheGeneration("source", source.id), "0");
});

test("source cache reads and writes through the MYSUB_KV binding", async () => {
  const kv = simulatedKv();
  const cache = await loadSourceCache(kv);
  const generation = await cache.invalidateCacheGeneration("global");
  assert.equal(await cache.getCacheGeneration("global"), generation);
  assert.equal(kv.values.size, 1);
  assert.equal(kv.writes.length, 1);
});

test("validated refresh keeps source generation stable across header variants", async (t) => {
  const kv = simulatedKv();
  const cache = await loadSourceCache(kv);
  let now = 1_000_000;
  t.mock.method(Date, "now", () => now);
  let calls = 0;
  t.mock.method(globalThis, "fetch", async (_input, init) => {
    calls += 1;
    assert.equal(init.cache, "no-store");
    assert.equal(init.headers.get("x-fetch-variant"), "alpha");
    assert.equal(init.headers.has("authorization"), false);
    return new Response("valid source", {
      headers: { "content-type": "text/plain", etag: '"v1"' },
    });
  });
  const headers = new Headers({ "x-fetch-variant": "alpha" });
  const globalGeneration = await cache.getCacheGeneration("global");
  const initial = await cache.readSourceSnapshot(source, headers, globalGeneration);
  const loaded = await cache.loadSourceSnapshot(initial, (body) => body === "valid source");
  assert.equal(loaded.snapshot.state, "fresh");
  assert.equal(loaded.outcome, "new");
  assert.equal(loaded.snapshot.body, "valid source");
  assert.equal(calls, 1);
  assert.equal(kv.writes.length, 2); // snapshot and last-success timestamp

  const oldVariant = await cache.readSourceSnapshot(
    source,
    new Headers({ "x-fetch-variant": "beta" }),
    globalGeneration
  );
  assert.equal(oldVariant.snapshot, null);
  assert.equal(oldVariant.sourceGeneration, initial.sourceGeneration);
  assert.ok(kv.writes.every(({ value }) => !value.includes("secret")));

  now += 301_000;
  const refreshed = await cache.readSourceSnapshot(source, headers, globalGeneration);
  assert.equal(refreshed.snapshot.state, "stale");
  const refreshedResult = await cache.loadSourceSnapshot(refreshed, () => true);
  assert.equal(refreshedResult.snapshot.body, "valid source");
  assert.equal(refreshedResult.outcome, "new");
  assert.equal(calls, 2);
  assert.equal(
    (await cache.readSourceSnapshot(source, new Headers({ "x-fetch-variant": "beta" }), globalGeneration))
      .sourceGeneration,
    initial.sourceGeneration
  );
});

test("invalid transient body falls back to an unexpired valid snapshot", async (t) => {
  const cache = await loadSourceCache(simulatedKv());
  let now = 2_000_000;
  t.mock.method(Date, "now", () => now);
  let body = "good";
  t.mock.method(globalThis, "fetch", async () => new Response(body));
  const context = await cache.readSourceSnapshot(
    source,
    new Headers(),
    await cache.getCacheGeneration("global")
  );
  const saved = await cache.loadSourceSnapshot(context, (value) => value === "good");
  now += 301_000;
  body = "bad";
  const staleContext = await cache.readSourceSnapshot(
    source,
    new Headers(),
    await cache.getCacheGeneration("global")
  );
  assert.equal(staleContext.snapshot.state, "stale");
  const fallback = await cache.loadSourceSnapshot(staleContext, (value) => value === "good", {
    force: true,
  });
  assert.equal(fallback.snapshot.body, saved.snapshot.body);
  assert.equal(fallback.snapshot.state, "stale");
});

test("authentication failure advances source generation and drops the fallback", async (t) => {
  const cache = await loadSourceCache(simulatedKv());
  let now = 3_000_000;
  t.mock.method(Date, "now", () => now);
  t.mock.method(globalThis, "fetch", async () => new Response("denied", { status: 403 }));
  const context = await cache.readSourceSnapshot(
    source,
    new Headers(),
    await cache.getCacheGeneration("global")
  );
  const result = await cache.loadSourceSnapshot(context, () => true);
  assert.equal(result.snapshot, null);
  assert.notEqual(await cache.getCacheGeneration("source", source.id), "0");
});

test("generation change during validation prevents a late snapshot write", async (t) => {
  const kv = simulatedKv();
  const cache = await loadSourceCache(kv);
  t.mock.method(globalThis, "fetch", async () => new Response("late"));
  const context = await cache.readSourceSnapshot(
    source,
    new Headers(),
    await cache.getCacheGeneration("global")
  );
  const pending = cache.loadSourceSnapshot(context, async () => {
    await cache.invalidateCacheGeneration("global");
    return true;
  });
  const result = await pending;
  assert.equal(result.snapshot, null);
  assert.equal(kv.writes.some(({ key }) => key.startsWith("cache:source:")), false);
});

test("missing KV does not act as the initial cache generation", async () => {
  const cache = await loadSourceCache(undefined);
  await assert.rejects(cache.getCacheGeneration("global"), /storage unavailable/);
  await assert.rejects(cache.readSourceSnapshot(source, new Headers(), "0"), /storage unavailable/);
});

test("source commits stay ordered when the older KV write is blocked", async (t) => {
  const kv = simulatedKv();
  const cache = await loadSourceCache(kv);
  const context = await cache.readSourceSnapshot(source, new Headers(), "0");
  let calls = 0;
  t.mock.method(globalThis, "fetch", async () => new Response(++calls === 1 ? "older" : "newer"));
  const onOlderWrite = Promise.withResolvers();
  const finishOlderWrite = Promise.withResolvers();
  const validatedNewer = Promise.withResolvers();
  const put = kv.put.bind(kv);
  t.mock.method(kv, "put", async (key, value, options) => {
    if (key === context.key && JSON.parse(value).body === "older") {
      onOlderWrite.resolve();
      await finishOlderWrite.promise;
    }
    await put(key, value, options);
  });
  const older = cache.loadSourceSnapshot(context, () => true);
  await onOlderWrite.promise;
  const newer = cache.loadSourceSnapshot(context, () => {
    validatedNewer.resolve();
    return true;
  });
  await validatedNewer.promise;
  await new Promise((resolve) => setImmediate(resolve));
  finishOlderWrite.resolve();
  await Promise.all([older, newer]);
  assert.deepEqual(kv.writes.filter(({ key }) => key === context.key)
    .map(({ value }) => JSON.parse(value).body), ["older", "newer"]);
  assert.equal((await cache.readSourceSnapshot(source, new Headers(), "0")).snapshot.body, "newer");
});

test("temporary auth revocation write failures fence the old generation", async (t) => {
  const kv = simulatedKv();
  const cache = await loadSourceCache(kv);
  const context = await cache.readSourceSnapshot(source, new Headers(), "0");
  let authStatus = 200;
  let denyGenerationWrite = true;
  const put = kv.put.bind(kv);
  t.mock.method(console, "error", () => {});
  t.mock.method(kv, "put", async (key, value, options) => {
    if (denyGenerationWrite && key.startsWith("cache:generation:")) throw new Error("KV unavailable");
    await put(key, value, options);
  });
  t.mock.method(globalThis, "fetch", async () => new Response("old", { status: authStatus }));
  await cache.loadSourceSnapshot(context, () => true);
  const cached = await cache.readSourceSnapshot(source, new Headers(), "0");
  authStatus = 401;
  assert.equal((await cache.loadSourceSnapshot(cached, () => true, { force: true })).outcome, "auth");
  assert.equal((await cache.loadSourceSnapshot(cached, () => true)).snapshot, null);
  await assert.rejects(cache.getCacheGeneration("source", source.id), /KV unavailable/);
  denyGenerationWrite = false;
  assert.notEqual(await cache.getCacheGeneration("source", source.id), "0");
  assert.equal((await cache.readSourceSnapshot(source, new Headers(), "0")).snapshot, null);
});
