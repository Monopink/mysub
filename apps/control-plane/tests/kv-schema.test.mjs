import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import test from "node:test";
import ts from "typescript";

const require = createRequire(import.meta.url);

async function load(relativePath, bindings) {
  const source = await readFile(new URL(relativePath, import.meta.url), "utf8");
  const { outputText } = ts.transpileModule(source, {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  });
  const module = { exports: {} };
  new Function("require", "module", "exports", outputText)((id) => {
    if (Object.hasOwn(bindings, id)) return bindings[id];
    if (id.startsWith("@/") || id === "@opennextjs/cloudflare") throw new Error(`Missing binding: ${id}`);
    return require(id);
  }, module, module.exports);
  return module.exports;
}

async function fixture(marker) {
  const values = new Map();
  if (marker !== undefined) values.set("meta:version", JSON.stringify(marker));
  const calls = [];
  const kv = {
    get: async (key) => { calls.push(["get", key]); return values.get(key) ?? null; },
    put: async (key, value) => { calls.push(["put", key]); values.set(key, value); },
    delete: async (key) => { calls.push(["delete", key]); values.delete(key); },
    list: async () => ({ keys: [], list_complete: true }),
  };
  const keys = await load("../src/modules/subscription/infrastructure/kvKeys.ts", {});
  const client = await load("../src/modules/subscription/infrastructure/kvClient.ts", {
    "@opennextjs/cloudflare": { getCloudflareContext: async () => ({ env: { MYSUB_KV: kv } }) },
    "@/modules/subscription/infrastructure/kvKeys": keys,
  });
  const rules = await load("../src/modules/subscription/domain/rules.ts", {});
  const { KvSubscriptionRepository } = await load("../src/modules/subscription/infrastructure/kvRepository.ts", {
    "@/modules/subscription/domain/rules": rules,
    "@/modules/subscription/infrastructure/kvKeys": keys,
    "@/modules/subscription/infrastructure/kvClient": client,
  });
  return { client, calls, values, repository: new KvSubscriptionRepository() };
}

test("KV reads, writes, deletes, and scans fail closed for missing, legacy, malformed, and unknown schema markers", async () => {
  for (const marker of [undefined, { schema_version: "1.0.0" }, { wrong: true }, { schema_version: "9.0.0" }]) {
    const { client, calls } = await fixture(marker);
    await assert.rejects(client.kvGetJson("alias:phone"), /KV_SCHEMA_MISMATCH: expected 2\.0\.0/);
    await assert.rejects(client.kvSetJson("alias:phone", {}), /KV_SCHEMA_MISMATCH/);
    await assert.rejects(client.kvDelete("alias:phone"), /KV_SCHEMA_MISMATCH/);
    await assert.rejects(client.kvScan("alias:"), /KV_SCHEMA_MISMATCH/);
    assert.equal(calls.some(([method, key]) => method !== "get" && key !== "meta:version"), false);
  }
});

test("schema marker can be read for health and current-schema operations proceed", async () => {
  const { client, calls } = await fixture({ schema_version: "2.0.0" });
  assert.deepEqual(await client.kvGetJson("meta:version"), { schema_version: "2.0.0" });
  await client.kvSetJson("alias:phone", { alias: "phone" });
  assert.deepEqual(calls, [
    ["get", "meta:version"],
    ["get", "meta:version"],
    ["put", "alias:phone"],
  ]);
});

test("health rejects a missing marker instead of initializing production KV", async () => {
  const { calls, repository } = await fixture(undefined);
  await assert.rejects(repository.ensureSchemaVersion(), /KV_SCHEMA_MISMATCH/);
  assert.deepEqual(calls, [["get", "meta:version"]]);
});
