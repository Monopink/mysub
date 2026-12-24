import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import test from "node:test";
import ts from "typescript";

const require = createRequire(import.meta.url);
const SHADOWROCKET_UA =
  "Shadowrocket/3378 CFNetwork/3826.600.41.2.1 Darwin/24.6.0 iPhone11,8";
const SHADOWROCKET_CONFIG =
  "mode: rule\nproxies:\n  - {name: test, type: ss, server: node.example, port: 443}\nrules:\n  - MATCH,PROXY\n";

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
const loadDiagnostics = await compileModule("../src/modules/subscription/interface/conversionDiagnostics.ts");
const loadAliasRoute = await compileModule("../src/app/[alias]/route.ts");
const loadMitmAdmin = await compileModule("../src/app/api/admin/aliases/[alias]/quantumult-x/route.ts");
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
      target: "auto",
      templateId: "office-config",
      sourceIds: ["airport"],
      converterOptions: {},
      updatedAt: "2026-12-10T00:00:00.000Z",
    },
    template: {
      id: "office-config",
      name: "Office config",
      enabled: true,
      ref: "embedded://base/config/office.ini",
      updatedAt: "2026-12-10T00:00:00.000Z",
    },
    sources: [{
      id: "airport",
      name: "Airport",
      enabled: true,
      url: "https://source.example/sub",
      updatedAt: "2026-12-10T00:00:00.000Z",
    }],
  };
}

function setup({ resolved = createResolved(), resolveError, convert, select, revision = () => "a".repeat(32) } = {}) {
  const stored = new Map();
  const background = [];
  let conversions = 0;
  const kv = {
    kvGetJson: async (key) => stored.has(key) ? JSON.parse(stored.get(key)) : null,
    kvSetJson: async (key, value) => { stored.set(key, JSON.stringify(value)); },
    kvDelete: async (key) => { stored.delete(key); },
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
    "@/modules/subscription/domain/entities": loadEntities(),
    "@/modules/subscription/infrastructure/kvKeys": keys,
    "@/modules/subscription/infrastructure/kvClient": kv,
    "@/modules/subscription/interface/http": http,
    "@/modules/subscription/interface/conversionDiagnostics": loadDiagnostics(),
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
              const [input, init = {}] = args;
              const url = new URL(input);
              if (url.pathname === "/target/resolve") {
                if (select) return select(...args);
                // Converter contract fixture; matching/version tests live in Rust.
                const identified = new Map([
                  ["ClashVerge/2.4.3", { target: "clash", clientName: "Clash Verge", clientVersion: "2.4.3" }],
                  [SHADOWROCKET_UA, { target: "shadowrocket", clientName: "Shadowrocket", clientVersion: "3378" }],
                  ["Quantumult X/1.5.0", { target: "quanx", clientName: "Quantumult X", clientVersion: "1.5.0" }],
                ]).get(new Headers(args[1].headers).get("user-agent"));
                const automatic = url.searchParams.get("target") === "auto";
                const target = automatic ? identified?.target : url.searchParams.get("target");
                const identity = { clientName: identified?.clientName ?? null, clientVersion: identified?.clientVersion ?? null };
                if (!target) return Response.json({ ...identity, error: "Invalid target!" }, { status: 400 });
                return Response.json({ ...identity, target,
                  targetSource: automatic ? "user-agent" : "fixed",
                  surgeVersion: target === "surge" ? Number(url.searchParams.get("ver") ?? "3") : null,
                  clashNewName: target === "clash" ? true : null,
                  sourceUserAgent: target === "surge" ? "Surge" : "clash.meta",
                  conversionRevision: revision(),
                });
              }
              conversions += 1;
              const managed = init.method === "POST" ? JSON.parse(init.body) : null;
              const conversionUrl = new URL(url);
              if (managed) conversionUrl.search = managed.query;
              const result = convert
                ? await convert(conversionUrl.toString(), init, managed, url.toString())
                : new Response("proxies: []\n", {
                    headers: { "content-type": "application/yaml" },
                  });
              const headers = new Headers(result.headers);
              if (!headers.has("x-sub-conversion-revision")) {
                headers.set("x-sub-conversion-revision", revision());
              }
              return new Response(result.body, { status: result.status, headers });
            },
          },
        },
        ctx: { waitUntil: (promise) => background.push(promise) },
      }),
    },
  });
  return {
    stored,
    repository,
    background,
    get conversions() { return conversions; },
    request: (ua = "ClashVerge/2.4.3", url = "https://sub.example/phone", headers = {}) => renderAliasSubscription(new Request(url, {
      headers: {
        "user-agent": ua,
        "cf-connecting-ip": "203.0.113.7",
        ...headers,
      },
    }), "phone"),
    logs: () => repository.listPullLogsByDate(rules.dateOnlyIso()),
  };
}

