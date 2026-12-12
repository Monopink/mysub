import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import test from "node:test";
import ts from "typescript";

const require = createRequire(import.meta.url);
async function load(path, bindings = {}) {
  const source = await readFile(new URL(path, import.meta.url), "utf8");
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

const rules = await load("../src/modules/subscription/domain/rules.ts");
const keys = await load("../src/modules/subscription/infrastructure/kvKeys.ts");
const { SubscriptionService } = await load("../src/modules/subscription/application/usecases.ts", {
  "@/modules/subscription/domain/rules": rules,
});
async function setup(targets = ["auto", "clash", "surge", "shadowrocket", "mixed"]) {
  const stored = new Map();
  let writes = 0;
  const { KvSubscriptionRepository } = await load("../src/modules/subscription/infrastructure/kvRepository.ts", {
    "@/modules/subscription/domain/rules": rules,
    "@/modules/subscription/infrastructure/kvKeys": keys,
    "@/modules/subscription/infrastructure/kvClient": {
      kvGetJson: async (key) => stored.has(key) ? JSON.parse(stored.get(key)) : null,
      kvSetJson: async (key, value) => { writes++; stored.set(key, JSON.stringify(value)); },
      kvScan: async (prefix) => [...stored.keys()].filter((key) => key.startsWith(prefix)),
    },
  });
  const repository = new KvSubscriptionRepository();
  const service = new SubscriptionService(repository, async () => targets);
  return { stored, repository, service, get writes() { return writes; } };
}

test("target list comes from the converter, including future outputs without a CP registry", async () => {
  let called = 0;
  const { listConverterTargets } = await load("../src/modules/subscription/infrastructure/converterTargets.ts", {
    "@opennextjs/cloudflare": { getCloudflareContext: async () => ({
      env: { CONVERTER_SERVICE: { fetch: async (url, init) => {
        called++;
        assert.equal(new URL(url).pathname, "/targets");
        assert.equal(init.cache, "no-store");
        return Response.json({ items: ["auto", "clash", "futureformat", "shadowrocket", "clash"] });
      } } },
    }) },
  });
  assert.deepEqual(await listConverterTargets(), ["auto", "clash", "futureformat", "shadowrocket"]);
  assert.equal(called, 1);
});

test("unavailable or malformed converter target lists fail without hardcoded fallback", async () => {
  for (const result of [
    null, new Response("down", { status: 503 }),
    Response.json({ items: ["clash"] }),
    Response.json({ items: ["auto", "bad-target"] }),
    Response.json({ items: ["auto", 1] }),
  ]) {
    const { listConverterTargets } = await load("../src/modules/subscription/infrastructure/converterTargets.ts", {
      "@opennextjs/cloudflare": { getCloudflareContext: async () => ({
        env: result ? { CONVERTER_SERVICE: { fetch: async () => result } } : {},
      }) },
    });
    await assert.rejects(listConverterTargets());
  }
});

test("Profile selects any globally supported output independently of Config base declarations", async () => {
  const { service } = await setup(["auto", "clash", "shadowrocket", "futureformat"]);
  await service.upsertTemplate({ id: "rules", ref: "https://example.invalid/rules.ini" });
  for (const target of ["auto", "clash", "shadowrocket", "futureformat"]) {
    const saved = await service.upsertProfile({ id: "office", target, templateId: "rules" });
    assert.equal(saved.target, target);
  }
  await assert.rejects(service.upsertProfile({ id: "office", target: "unsupported" }), /Unsupported converter target/);
  await assert.rejects(service.upsertProfile({ id: "office", target: "AUTO" }), /target must/);
  await assert.rejects(service.upsertProfile({ id: "office", templateId: "missing" }), /template not found/);
});

test("Config save and read never inspect templates or load converter targets", async () => {
  const { repository } = await setup();
  const service = new SubscriptionService(repository, async () => { throw new Error("must not call converter"); });
  const saved = await service.upsertTemplate({ id: "office", name: "Office", ref: "embedded://base/config/office-clash.ini" });
  assert.deepEqual(await service.getTemplate("office"), saved);
  assert.deepEqual(await service.listTemplates(), [saved]);
});

test("reading existing Profiles and Configs preserves data without any KV writes", async () => {
  const app = await setup();
  const config = { id: "office", name: "Office", enabled: true, ref: "embedded://base/config/office-clash.ini", updatedAt: "original" };
  const profile = { id: "office", name: "Office", enabled: true, target: "clash", templateId: config.id, sourceIds: [], converterOptions: {}, updatedAt: "original" };
  app.stored.set(keys.KV_KEYS.template(config.id), JSON.stringify(config));
  app.stored.set(keys.KV_KEYS.profile(profile.id), JSON.stringify(profile));
  const before = new Map(app.stored);
  assert.deepEqual(await app.service.listTemplates(), [config]);
  assert.deepEqual(await app.service.getTemplate(config.id), config);
  assert.deepEqual(await app.service.listProfiles(), [profile]);
  assert.deepEqual(await app.service.getProfile(profile.id), profile);
  assert.equal(await app.service.getProfile("missing"), null);
  assert.equal(await app.service.getTemplate("missing"), null);
  assert.equal(app.writes, 0);
  assert.deepEqual(app.stored, before);
});
