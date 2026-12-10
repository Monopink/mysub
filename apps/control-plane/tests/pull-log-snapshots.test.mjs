import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import test from "node:test";
import ts from "typescript";

const require = createRequire(import.meta.url);

// Execute the production request handler and KV repository with local service/KV
// bindings, including the cache and error paths. No network or Cloudflare account.
async function compileModule(relativePath) {
  const source = await readFile(new URL(relativePath, import.meta.url), "utf8");
  const { outputText } = ts.transpileModule(source, {
    compilerOptions: {
      module: ts.ModuleKind.CommonJS,
      target: ts.ScriptTarget.ES2022,
    },
  });
  const execute = new Function("require", "module", "exports", outputText);
  return (bindings = {}) => {
    const module = { exports: {} };
    execute(
      (id) => {
        if (Object.hasOwn(bindings, id)) {
          return bindings[id];
        }
        if (id.startsWith("@/") || id === "@opennextjs/cloudflare") {
          throw new Error(`Missing test binding: ${id}`);
        }
        return require(id);
      },
      module,
      module.exports
    );
    return module.exports;
  };
}

const loadEntities = await compileModule("../src/modules/subscription/domain/entities.ts");
const loadRules = await compileModule("../src/modules/subscription/domain/rules.ts");
const loadKeys = await compileModule("../src/modules/subscription/infrastructure/kvKeys.ts");
const loadHttp = await compileModule("../src/modules/subscription/interface/http.ts");
const loadRepository = await compileModule("../src/modules/subscription/infrastructure/kvRepository.ts");
const loadRenderer = await compileModule("../src/modules/subscription/interface/subscriptionRender.ts");
const loadQuery = await compileModule("../src/modules/subscription/application/pullLogs.ts");
const rules = loadRules({
  "@/modules/subscription/domain/entities": loadEntities(),
});
const keys = loadKeys();
const http = loadHttp();
const { queryPullLogs } = loadQuery();

function createResolved() {
  return {
    alias: {
      alias: "phone",
      profileId: "office",
      description: "我的办公手机",
      updatedAt: "2026-12-10T00:00:00.000Z",
    },
    profile: {
      id: "office",
      name: "轻量办公",
      enabled: true,
      target: "clash",
      templateId: "office-config",
      sourceIds: ["airport"],
      converterOptions: {},
      updatedAt: "2026-12-10T00:00:00.000Z",
    },
    template: {
      id: "office-config",
      name: "Office config",
      enabled: true,
      ref: "embedded://base/config/office-clash.ini",
      updatedAt: "2026-12-10T00:00:00.000Z",
    },
    sources: [{
      id: "airport",
      name: "Airport",
      enabled: true,
      url: "https://source.example/sub",
      tags: [],
      updatedAt: "2026-12-10T00:00:00.000Z",
    }],
  };
}

function setup({ resolved = createResolved(), resolveError, convert } = {}) {
  const stored = new Map();
  const background = [];
  let conversions = 0;
  const kv = {
    kvGetJson: async (key) => stored.has(key) ? JSON.parse(stored.get(key)) : null,
    kvSetJson: async (key, value) => { stored.set(key, JSON.stringify(value)); },
    kvScan: async (prefix) => [...stored.keys()].filter((key) => key.startsWith(prefix)),
  };
  const { KvSubscriptionRepository } = loadRepository({
    "@/modules/subscription/domain/rules": rules,
    "@/modules/subscription/infrastructure/kvKeys": keys,
    "@/modules/subscription/infrastructure/kvClient": kv,
  });
  const repository = new KvSubscriptionRepository();
  const { renderAliasSubscription } = loadRenderer({
    "@/modules/subscription/domain/rules": rules,
    "@/modules/subscription/infrastructure/kvKeys": keys,
    "@/modules/subscription/infrastructure/kvClient": kv,
    "@/modules/subscription/interface/http": http,
    "@/modules/subscription/interface/container": {
      getSubscriptionService: () => ({
        resolveAlias: async () => {
          if (resolveError) throw resolveError;
          return resolved;
        },
        appendPullLog: (entry) => repository.appendPullLog(entry),
      }),
    },
    "@opennextjs/cloudflare": {
      getCloudflareContext: async () => ({
        env: {
          CONVERTER_SERVICE: {
            fetch: async (...args) => {
              conversions += 1;
              return convert
                ? convert(...args)
                : new Response("proxies: []\n", {
                    headers: { "content-type": "application/yaml" },
                  });
            },
          },
        },
        ctx: { waitUntil: (promise) => background.push(promise) },
      }),
    },
  });
  return {
    stored,
    background,
    get conversions() { return conversions; },
    request: () => renderAliasSubscription(new Request("https://sub.example/phone", {
      headers: {
        "user-agent": "ClashVerge/2.4.3",
        "cf-connecting-ip": "203.0.113.7",
      },
    }), "phone"),
    logs: () => repository.listPullLogsByDate(rules.dateOnlyIso()),
  };
}