test("the same Alias delivers MITM only in full Quantumult X output and bypasses the KV body cache", async () => {
  const credentials = { passphrase: " fixture=only ", p12: " opaque:p12+/= " };
  const resolved = createResolved();
  const calls = [];
  let conversionFails = false;
  const fixture = setup({
    resolved,
    convert: (url, init, managed, serviceUrl) => {
      calls.push({ url: serviceUrl, init });
      if (conversionFails) return new Response(credentials.p12, { status: 500 });
      if (JSON.parse(init.body).quanxMitm) return new Response(credentials.passphrase);
      return new Response(new URL(url).searchParams.get("list") === "true" ? "node fixture" : "template fixture");
    },
  });
  const aliasUrl = "https://sub.example/phone";
  const fullUrl = `${aliasUrl}?target=quanx&list=false`;
  const initial = await fixture.request(undefined, fullUrl);
  assertNoAliasDiagnostics(initial);
  assert.equal(await initial.text(), "template fixture");
  const fullCacheKey = keys.KV_KEYS.subCache("phone", "quanx", false);
  const originalCache = fixture.stored.get(fullCacheKey);
  assert.ok(originalCache);
  resolved.alias.quanxMitm = { ...credentials, updatedAt: resolved.alias.updatedAt };

  const response = await fixture.request(undefined, fullUrl);
  assert.equal(response.status, 200);
  assert.equal(await response.text(), credentials.passphrase);
  assert.equal(response.headers.get("cache-control"), "private, no-store");
  assertNoAliasDiagnostics(response);
  assert.equal(calls[1].url, "https://converter.internal/sub");
  assert.equal(calls[1].init.method, "POST");
  assert.equal(new Headers(calls[1].init.headers).get("x-subscription-url"), aliasUrl);
  const posted = JSON.parse(calls[1].init.body);
  assert.deepEqual(posted.quanxMitm, credentials);
  assert.equal(new URLSearchParams(posted.query).get("list"), "false");

  const auto = await fixture.request("Quantumult X/1.5.0", aliasUrl);
  assert.equal(await auto.text(), credentials.passphrase);
  assert.equal(calls[2].init.method, "POST");
  const nodes = await fixture.request(undefined, `${aliasUrl}?target=quanx&list=true`);
  assert.equal(await nodes.text(), "node fixture");
  assert.equal(calls[3].init.method, "POST");
  assert.equal(JSON.parse(calls[3].init.body).quanxMitm, undefined);
  const otherTarget = await fixture.request(undefined, `${aliasUrl}?target=clash&list=false`);
  assert.equal(await otherTarget.text(), "template fixture");
  assert.equal(calls[4].init.method, "POST");
  assert.equal(JSON.parse(calls[4].init.body).quanxMitm, undefined);
  assert.equal(fixture.stored.get(fullCacheKey), originalCache);
  assert.ok(![...fixture.stored.values()].join("").includes(credentials.passphrase));
  conversionFails = true;
  const failed = await fixture.request(undefined, fullUrl);
  await assertOpaqueFailure(failed);
  assert.equal(fixture.conversions, 6);
  assert.ok(!JSON.stringify(await fixture.logs()).includes(credentials.p12));
  delete resolved.alias.quanxMitm;
  const cleared = await fixture.request(undefined, fullUrl);
  assertNoAliasDiagnostics(cleared);
  assert.equal(await cleared.text(), "template fixture");
});

test("alias admin preserves the MITM pair without including secrets in alias reads", async () => {
  const { repository } = setup();
  await repository.upsertAlias({ alias: "phone", profileId: "office" });
  const route = loadMitmAdmin({
    "@/modules/subscription/domain/rules": rules,
    "@/modules/subscription/interface/adminAuth": { requireAdminAccess: async () => ({ ok: true }) },
    "@/modules/subscription/interface/container": { getSubscriptionService: () => repository },
  });
  async function call(method, body) {
    const request = new Request("https://sub.example/api/admin/aliases/phone/quantumult-x", {
      method,
      headers: { "content-type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const response = await route[method](request, { params: Promise.resolve({ alias: "phone" }) });
    return { status: response.status, ...(await response.json()) };
  }
  assert.deepEqual(await call("GET"), { status: 200, updatedAt: null });
  assert.equal((await call("PUT", { passphrase: "bad\nline", p12: "YWJj" })).status, 400);
  assert.equal((await call("PUT", { passphrase: "fixture-only" })).status, 400);
  assert.equal((await call("PUT", { passphrase: "fixture-only", p12: "a".repeat(128 * 1024 + 1) })).status, 400);
  const saved = await call("PUT", { passphrase: "fixture-only", p12: "YWJj" });
  assert.equal(saved.status, 200);
  assert.deepEqual(await call("GET"), saved);
  assert.equal(route.POST, undefined);
  const replacement = { passphrase: " fixture=second ", p12: " opaque:p12+/= " };
  const replaced = await call("PUT", replacement);
  assert.deepEqual(replaced, { status: 200, updatedAt: replaced.updatedAt });
  assert.ok(replaced.updatedAt);
  await repository.upsertAlias({ alias: "phone", profileId: "home" });
  const record = await repository.getAlias("phone");
  assert.equal(record.profileId, "home");
  assert.deepEqual(record.quanxMitm, { ...replacement, updatedAt: replaced.updatedAt });
  const [listed] = await repository.listAliases();
  assert.deepEqual(Object.keys(listed).sort(), ["alias", "description", "profileId", "quanxMitmUpdatedAt", "updatedAt"]);
  assert.equal((await call("DELETE")).updatedAt, null);
  assert.deepEqual(await call("GET"), { status: 200, updatedAt: null });
  assert.equal((await repository.getAlias("phone")).quanxMitm, undefined);
});

function assertSnapshot(log, status) {
  assert.equal(log.status, status);
  assert.equal(log.alias, "phone");
  assert.equal(log.profileId, "office");
  assert.equal(log.profileName, "轻量办公");
  assert.equal(log.aliasDescription, "我的办公手机");
  assert.equal(log.ip, "203.0.113.7");
  assert.equal(log.ua, "ClashVerge/2.4.3");
  assert.equal(log.configId, "office-config");
  assert.equal(log.configName, "Office config");
  assert.equal(log.requestedTarget, "auto");
  assert.equal(log.target, "clash");
  assert.equal(log.targetSource, "user-agent");
  assert.equal(log.nodeList, false);
}

function assertNoAliasDiagnostics(response) {
  assert.equal(response.headers.get("x-request-id"), null);
  assert.equal(response.headers.get("x-sub-cache"), null);
  for (const name of [
    "x-sub-error-code",
    "x-sub-error-stage",
    "x-sub-error-source-group",
    "x-sub-error-source-index",
    "x-sub-error-upstream-status",
    "x-sub-ruleset-total",
    "x-sub-ruleset-inline",
    "x-sub-ruleset-fetch-ok",
    "x-sub-ruleset-fetch-fail",
    "x-sub-ruleset-fail-sample",
    "x-sub-conversion-revision",
    "x-sub-target",
  ]) {
    assert.equal(response.headers.get(name), null, `unexpected public header: ${name}`);
  }
}

async function assertOpaqueFailure(response, status = 500, body = "") {
  assert.equal(response.status, status);
  assert.equal(await response.text(), body);
  assert.equal(response.headers.get("cache-control"), "no-store");
  assertNoAliasDiagnostics(response);
}

test("unsupported alias methods use the same opaque failure response", async () => {
  const route = loadAliasRoute({
    "@/modules/subscription/interface/subscriptionRender": {
      renderAliasSubscription: async () => new Response("subscription config"),
      aliasFailureResponse: () => new Response(null, {
        status: 500,
        headers: { "cache-control": "no-store", "content-length": "0" },
      }),
    },
  });
  for (const method of ["HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"]) {
    await assertOpaqueFailure(await route[method]());
  }
});

test("request target/list overrides Profile without exposing source or Config overrides", async () => {
  const resolved = createResolved();
  resolved.profile.target = "clash";
  resolved.profile.converterOptions = { list: true, rename: "HK@Hong Kong" };
  const calls = [];
  const app = setup({ resolved, convert: async (input, init) => {
    const url = new URL(input);
    calls.push({
      params: url.searchParams,
      headers: new Headers(init.headers),
      body: JSON.parse(init.body),
    });
    return new Response(url.searchParams.get("list") === "true" ? "node list" : "full config");
  } });
  const url = "https://sub.example/phone?target=quanx&list=false&url=https://bad.example/sub&config=https://bad.example/config";
  assert.equal(await (await app.request("unmapped-client", url, {
    "x-subscription-url": "https://bad.example/spoof",
  })).text(), "full config");
  assert.equal(calls[0].params.get("target"), "quanx");
  assert.equal(calls[0].params.get("list"), "false");
  assert.equal(calls[0].params.has("url"), false);
  assert.deepEqual(calls[0].body.sources, [{
    url: resolved.sources[0].url,
  }]);
  assert.equal(calls[0].body.sourceUserAgent, "clash.meta");
  assert.equal(calls[0].params.get("config"), resolved.template.ref);
  assert.equal(calls[0].params.get("rename"), "HK@Hong Kong");
  assert.equal(calls[0].headers.get("x-subscription-url"), "https://sub.example/phone");
  assert.equal(resolved.profile.target, "clash");
  assert.deepEqual(resolved.profile.converterOptions, { list: true, rename: "HK@Hong Kong" });
  const [log] = await app.logs();
  assert.equal(log.requestedTarget, "quanx");
  assert.equal(log.target, "quanx");
  assert.equal(log.targetSource, "fixed");
  assert.equal(log.nodeList, false);
});

test("one alias isolates node-list and full-config caches and snapshots on hits", async () => {
  const resolved = createResolved();
  resolved.profile.target = "quanx";
  const app = setup({ resolved, convert: async (input) => {
    return new Response(new URL(input).searchParams.get("list") === "true" ? "nodes" : "config");
  } });
  for (const list of [false, true, false, true]) {
    const response = await app.request("unmapped-client", `https://sub.example/phone?target=quanx&list=${list}`);
    assert.equal(await response.text(), list ? "nodes" : "config");
    assertNoAliasDiagnostics(response);
  }
  assert.equal(app.conversions, 2);
  assert.ok(app.stored.has(keys.KV_KEYS.subCache("phone", "quanx", false)));
  assert.ok(app.stored.has(keys.KV_KEYS.subCache("phone", "quanx", true)));
  const logs = await app.logs();
  assert.equal(logs.filter((log) => log.nodeList === true).length, 2);
  assert.equal(logs.filter((log) => log.nodeList === false).length, 2);
  assert.ok(logs.every((log) => log.target === "quanx" && log.configName === "Office config"));
});

test("alias query supports Auto and inherits saved node-list mode when absent", async () => {
  const resolved = createResolved();
  resolved.profile.target = "quanx";
  resolved.profile.converterOptions.list = true;
  const app = setup({ resolved, convert: async (input) => {
    const params = new URL(input).searchParams;
    assert.equal(params.get("target"), "shadowrocket");
    assert.equal(params.get("list"), "true");
    return new Response("nodes");
  } });
  assert.equal((await app.request(SHADOWROCKET_UA, "https://sub.example/phone?target=auto")).status, 200);
  const [log] = await app.logs();
  assert.equal(log.requestedTarget, "auto");
  assert.equal(log.targetSource, "user-agent");
  assert.equal(log.target, "shadowrocket");
  assert.equal(log.nodeList, true);
  await assertOpaqueFailure(
    await app.request("unknown-client", "https://sub.example/phone?target=auto"),
    400,
    "Invalid target!"
  );
  assert.equal(app.conversions, 1);
});

test("invalid or ambiguous public overrides fail before conversion", async () => {
  for (const query of ["list=maybe", "list=", "list=true&list=false", "target=quanx&target=clash"]) {
    const app = setup();
    await assertOpaqueFailure(await app.request(undefined, `https://sub.example/phone?${query}`), 400);
    assert.equal(app.conversions, 0);
    const [log] = await app.logs();
    assert.equal(log.status, 400);
    assert.equal(log.configName, "Office config");
    assert.equal(log.target, null);
  }
  const app = setup({ select: async (input) => {
    assert.equal(new URL(input).searchParams.get("target"), "unsupported");
    return Response.json({ error: "Invalid target!" }, { status: 400 });
  } });
  await assertOpaqueFailure(
    await app.request(undefined, "https://sub.example/phone?target=unsupported"),
    400,
    "Invalid target!"
  );
  assert.equal(app.conversions, 0);
});

test("origin-dependent output cannot reuse another host's cached node resource URL", async () => {
  const resolved = createResolved();
  resolved.profile.target = "quanx";
  const app = setup({ resolved, convert: async (_input, init) => {
    return new Response(new Headers(init.headers).get("x-subscription-url"));
  } });
  assert.equal(await (await app.request()).text(), "https://sub.example/phone");
  assertNoAliasDiagnostics(await app.request());
  const second = await app.request(undefined, "https://another.example/phone");
  assertNoAliasDiagnostics(second);
  assert.equal(await second.text(), "https://another.example/phone");
  assert.equal(app.conversions, 2);
});

test("persists request-time names through KV even when edited during conversion", async () => {
  const resolved = createResolved();
  const app = setup({
    resolved,
    convert: async () => {
      resolved.profile.name = "Renamed while downloading";
      resolved.alias.description = "Description edited while downloading";
      resolved.template.name = "Config renamed while downloading";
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

test("one alias dispatches by UA with separate caches and actual target snapshots", async () => {
  const calls = [];
  const app = setup({ convert: async (input, init) => {
    const url = new URL(input);
    calls.push({ target: url.searchParams.get("target"), version: url.searchParams.get("ver"),
      sourceUa: JSON.parse(init.body).sourceUserAgent });
    return new Response(url.searchParams.get("target") === "clash" ? "proxies: []" : SHADOWROCKET_CONFIG);
  }});
  assertNoAliasDiagnostics(await app.request());
  const rocket = await app.request(SHADOWROCKET_UA);
  assertNoAliasDiagnostics(rocket);
  assert.equal(rocket.headers.get("vary"), "User-Agent");
  assert.match(rocket.headers.get("cache-control"), /no-store/);
  assertNoAliasDiagnostics(await app.request());
  assert.equal(await rocket.text(), SHADOWROCKET_CONFIG);
  assertNoAliasDiagnostics(await app.request(SHADOWROCKET_UA));
  assert.deepEqual(calls, [
    { target: "clash", version: null, sourceUa: "clash.meta" },
    { target: "shadowrocket", version: null, sourceUa: "clash.meta" },
  ]);
  const logs = await app.logs();
  const rocketLogs = logs.filter((log) => log.target === "shadowrocket");
  assert.equal(rocketLogs.length, 2);
  assert.ok(rocketLogs.every((log) => log.targetSource === "user-agent"));
  assert.ok(rocketLogs.every((log) => log.clientName === "Shadowrocket"));
  assert.ok(rocketLogs.every((log) => log.clientVersion === "3378"));
  assert.ok(logs.every((log) => log.requestedTarget === "auto"));
  assert.ok(logs.every((log) => log.configName === "Office config"));
});

test("explicit Shadowrocket serves YAML regardless of UA", async () => {
  const resolved = createResolved();
  resolved.profile.target = "shadowrocket";
  const app = setup({ resolved, convert: async (input) => {
    assert.equal(new URL(input).searchParams.get("target"), "shadowrocket");
    return new Response(SHADOWROCKET_CONFIG);
  }});
  assert.equal((await app.request("Mozilla/5.0")).status, 200);
  const [log] = await app.logs();
  assert.equal(log.target, "shadowrocket");
  assert.equal(log.requestedTarget, "shadowrocket");
  assert.equal(log.targetSource, "fixed");
});

test("explicit mixed remains a node subscription for Shadowrocket clients", async () => {
  const resolved = createResolved();
  resolved.profile.target = "mixed";
  const app = setup({ resolved, convert: async (input) => {
    assert.equal(new URL(input).searchParams.get("target"), "mixed");
    return new Response("node subscription");
  } });
  assert.equal(await (await app.request(SHADOWROCKET_UA)).text(), "node subscription");
  const [log] = await app.logs();
  assert.equal(log.target, "mixed");
  assert.equal(log.requestedTarget, "mixed");
  assert.equal(log.targetSource, "fixed");
  assert.equal(log.clientName, "Shadowrocket");
});

test("Config template declarations do not gate globally supported outputs", async () => {
  const resolved = createResolved();
  const app = setup({ resolved });
  await app.request();
  assert.equal((await app.request(SHADOWROCKET_UA)).status, 200);
  assert.equal(app.conversions, 2);
  const logs = await app.logs();
  const log = logs.find((item) => item.target === "shadowrocket");
  assert.equal(log.configName, "Office config");
});

test("fixed Surge defaults to version 3 and is never overridden by Shadowrocket UA", async () => {
  const resolved = createResolved();
  resolved.profile.target = "surge";
  const calls = [];
  const app = setup({ resolved, convert: async (input) => {
    const url = new URL(input);
    calls.push([url.searchParams.get("target"), url.searchParams.get("ver")]);
    return new Response(url.searchParams.get("target"));
  } });
  assert.equal(await (await app.request("Mozilla/5.0")).text(), "surge");
  assert.equal(await (await app.request(SHADOWROCKET_UA)).text(), "surge");
  assertNoAliasDiagnostics(await app.request("Mozilla/5.0"));
  assertNoAliasDiagnostics(await app.request(SHADOWROCKET_UA));
  assert.deepEqual(calls, [["surge", "3"]]);
  const logs = await app.logs();
  assert.ok(logs.every((log) => log.target === "surge" && log.targetSource === "fixed"));
  assert.ok(logs.every((log) => log.requestedTarget === "surge"));
});

test("conversion errors retain the attempted target without changing formats", async () => {
  const app = setup({ convert: async () => new Response("base failed", { status: 500 }) });
  await assertOpaqueFailure(await app.request(SHADOWROCKET_UA));
  assert.equal(app.conversions, 1);
  const [log] = await app.logs();
  assert.equal(log.target, "shadowrocket");
  assert.equal(log.requestedTarget, "auto");
  assert.equal(log.targetSource, "user-agent");
  assert.ok(!app.stored.has(keys.KV_KEYS.subCache("phone", "shadowrocket")));
});

test("Shadowrocket does not reuse alias-only or mixed caches", async () => {
  const config = SHADOWROCKET_CONFIG;
  const app = setup({ convert: async () => new Response(config) });
  for (const cacheKey of ["cache:sub:phone", keys.KV_KEYS.subCache("phone", "mixed")]) {
    app.stored.set(cacheKey, JSON.stringify({
      schemaVersion: 1, signature: "old", body: "old node-only output", updatedAtMs: Date.now(),
    }));
  }
  const response = await app.request(SHADOWROCKET_UA);
  assertNoAliasDiagnostics(response);
  assert.equal(await response.text(), config);
  assert.equal(app.conversions, 1);
  assert.ok(app.stored.has(keys.KV_KEYS.subCache("phone", "shadowrocket")));
  const [log] = await app.logs();
  assert.equal(log.target, "shadowrocket");
  assert.equal(log.resultBytes, new TextEncoder().encode(config).length);
});

test("fixed and Auto Shadowrocket invalidate cached INI after the output contract changes", async () => {
  for (const target of ["auto", "shadowrocket"]) {
    const resolved = createResolved();
    resolved.profile.target = target;
    const app = setup({ resolved, convert: async () => new Response(SHADOWROCKET_CONFIG) });
    await app.request(SHADOWROCKET_UA);
    const key = keys.KV_KEYS.subCache("phone", "shadowrocket");
    const cache = JSON.parse(app.stored.get(key));
    // Reconstruct the previous signature, with all persisted inputs unchanged.
    cache.signature = cache.signature.split("\n")
      .filter((line) => !line.startsWith("conversionRevision=")).join("\n");
    cache.body = "[General]\n[Proxy]\n[Rule]\n";
    app.stored.set(key, JSON.stringify(cache));
    const refreshed = await app.request(SHADOWROCKET_UA);
    assertNoAliasDiagnostics(refreshed);
    assert.equal(await refreshed.text(), SHADOWROCKET_CONFIG);
    assert.equal(app.conversions, 2);
    assertNoAliasDiagnostics(await app.request(SHADOWROCKET_UA));
    const logs = await app.logs();
    assert.ok(logs.every((log) => log.target === "shadowrocket" && log.requestedTarget === target));
  }
});

test("Config changes invalidate a previously cached representation", async () => {
  const resolved = createResolved();
  const app = setup({ resolved });
  await app.request();
  resolved.template.updatedAt = "2026-12-12T00:00:00.000Z";
  assertNoAliasDiagnostics(await app.request());
  assert.equal(app.conversions, 2);
});

test("cache hits record the resolved Profile name and description", async () => {
  const app = setup();
  assertNoAliasDiagnostics(await app.request());
  assertNoAliasDiagnostics(await app.request());
  assert.equal(app.conversions, 1);
  const logs = await app.logs();
  assert.equal(logs.length, 2);
  logs.forEach((log) => assertSnapshot(log, 200));
});

test("successful alias responses preserve subscription info and filter internal headers", async () => {
  const subscriptionUserInfo = "upload=123; download=456; total=789";
  const app = setup({
    convert: async () => new Response("profile config", {
      headers: {
        "content-type": "application/yaml",
        "subscription-userinfo": subscriptionUserInfo,
        "x-request-id": "converter-request",
        "x-sub-cache": "internal-cache-state",
        "x-sub-ruleset-total": "4",
        "x-sub-ruleset-fail-sample": "internal.example",
      },
    }),
  });
  const first = await app.request();
  assert.equal(first.status, 200);
  assert.equal(await first.text(), "profile config");
  assert.equal(first.headers.get("content-type"), "application/yaml");
  assert.equal(first.headers.get("vary"), "User-Agent");
  assert.equal(first.headers.get("subscription-userinfo"), subscriptionUserInfo);
  assertNoAliasDiagnostics(first);
  const second = await app.request();
  assert.equal(second.status, 200);
  assert.equal(await second.text(), "profile config");
  assert.equal(second.headers.get("subscription-userinfo"), subscriptionUserInfo);
  assertNoAliasDiagnostics(second);
  assert.equal(app.conversions, 1);
});

test("stale cache responses retain snapshots while refreshing in the background", async () => {
  const app = setup();
  await app.request();
  const cacheKey = keys.KV_KEYS.subCache("phone", "clash");
  const cache = JSON.parse(app.stored.get(cacheKey));
  cache.updatedAtMs = Date.now() - 600_000;
  app.stored.set(cacheKey, JSON.stringify(cache));
  assertNoAliasDiagnostics(await app.request());
  await Promise.all(app.background);
  assert.equal(app.background.length, 1);
  const logs = await app.logs();
  assert.equal(logs.length, 2);
  logs.forEach((log) => assertSnapshot(log, 200));
});

test("converter revisions invalidate full configurations and node lists", async () => {
  let revision = "a".repeat(32);
  const app = setup({ revision: () => revision });
  const nodes = "https://sub.example/phone?list=true";
  assertNoAliasDiagnostics(await app.request());
  assertNoAliasDiagnostics(await app.request(undefined, nodes));
  revision = "b".repeat(32);
  assertNoAliasDiagnostics(await app.request());
  assertNoAliasDiagnostics(await app.request(undefined, nodes));
  assertNoAliasDiagnostics(await app.request(undefined, nodes));
  assert.equal(app.conversions, 4);
});

test("partial results and revision mismatches never replace a complete configuration", async () => {
  const revision = "a".repeat(32);
  let headers = { "x-sub-conversion-revision": revision };
  const app = setup({
    revision: () => revision,
    convert: async () => new Response("configuration", { headers }),
  });
  assert.equal((await app.request()).status, 200);
  const key = keys.KV_KEYS.subCache("phone", "clash");
  const entry = JSON.parse(app.stored.get(key));
  entry.updatedAtMs = Date.now() - 600_000;
  const previous = JSON.stringify(entry);
  app.stored.set(key, previous);
  headers = { "x-sub-conversion-revision": revision, "x-sub-ruleset-fetch-fail": "1" };
  assertNoAliasDiagnostics(await app.request());
  await Promise.all(app.background);
  assert.equal(app.stored.get(key), previous);
  app.stored.delete(key);
  await assertOpaqueFailure(await app.request());
  assert.equal(app.stored.has(key), false);
  headers = { "x-sub-conversion-revision": "b".repeat(32) };
  await assertOpaqueFailure(await app.request());
  assert.equal(app.stored.has(key), false);
});

test("missing sources still record the resolved identity", async () => {
  const resolved = createResolved();
  resolved.sources = [];
  const app = setup({ resolved });
  await assertOpaqueFailure(await app.request(), 400);
  assert.equal(app.conversions, 0);
  const logs = await app.logs();
  assert.equal(logs.length, 1);
  assertSnapshot(logs[0], 400);
});

test("converter HTTP errors retain the resolved identity", async () => {
  const app = setup({ convert: async () => new Response("conversion failed", {
    status: 502,
    headers: {
      "x-sub-error-code": "SOURCE_HTTP_ERROR",
      "x-sub-error-stage": "fetch",
      "x-sub-error-source-group": "main",
      "x-sub-error-source-index": "1",
      "x-sub-error-upstream-status": "500",
    },
  }) });
  const response = await app.request();
  await assertOpaqueFailure(response);
  const [log] = await app.logs();
  assertSnapshot(log, 500);
  assert.equal(log.error, "Source returned an HTTP error (500)");
  assert.equal(log.diagnostic.code, "SOURCE_HTTP_ERROR");
  assert.equal(log.diagnostic.converterStatus, 502);
  assert.equal(log.diagnostic.upstreamStatus, 500);
  assert.equal(log.diagnostic.sourceId, "airport");
  assert.equal(log.diagnostic.sourceName, "Airport");
  assert.equal(log.diagnostic.sourceHost, "source.example");
  assert.equal(log.diagnostic.sourcePort, undefined);
  assert.ok(log.requestId);
});

test("converter 4xx statuses are preserved while only Invalid target text is exposed", async () => {
  const invalidTargetApp = setup({
    convert: async () => new Response("Invalid target!", { status: 400 }),
  });
  await assertOpaqueFailure(await invalidTargetApp.request(), 400, "Invalid target!");
  assertSnapshot((await invalidTargetApp.logs())[0], 400);

  const otherClientErrorApp = setup({
    convert: async () => new Response("internal converter details", { status: 422 }),
  });
  await assertOpaqueFailure(await otherClientErrorApp.request(), 422);
  assertSnapshot((await otherClientErrorApp.logs())[0], 422);
});

test("diagnostic headers preserve only validated fields", () => {
  const { conversionFailureFromHeaders } = loadDiagnostics();
  const sources = createResolved().sources;
  const missingStatus = conversionFailureFromHeaders(new Headers({
    "x-sub-error-code": "SOURCE_HTTP_ERROR",
    "x-sub-error-stage": "fetch",
    "x-sub-error-source-group": "main",
    "x-sub-error-source-index": "1",
  }), sources);
  assert.equal(missingStatus.pullDiagnostic.code, "SOURCE_HTTP_ERROR");
  assert.equal(missingStatus.pullDiagnostic.sourceId, "airport");
  assert.equal(missingStatus.pullDiagnostic.upstreamStatus, undefined);

  const invalidFields = conversionFailureFromHeaders(new Headers({
    "x-sub-error-code": "UNRECOGNIZED_ERROR",
    "x-sub-error-stage": "unknown-stage",
    "x-sub-error-source-group": "unknown-group",
    "x-sub-error-source-index": "0",
    "x-sub-error-upstream-status": "not-a-status",
  }), sources);
  assert.equal(invalidFields.pullDiagnostic.code, "CONVERSION_FAILED");
  assert.equal(invalidFields.pullDiagnostic.stage, "convert");
  assert.equal(invalidFields.pullDiagnostic.sourceId, undefined);
  assert.equal(invalidFields.pullDiagnostic.sourceIndex, undefined);
  assert.equal(invalidFields.pullDiagnostic.sourceGroup, undefined);
  assert.equal(invalidFields.pullDiagnostic.upstreamStatus, undefined);
});

test("converter timeouts retain the Profile and description instead of unknown", async () => {
  const app = setup({
    convert: async () => {
      throw Object.assign(new Error("request aborted"), { name: "AbortError" });
    },
  });
  await assertOpaqueFailure(await app.request());
  const [log] = await app.logs();
  assertSnapshot(log, 500);
  assert.equal(log.error, "Alias conversion timed out");
});

test("pull-log error messages use alias terminology", () => {
  const { conversionMessage } = loadDiagnostics();
  const messages = [
    conversionMessage("INVALID_REQUEST"),
    conversionMessage("ALIAS_NOT_FOUND"),
    conversionMessage("CONVERSION_FAILED"),
    conversionMessage("CONVERTER_TIMEOUT"),
    conversionMessage("DELIVERY_FAILED"),
  ];

  assert.equal(messages[1], "Alias was not found");
  for (const message of messages) {
    assert.doesNotMatch(message, /subscription/i);
  }
});

test("unexpected errors after resolution retain the known identity", async () => {
  const app = setup({
    convert: async () => { throw new Error("unexpected converter failure"); },
  });
  await assertOpaqueFailure(await app.request());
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
    const status = options.resolved === null ? 404 : 500;
    await assertOpaqueFailure(response, status, status === 404 ? "Not Found" : "");
    const [log] = await app.logs();
    assert.equal(log.status, status);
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


test("a fixed target ignores recognized UA while still recording client identity", async () => {
  const resolved = createResolved();
  resolved.profile.target = "clash";
  const app = setup({ resolved });
  assert.equal((await app.request(SHADOWROCKET_UA)).status, 200);
  const [log] = await app.logs();
  assert.equal(log.target, "clash");
  assert.equal(log.requestedTarget, "clash");
  assert.equal(log.targetSource, "fixed");
  assert.equal(log.clientName, "Shadowrocket");
});

test("Auto rejects unknown UA before cache lookup", async () => {
  const app = setup();
  assert.equal((await app.request()).status, 200);
  await assertOpaqueFailure(await app.request("Mozilla/5.0"), 400, "Invalid target!");
  assert.equal(app.conversions, 1);
  const log = (await app.logs()).find((log) => log.status === 400);
  assert.equal(log.target, null);
  assert.equal(log.targetSource, null);
  assert.equal(log.requestedTarget, "auto");
  assert.equal(log.configName, "Office config");
  assert.equal(log.error, "Target resolution failed");
  assert.equal((await app.request(SHADOWROCKET_UA)).status, 200);
});

test("control plane honors Rust resolution and isolates detected Surge versions", async () => {
  const resolved = createResolved();
  const versions = [];
  const app = setup({ resolved,
    select: async (input, init) => {
      const url = new URL(input);
      assert.equal(url.searchParams.get("target"), "auto");
      const version = new Headers(init.headers).get("user-agent") === "opaque-client-v3" ? 3 : 4;
      return Response.json({ target: "surge", targetSource: "user-agent", clientName: "Server identified", clientVersion: "1.0", surgeVersion: version, clashNewName: null, sourceUserAgent: "Surge", conversionRevision: "a".repeat(32) });
    },
    convert: async (input) => { versions.push(new URL(input).searchParams.get("ver")); return new Response("surge config"); },
  });
  assertNoAliasDiagnostics(await app.request("opaque-client-v3"));
  assertNoAliasDiagnostics(await app.request("opaque-client-v4"));
  assertNoAliasDiagnostics(await app.request("opaque-client-v4"));
  assert.deepEqual(versions, ["3", "4"]);
  assert.ok((await app.logs()).every((log) => log.target === "surge" && log.clientName === "Server identified"));
});

test("explicit zero Surge version is passed through without reverting to default", async () => {
  const resolved = createResolved();
  resolved.profile.target = "surge";
  resolved.profile.converterOptions.ver = 0;
  const app = setup({ resolved, convert: async (input) => {
    assert.equal(new URL(input).searchParams.get("ver"), "0");
    return new Response("surge");
  } });
  assert.equal((await app.request()).status, 200);
});