function assertSnapshot(log, status) {
  assert.equal(log.status, status);
  assert.equal(log.alias, "phone");
  assert.equal(log.profileId, "office");
  assert.equal(log.profileName, "轻量办公");
  assert.equal(log.aliasDescription, "我的办公手机");
  assert.equal(log.ip, "203.0.113.7");
  assert.equal(log.ua, "ClashVerge/2.4.3");
}

test("persists request-time names through KV even when edited during conversion", async () => {
  const resolved = createResolved();
  const app = setup({
    resolved,
    convert: async () => {
      resolved.profile.name = "Renamed while downloading";
      resolved.alias.description = "Description edited while downloading";
      return new Response("proxies: []\n");
    },
  });
  assert.equal((await app.request()).status, 200);
  const logs = await app.logs();
  assert.equal(logs.length, 1);
  assertSnapshot(logs[0], 200);
  // Querying after the alias is deleted must still preserve both snapshots.
  const page = queryPullLogs(logs, [], { hideUnmatched: false, limit: 50, offset: 0 });
  assertSnapshot(page.items[0], 200);
});

test("cache hits record the resolved Profile name and description", async () => {
  const app = setup();
  assert.equal((await app.request()).headers.get("x-sub-cache"), "miss");
  assert.equal((await app.request()).headers.get("x-sub-cache"), "hit");
  assert.equal(app.conversions, 1);
  const logs = await app.logs();
  assert.equal(logs.length, 2);
  logs.forEach((log) => assertSnapshot(log, 200));
});

test("stale cache responses retain snapshots while refreshing in the background", async () => {
  const app = setup();
  await app.request();
  const cacheKey = keys.KV_KEYS.subCache("phone");
  const cache = JSON.parse(app.stored.get(cacheKey));
  cache.updatedAtMs = Date.now() - 600_000;
  app.stored.set(cacheKey, JSON.stringify(cache));
  assert.equal((await app.request()).headers.get("x-sub-cache"), "stale");
  await Promise.all(app.background);
  assert.equal(app.background.length, 1);
  const logs = await app.logs();
  assert.equal(logs.length, 2);
  logs.forEach((log) => assertSnapshot(log, 200));
});

test("missing sources still record the resolved identity", async () => {
  const resolved = createResolved();
  resolved.sources = [];
  const app = setup({ resolved });
  assert.equal((await app.request()).status, 400);
  assert.equal(app.conversions, 0);
  const logs = await app.logs();
  assert.equal(logs.length, 1);
  assertSnapshot(logs[0], 400);
});

test("converter HTTP errors retain the resolved identity", async () => {
  const app = setup({ convert: async () => new Response("conversion failed", { status: 502 }) });
  assert.equal((await app.request()).status, 502);
  const [log] = await app.logs();
  assertSnapshot(log, 502);
  assert.match(log.error, /upstream status 502/);
});

test("converter timeouts retain the Profile and description instead of unknown", async () => {
  const app = setup({
    convert: async () => {
      throw Object.assign(new Error("request aborted"), { name: "AbortError" });
    },
  });
  assert.equal((await app.request()).status, 504);
  const [log] = await app.logs();
  assertSnapshot(log, 504);
  assert.match(log.error, /converter request timeout/);
});

test("unexpected errors after resolution retain the known identity", async () => {
  const app = setup({
    convert: async () => { throw new Error("unexpected converter failure"); },
  });
  assert.equal((await app.request()).status, 500);
  const [log] = await app.logs();
  assertSnapshot(log, 500);
});

test("unresolved requests explicitly record empty snapshots", async () => {
  for (const options of [
    { resolved: null },
    { resolveError: new Error("resolution failed") },
  ]) {
    const app = setup(options);
    const response = await app.request();
    assert.equal(response.status, options.resolveError ? 500 : 404);
    const [log] = await app.logs();
    assert.equal(log.profileId, "unknown");
    assert.equal(log.profileName, null);
    assert.equal(log.aliasDescription, null);
  }
});

test("absent descriptions are stored as null without borrowing a later value", async () => {
  const resolved = createResolved();
  resolved.alias.description = "  ";
  const app = setup({ resolved });
  await app.request();
  resolved.alias.description = "Added after the download";
  const logs = await app.logs();
  assert.equal(logs[0].profileName, "轻量办公");
  assert.equal(logs[0].aliasDescription, null);
  const page = queryPullLogs(logs, [resolved.alias], { hideUnmatched: false, limit: 50, offset: 0 });
  assert.equal(page.items[0].aliasDescription, null);
});
