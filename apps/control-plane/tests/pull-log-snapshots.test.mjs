import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import test, { afterEach } from "node:test";
import ts from "typescript";

const require = createRequire(import.meta.url);
const nativeFetch = globalThis.fetch;
afterEach(() => {
  globalThis.fetch = nativeFetch;
});
const SHADOWROCKET_UA =
  "Shadowrocket/3378 CFNetwork/3826.600.41.2.1 Darwin/24.6.0 iPhone11,8";
const CLASH_CONFIG =
  "mode: rule\nproxies:\n  - {name: test, type: ss, server: node.example, port: 443}\nrules:\n  - MATCH,PROXY\n";
const SOURCE_BODY = "synthetic source content";
const SOURCE_USER_INFO = "upload=123; download=456; total=789";
const SOURCE_INPUT = "https://source.example/sub";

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
const loadSourceCache = await compileModule("../src/modules/subscription/infrastructure/sourceCache.ts");
const loadConverterTargets = await compileModule("../src/modules/subscription/infrastructure/converterTargets.ts");
const loadRenderer = await compileModule("../src/modules/subscription/interface/subscriptionRender.ts");
const loadDiagnostics = await compileModule("../src/modules/subscription/interface/conversionDiagnostics.ts");
const loadAliasRoute = await compileModule("../src/app/[alias]/route.ts");
const loadPreviewRoute = await compileModule("../src/app/api/admin/preview/route.ts");
const loadCacheRoute = await compileModule("../src/app/api/admin/cache/route.ts");
const loadMitmAdmin = await compileModule("../src/app/api/admin/aliases/[alias]/quantumult-x/route.ts");
const loadQuery = await compileModule("../src/modules/subscription/application/pullLogs.ts");
const rules = loadRules({
  "@/modules/subscription/domain/entities": loadEntities(),
});
const keys = loadKeys();
const http = loadHttp();
const { queryPullLogs } = loadQuery();
const kvClientBinding = { assertKvSchema: async () => {} };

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
      kind: "subscription",
      input: "https://source.example/sub",
      tags: ["fixture"],
      updatedAt: "2026-12-10T00:00:00.000Z",
    }],
  };
}

function setup({
  resolved = createResolved(),
  resolveError,
  convert,
  select,
  sourceFetch,
  beforeKvRead,
  revision = () => "a".repeat(32),
} = {}) {
  const stored = new Map();
  const background = [];
  let sourceFetches = 0;
  const serviceRequests = [];
  let conversions = 0;
  const kv = {
    get: async (key) => {
      beforeKvRead?.(key);
      return stored.get(key) ?? null;
    },
    put: async (key, value) => { stored.set(key, value); },
    kvGetJson: async (key) => stored.has(key) ? JSON.parse(stored.get(key)) : null,
    kvSetJson: async (key, value) => { stored.set(key, JSON.stringify(value)); },
    kvDelete: async (key) => { stored.delete(key); },
    kvScan: async (prefix) => [...stored.keys()].filter((key) => key.startsWith(prefix)),
  };
  const sourceCache = loadSourceCache({
    "@opennextjs/cloudflare": {
      getCloudflareContext: async () => ({ env: { MYSUB_KV: kv } }),
    },
    "@/modules/subscription/infrastructure/kvClient": kvClientBinding,
  });
  globalThis.fetch = async (input, init = {}) => {
    sourceFetches += 1;
    if (!sourceFetch) assert.equal(String(input), SOURCE_INPUT);
    assert.equal(init.method, "GET");
    assert.equal(init.cache, "no-store");
    if (sourceFetch) return sourceFetch(input, init, sourceFetches);
    return new Response(SOURCE_BODY, {
      headers: {
        "content-type": "text/plain",
        etag: '"synthetic-v1"',
        "subscription-userinfo": SOURCE_USER_INFO,
      },
    });
  };
  const { KvSubscriptionRepository } = loadRepository({
    "@/modules/subscription/domain/rules": rules,
    "@/modules/subscription/infrastructure/kvKeys": keys,
    "@/modules/subscription/infrastructure/kvClient": kv,
  });
  const repository = new KvSubscriptionRepository();
  const converterTargets = loadConverterTargets({
    "@opennextjs/cloudflare": { getCloudflareContext: async () => ({
      env: { CONVERTER_SERVICE: { fetch: async () => Response.json({
        items: ["auto", "clash"],
        sourceUserAgents: { clash: "clash.meta" },
      }) } },
    }) },
  });
  const { renderAliasSubscription, previewProfile } = loadRenderer({
    "@/modules/subscription/domain/rules": rules,
    "@/modules/subscription/domain/entities": loadEntities(),
    "@/modules/subscription/infrastructure/kvKeys": keys,
    "@/modules/subscription/infrastructure/kvClient": kv,
    "@/modules/subscription/interface/http": http,
    "@/modules/subscription/infrastructure/converterTargets": converterTargets,
    "@/modules/subscription/infrastructure/sourceCache": sourceCache,
    "@/modules/subscription/interface/conversionDiagnostics": loadDiagnostics(),
    "@/modules/subscription/interface/container": {
      getSubscriptionService: () => ({
        resolveAlias: async (alias) => {
          if (resolveError) throw resolveError;
          return typeof resolved === "function" ? resolved(alias) : resolved;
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
              serviceRequests.push({
                path: url.pathname,
                method: init.method ?? "GET",
                preview: init.body ? JSON.parse(init.body).preview === true : false,
              });
              if (url.pathname === "/target/resolve") {
                if (select) return select(...args);
                // Converter contract fixture; matching/version tests live in Rust.
                const identified = new Map([
                  ["ClashVerge/2.4.3", { target: "clash", clientName: "Clash Verge", clientVersion: "2.4.3" }],
                  [SHADOWROCKET_UA, { target: "clash", clientName: "Shadowrocket", clientVersion: "3378" }],
                  ["Quantumult X/1.5.0", { target: "quanx", clientName: "Quantumult X", clientVersion: "1.5.0" }],
                ]).get(new Headers(args[1].headers).get("user-agent"));
                const automatic = url.searchParams.get("target") === "auto";
                const target = automatic ? identified?.target : url.searchParams.get("target");
                const identity = { clientName: identified?.clientName ?? null, clientVersion: identified?.clientVersion ?? null };
                if (!target || !["auto", "clash", "clashr", "surge", "surfboard", "mellow", "sssub", "ss", "ssr", "v2ray", "trojan", "mixed", "quan", "quanx", "loon", "ssd", "singbox"].includes(target)) return Response.json({ ...identity, error: "Invalid target!" }, { status: 400 });
                return Response.json({ ...identity, target,
                  targetSource: automatic ? "user-agent" : "fixed",
                  surgeVersion: target === "surge" ? Number(url.searchParams.get("ver") ?? "3") : null,
                  clashNewName: target === "clash" ? true : null,
                  sourceUserAgent: target === "surge" ? "Surge" : "clash.meta",
                  conversionRevision: revision(),
                });
              }
              if (url.pathname === "/source/content/validate") {
                assert.equal(init.method, "POST");
                assert.equal(JSON.parse(init.body).body, SOURCE_BODY);
                return new Response(null, { status: 204 });
              }
              conversions += 1;
              const managed = init.method === "POST" ? JSON.parse(init.body) : null;
              if (managed) {
                assert.ok(managed.sources.every((source) =>
                  source.kind === "node" ||
                  (source.input === "" &&
                    (source.subscription === undefined ||
                      (source.subscription.body === SOURCE_BODY &&
                       source.subscription.userInfo === SOURCE_USER_INFO)))
                ));
              }
              const conversionUrl = new URL(url);
              if (managed) conversionUrl.search = managed.query;
              const result = convert
                ? await convert(conversionUrl.toString(), init, managed, url.toString())
                : managed?.preview
                  ? Response.json({
                      summary: {
                        sourceNodes: { airport: 4 },
                        eligibleNodes: { airport: 3 },
                        skipped: { INVALID: 2, "not-valid": 9 },
                        groups: {
                          Safe: ["Airport"],
                          "https://private.example/?token=secret": ["private://node"],
                        },
                      },
                    })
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
  const cacheRoute = loadCacheRoute({
    "next/server": { NextResponse: { json: (body, init) => Response.json(body, init) } },
    "@/modules/subscription/interface/adminAuth": { requireAdminAccess: async () => ({ ok: true }) },
    "@/modules/subscription/interface/container": { getSubscriptionService: () => ({
      getSource: async (id) => resolved.sources.find((source) => source.id === id),
    }) },
    "@/modules/subscription/infrastructure/sourceCache": sourceCache,
    "@/modules/subscription/infrastructure/converterTargets": converterTargets,
    "@/modules/subscription/interface/subscriptionRender": {
      validateFetchedSubscription: async (body) => body === SOURCE_BODY,
    },
  });
  return {
    stored,
    repository,
    background,
    getCacheGeneration: (...args) => sourceCache.getCacheGeneration(...args),
    invalidateCacheGeneration: (...args) => sourceCache.invalidateCacheGeneration(...args),
    get conversions() { return conversions; },
    get sourceFetches() { return sourceFetches; },
    serviceRequests,
    previewProfile,
    refreshSource: (id) => cacheRoute.POST(new Request("https://admin.example/api/admin/cache", {
      method: "POST",
      body: JSON.stringify({ scope: "source", id }),
    })),
    request: (ua = "ClashVerge/2.4.3", url = "https://sub.example/phone", headers = {}) => {
      const requestUrl = new URL(url);
      const alias = requestUrl.pathname.slice(1);
      return renderAliasSubscription(new Request(requestUrl, {
        headers: {
          "user-agent": ua,
          "cf-connecting-ip": "203.0.113.7",
          ...headers,
        },
      }), alias);
    },
    logs: () => repository.listPullLogsByDate(new Date(Date.now()).toISOString().slice(0, 10)),
  };
}

function outputEntries(app) {
  return [...app.stored.entries()].filter(([key]) => key.startsWith("cache:v2:output:"));
}

function oneOutputEntry(app) {
  const entries = outputEntries(app);
  assert.equal(entries.length, 1);
  return entries[0];
}

function previewRouteFor(app, { authorized = true, serviceCalls = [] } = {}) {
  const resolved = createResolved();
  const service = {
    getProfile: async (id) => {
      serviceCalls.push(["getProfile", id]);
      return id === resolved.profile.id ? resolved.profile : null;
    },
    getTemplate: async (id) => {
      serviceCalls.push(["getTemplate", id]);
      return id === resolved.template.id ? resolved.template : null;
    },
    getSource: async (id) => {
      serviceCalls.push(["getSource", id]);
      return resolved.sources.find((source) => source.id === id) ?? null;
    },
  };
  return {
    route: loadPreviewRoute({
      "next/server": { NextResponse: { json: (body, init) => Response.json(body, init) } },
      "@/modules/subscription/domain/rules": rules,
      "@/modules/subscription/interface/adminAuth": {
        requireAdminAccess: async () => authorized
          ? { ok: true, identity: { subject: "admin", email: "admin@example.test" } }
          : {
              ok: false,
              response: Response.json({ error: "unauthorized" }, { status: 401 }),
            },
      },
      "@/modules/subscription/interface/container": {
        getSubscriptionService: () => service,
      },
      "@/modules/subscription/interface/subscriptionRender": {
        previewProfile: app.previewProfile,
      },
    }),
    serviceCalls,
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
  const [originalCacheKey, originalCache] = oneOutputEntry(fixture);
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
  assert.equal(fixture.stored.get(originalCacheKey), originalCache);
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

test("Quantumult X resource conflicts fail before conversion and MITM stays authorized to full output", async () => {
  const credentials = { passphrase: "qx fixture", p12: "opaque fixture" };
  const resolved = createResolved();
  resolved.alias.quanxMitm = credentials;
  const app = setup({
    resolved,
    convert: async (_url, _init, managed) => new Response(
      managed?.quanxMitm ? "authorized full output" : "ordinary output"
    ),
  });
  for (const query of [
    "resource=server&target=quanx",
    "resource=server&list=true",
    "resource=server&resource=server",
  ]) {
    await assertOpaqueFailure(
      await app.request(undefined, `https://sub.example/phone?${query}`),
      400
    );
  }
  assert.equal(app.conversions, 0);
  assert.equal(outputEntries(app).length, 0);

  const full = await app.request(undefined, "https://sub.example/phone?target=quanx&list=false");
  assert.equal(await full.text(), "authorized full output");
  assert.equal(full.headers.get("cache-control"), "private, no-store");
  assert.equal(full.headers.get("referrer-policy"), "no-referrer");
  assert.equal(outputEntries(app).length, 0, "MITM output must bypass the hashed output cache");

  const resource = await app.request(undefined, "https://sub.example/phone?resource=server");
  assert.equal(await resource.text(), "ordinary output");
  assert.equal(outputEntries(app).length, 1);
  const list = await app.request(undefined, "https://sub.example/phone?target=quanx&list=true");
  assert.equal(await list.text(), "ordinary output");
  assert.equal(outputEntries(app).length, 2);
  assert.equal(app.conversions, 3);
  const logs = await app.logs();
  assert.equal(logs.filter((log) => log.status === 400).length, 3);
  assert.ok(logs.filter((log) => log.status === 200).every(
    (log) => log.diagnostic.outputCache === "bypass" || log.diagnostic.outputCache === "miss"
  ));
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

test("aliases sharing one upstream reuse the SourceCache snapshot", async () => {
  const resolvedFor = (alias) => {
    const resolved = createResolved();
    resolved.alias.alias = alias;
    resolved.alias.description = `${alias} description`;
    return resolved;
  };
  const app = setup({ resolved: (alias) => resolvedFor(alias) });
  assert.equal((await app.request(undefined, "https://sub.example/phone")).status, 200);
  assert.equal((await app.request(undefined, "https://sub.example/tablet")).status, 200);
  assert.equal(app.sourceFetches, 1);
  assert.equal(app.conversions, 2);
  assert.equal(outputEntries(app).length, 2);
  const logs = await app.logs();
  assert.deepEqual(logs.map((log) => log.alias).sort(), ["phone", "tablet"]);
  assert.ok(logs.every((log) => log.diagnostic.sourceCache === "new" || log.diagnostic.sourceCache === "fresh"));
});

test("admin preview authenticates before reading the request body or profile data", async () => {
  const app = setup();
  const { route, serviceCalls } = previewRouteFor(app, { authorized: false });
  const request = new Request("https://admin.example/api/admin/preview", { method: "POST" });
  let parsed = false;
  request.json = async () => {
    parsed = true;
    throw new Error("unauthorized preview body should not be read");
  };

  const response = await route.POST(request);
  assert.equal(response.status, 401);
  assert.equal(parsed, false);
  assert.deepEqual(serviceCalls, []);
  assert.deepEqual(app.serviceRequests, []);
  assert.equal(outputEntries(app).length, 0);
});

test("admin preview returns a sanitized control-plane summary without writing output cache", async () => {
  const app = setup();
  const { route, serviceCalls } = previewRouteFor(app);
  const response = await route.POST(new Request("https://admin.example/api/admin/preview", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({
      profileId: "office",
      target: "clash",
      userAgent: "preview-client",
    }),
  }));

  assert.equal(response.status, 200);
  assert.equal(response.headers.get("cache-control"), "private, no-store");
  assert.deepEqual(await response.json(), {
    target: "clash",
    clientName: null,
    partial: false,
    sources: [{
      id: "airport",
      name: "Airport",
      status: "new",
      nodes: 4,
      eligible: 3,
    }],
    skipped: { INVALID: 2 },
    groups: {
      Safe: ["Airport"],
      "[redacted]": ["[redacted]"],
    },
  });
  assert.deepEqual(serviceCalls, [
    ["getProfile", "office"],
    ["getTemplate", "office-config"],
    ["getSource", "airport"],
  ]);
  assert.deepEqual(app.serviceRequests, [
    { path: "/target/resolve", method: "GET", preview: false },
    { path: "/source/content/validate", method: "POST", preview: false },
    { path: "/sub", method: "POST", preview: true },
  ]);
  assert.equal(app.conversions, 1);
  assert.equal(outputEntries(app).length, 0);
  assert.deepEqual(await app.logs(), []);
});

function assertSnapshot(log, status) {
  assert.equal(log.status, status);
  assert.equal(log.alias, "phone");
  assert.equal(log.profileId, "office");
  assert.equal(log.profileName, "轻量办公");
  assert.equal(log.aliasDescription, "我的办公手机");
  assert.equal(log.ip, "203.0.113.7");
  assert.equal(log.ua, "");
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
    id: resolved.sources[0].id,
    kind: "subscription",
    input: "",
    tags: ["fixture"],
    subscription: { body: SOURCE_BODY, userInfo: SOURCE_USER_INFO },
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
  assert.equal(outputEntries(app).length, 2);
  assert.ok(outputEntries(app).some(([, value]) => JSON.parse(value).body === "config"));
  assert.ok(outputEntries(app).some(([, value]) => JSON.parse(value).body === "nodes"));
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
    assert.equal(params.get("target"), "clash");
    assert.equal(params.get("list"), "true");
    return new Response("nodes");
  } });
  assert.equal((await app.request(SHADOWROCKET_UA, "https://sub.example/phone?target=auto")).status, 200);
  const [log] = await app.logs();
  assert.equal(log.requestedTarget, "auto");
  assert.equal(log.targetSource, "user-agent");
  assert.equal(log.target, "clash");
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

  const craftedPassword = ["p", "fixture"].join("-");
  const craftedTarget = `https://u-fixture:${craftedPassword}@source.example/sub?token=t-fixture`;
  const craftedApp = setup({ select: async (input) => {
    assert.equal(new URL(input).searchParams.get("target"), craftedTarget);
    return Response.json({ error: "Invalid target!" }, { status: 400 });
  } });
  await assertOpaqueFailure(
    await craftedApp.request(undefined, `https://sub.example/phone?${new URLSearchParams({ target: craftedTarget })}`),
    400,
    "Invalid target!"
  );
  const craftedLogs = await craftedApp.logs();
  assert.equal(craftedLogs.length, 1);
  assert.equal(craftedLogs[0].requestedTarget, null);
  assert.equal(JSON.stringify(craftedLogs).includes(craftedTarget), false);
  assert.equal(JSON.stringify(craftedLogs).includes(craftedPassword), false);
  assert.equal(JSON.stringify(craftedLogs).includes("t-fixture"), false);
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
    return new Response(new Headers(init.headers).get("user-agent") === SHADOWROCKET_UA ? "PROXY" : "Manual");
  }});
  assertNoAliasDiagnostics(await app.request());
  const rocket = await app.request(SHADOWROCKET_UA);
  assertNoAliasDiagnostics(rocket);
  assert.equal(rocket.headers.get("vary"), "User-Agent");
  assert.match(rocket.headers.get("cache-control"), /no-store/);
  assert.equal(await (await app.request()).text(), "Manual");
  assert.equal(await rocket.text(), "PROXY");
  assert.equal(await (await app.request(SHADOWROCKET_UA)).text(), "PROXY");
  const expected = { target: "clash", version: null, sourceUa: "clash.meta" };
  assert.deepEqual(calls, [expected, expected]);
  assert.equal(app.sourceFetches, 1);
  const logs = await app.logs();
  assert.ok(logs.every((log) => log.target === "clash"));
  const rocketLogs = logs.filter((log) => log.clientName === "Shadowrocket");
  assert.equal(rocketLogs.length, 2);
  assert.ok(rocketLogs.every((log) => log.targetSource === "user-agent"));
  assert.ok(rocketLogs.every((log) => log.clientVersion === "3378"));
  assert.ok(logs.every((log) => log.requestedTarget === "auto"));
  assert.ok(logs.every((log) => log.configName === "Office config"));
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
  const log = logs.find((item) => item.clientName === "Shadowrocket");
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
  assert.equal(log.target, "clash");
  assert.equal(log.requestedTarget, "auto");
  assert.equal(log.targetSource, "user-agent");
  assert.equal(outputEntries(app).length, 0);
});

test("Clash output does not reuse alias-only or mixed caches", async () => {
  const config = CLASH_CONFIG;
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
  assert.equal(outputEntries(app).length, 1);
  assert.ok(outputEntries(app)[0][0].startsWith("cache:v2:output:"));
  const [log] = await app.logs();
  assert.equal(log.target, "clash");
  assert.equal(log.resultBytes, new TextEncoder().encode(config).length);
});

test("Auto Clash invalidates cached output after the conversion contract changes", async () => {
  for (const target of ["auto"]) {
    const resolved = createResolved();
    resolved.profile.target = target;
    let revision = "a".repeat(32);
    const app = setup({ resolved, revision: () => revision, convert: async () => new Response(CLASH_CONFIG) });
    await app.request(SHADOWROCKET_UA);
    revision = "b".repeat(32);
    const refreshed = await app.request(SHADOWROCKET_UA);
    assertNoAliasDiagnostics(refreshed);
    assert.equal(await refreshed.text(), CLASH_CONFIG);
    assert.equal(app.conversions, 2);
    assertNoAliasDiagnostics(await app.request(SHADOWROCKET_UA));
    const logs = await app.logs();
    assert.ok(logs.every((log) => log.target === "clash" && log.requestedTarget === target));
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
  assert.deepEqual(logs.map((log) => log.diagnostic.outputCache).sort(), ["fresh", "miss"]);
  assert.ok(logs.every((log) => log.diagnostic.generatedAtMs > 0));
  assert.ok(logs.every((log) => typeof log.diagnostic.generationId === "string"));
  const hit = logs.find((log) => log.diagnostic.outputCache === "fresh");
  const generated = logs.find((log) => log.diagnostic.outputCache === "miss");
  assert.equal(hit.diagnostic.sourceCache, "not-used");
  assert.equal(hit.diagnostic.sources, undefined);
  assert.equal(hit.diagnostic.generatedSourceCache, "new");
  assert.deepEqual(hit.diagnostic.generatedSources, generated.diagnostic.sources);
});

test("successful alias responses preserve subscription info and filter internal headers", async () => {
  const subscriptionUserInfo = "upload=246; download=912; total=1578; expire=1893456000";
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
  assert.ok(!JSON.stringify(await app.logs()).includes(subscriptionUserInfo));

  const [key, record] = oneOutputEntry(app);
  const legacy = JSON.parse(record);
  legacy.schemaVersion = 3;
  delete legacy.subscriptionUserInfo;
  app.stored.set(key, JSON.stringify(legacy));
  assert.equal((await app.request()).headers.get("subscription-userinfo"), subscriptionUserInfo);
  assert.equal(app.conversions, 2);
  assert.equal(app.sourceFetches, 1);
});

test("subscription info follows the Profile across targets, lists and Quantumult X resources", async () => {
  const resolved = createResolved();
  resolved.profile.converterOptions = { appendInfo: true, appendInfoN: 2 };
  resolved.alias.quanxMitm = { passphrase: "fixture", p12: "fixture" };
  const app = setup({
    resolved,
    convert: (url) => {
      const query = new URL(url).searchParams;
      assert.equal(query.get("append_info"), "true");
      assert.equal(query.get("append_info_n"), "2");
      return new Response("fixture", { headers: { "subscription-userinfo": SOURCE_USER_INFO } });
    },
  });
  for (const query of ["target=singbox", "target=clash&list=true", "target=quanx&list=false", "resource=primary"]) {
    const response = await app.request(undefined, `https://sub.example/phone?${query}`);
    assert.equal(response.status, 200, query);
    assert.equal(response.headers.get("subscription-userinfo"), SOURCE_USER_INFO, query);
    assertNoAliasDiagnostics(response);
  }
});

test("disabled, absent, malformed and failed conversions keep usage private", async () => {
  for (const [appendInfo, info, status] of [
    [false, SOURCE_USER_INFO, 200],
    [true, null, 200],
    [true, `${SOURCE_USER_INFO}; token=private`, 200],
    [true, SOURCE_USER_INFO, 422],
  ]) {
    const resolved = createResolved();
    resolved.profile.converterOptions.appendInfo = appendInfo;
    const app = setup({
      resolved,
      convert: () => new Response("fixture", {
        status, headers: info ? { "subscription-userinfo": info } : {},
      }),
    });
    for (const response of [await app.request(), await app.request()]) {
      assert.equal(response.status, status);
      assert.equal(response.headers.get("subscription-userinfo"), null);
    }
    assert.ok(!JSON.stringify(outputEntries(app)).includes("token=private"));
  }
});

test("stale cache responses retain snapshots while refreshing in the background", async () => {
  const app = setup({
    convert: () => new Response("fixture", { headers: { "subscription-userinfo": SOURCE_USER_INFO } }),
  });
  await app.request();
  const [cacheKey] = oneOutputEntry(app);
  const cache = JSON.parse(app.stored.get(cacheKey));
  cache.updatedAtMs = Date.now() - 600_000;
  app.stored.set(cacheKey, JSON.stringify(cache));
  const stale = await app.request();
  assertNoAliasDiagnostics(stale);
  assert.equal(stale.headers.get("subscription-userinfo"), SOURCE_USER_INFO);
  await Promise.all(app.background);
  assert.equal(app.background.length, 1);
  const logs = await app.logs();
  assert.equal(logs.length, 3);
  logs.forEach((log) => assertSnapshot(log, 200));
});

test("source authentication failure prevents a stale rendered Alias output from being reused", async (t) => {
  let now = Date.parse("2026-12-27T12:00:00.000Z");
  t.mock.method(Date, "now", () => now);
  let sourceStatus = 200;
  let failGenerationReads = false;
  const app = setup({
    beforeKvRead: (key) => {
      if (failGenerationReads && key.startsWith("cache:generation:")) throw new Error("KV unavailable");
    },
    sourceFetch: async () => sourceStatus === 200
      ? new Response(SOURCE_BODY, {
          headers: {
            "content-type": "text/plain",
            etag: '"synthetic-v1"',
            "subscription-userinfo": SOURCE_USER_INFO,
          },
        })
      : new Response("denied", { status: sourceStatus }),
    convert: async () => new Response("previous rendered output", {
      headers: { "content-type": "application/yaml" },
    }),
  });

  const initial = await app.request();
  assert.equal(await initial.text(), "previous rendered output");
  const [outputKey, outputRaw] = oneOutputEntry(app);
  const oldOutput = JSON.parse(outputRaw);
  const sourceGeneration = await app.getCacheGeneration("source", "airport");
  now += 600_000;
  app.stored.set(outputKey, JSON.stringify({
    ...oldOutput,
    updatedAtMs: now - 600_000,
  }));
  sourceStatus = 403;

  const stale = await app.request();
  assert.equal(stale.status, 200);
  assert.equal(await stale.text(), "previous rendered output");
  assert.ok((await app.logs()).some((log) => log.diagnostic.outputCache === "stale"));
  assert.equal(app.background.length, 1);
  await Promise.all(app.background);

  const invalidatedGeneration = await app.getCacheGeneration("source", "airport");
  assert.notEqual(invalidatedGeneration, sourceGeneration);
  failGenerationReads = true;
  const outage = await app.request();
  assert.equal(outage.status, 500);
  assert.equal(await outage.text(), "");
  failGenerationReads = false;
  const rejected = await app.request();
  assert.equal(rejected.status, 500);
  assert.notEqual(await rejected.text(), "previous rendered output");
  assert.equal(app.conversions, 1, "delivery skips conversion when no source has usable input");
  assert.equal(app.sourceFetches, 3);
  assert.equal(outputEntries(app).length, 1);
  const logs = await app.logs();
  const refreshLog = logs.find((log) => log.diagnostic.outputCache === "refresh");
  assert.equal(refreshLog.status, 500, "background refresh records the auth failure");
  assert.equal(refreshLog.diagnostic.code, "SOURCE_UNAVAILABLE");
  assert.ok(logs.some((log) => log.status === 500));
});

test("manual refresh shares the delivery UA and retains a prior valid snapshot on 503", async (t) => {
  for (const key of ["SUB_SOURCE_UA_DEFAULT", "SUB_SOURCE_UA_TARGET_CLASH"]) {
    const previous = process.env[key];
    delete process.env[key];
    t.after(() => { if (previous !== undefined) process.env[key] = previous; });
  }
  const userAgents = [];
  let unavailable = false;
  const app = setup({
    sourceFetch: async (_input, init) => {
      userAgents.push(init.headers.get("user-agent"));
      return unavailable ? new Response("", { status: 503 }) : new Response(SOURCE_BODY, {
        headers: { "content-type": "text/plain", "subscription-userinfo": SOURCE_USER_INFO },
      });
    },
  });
  assert.equal((await app.request()).status, 200);
  assert.equal((await app.refreshSource("airport")).status, 200);
  assert.equal((await app.request()).status, 200);
  unavailable = true;
  const refresh = await app.refreshSource("airport");
  assert.equal(refresh.status, 502);
  assert.equal((await refresh.json()).outcome, "fallback");
  assert.equal((await app.request()).status, 200);
  assert.deepEqual(userAgents, ["clash.meta", "clash.meta", "clash.meta"]);
  assert.equal(app.conversions, 1);
});

test("invalidating a single-node Source regenerates its cached Alias output", async () => {
  const resolved = createResolved();
  resolved.sources[0] = { ...resolved.sources[0], kind: "node", input: "http://node.example:8080" };
  const app = setup({ resolved });
  assert.equal((await app.request()).status, 200);
  assert.equal((await app.request()).status, 200);
  assert.equal(app.conversions, 1);
  assert.equal((await app.refreshSource("airport")).status, 200);
  assert.equal((await app.request()).status, 200);
  assert.equal(app.conversions, 2);
  assert.equal(app.sourceFetches, 0);
});

test("changing Source tags invalidates cached Alias output", async () => {
  const resolved = createResolved();
  const app = setup({ resolved });
  assert.equal((await app.request()).status, 200);
  assert.equal((await app.request()).status, 200);
  assert.equal(app.conversions, 1);
  resolved.sources[0].tags = ["changed-group"];
  assert.equal((await app.request()).status, 200);
  assert.equal(app.conversions, 2);
});

test("partial delivery and preview succeed with one unavailable source without caching", async () => {
  const resolved = createResolved();
  resolved.sources.push({
    ...resolved.sources[0], id: "unavailable-source", tags: [], input: "https://unavailable.example/list",
  });
  const app = setup({
    resolved,
    sourceFetch: async (input) => String(input) === SOURCE_INPUT ? new Response(SOURCE_BODY, {
      headers: { "subscription-userinfo": SOURCE_USER_INFO },
    }) : new Response("", { status: 503 }),
    convert: async (_input, _init, managed) => {
      assert.equal(managed.sources[1].id, "unavailable-source");
      assert.equal(managed.sources[1].input, "");
      assert.equal(managed.sources[1].subscription, undefined);
      return managed.preview
        ? Response.json({ summary: { sourceNodes: { airport: 4 }, eligibleNodes: { airport: 3 } } })
        : new Response("partial output");
    },
  });
  const response = await app.request();
  assert.equal(response.status, 200);
  assert.equal(await response.text(), "partial output");
  assert.equal((await app.logs())[0].diagnostic.partial, true);
  const preview = await app.previewProfile(
    new Request("https://admin.example/preview"), { ...resolved.profile, target: "clash" },
    resolved.template, resolved.sources,
  );
  assert.equal(preview.status, 200);
  const previewBody = await preview.json();
  assert.equal(previewBody.partial, true);
  assert.equal(previewBody.sources[1].status, "missing");
  assert.equal(outputEntries(app).length, 0);
});

test("source conversion diagnostics still identify the failed available source", async () => {
  const app = setup({
    convert: async () => new Response(null, { status: 422, headers: {
      "x-sub-error-code": "SOURCE_CONTENT_INVALID", "x-sub-error-stage": "parse",
      "x-sub-error-source-group": "main", "x-sub-error-source-index": "1",
    } }),
  });
  const response = await app.request();
  assert.equal(response.status, 422);
  const log = (await app.logs())[0];
  assert.equal(log.diagnostic.code, "SOURCE_CONTENT_INVALID");
  assert.equal(log.diagnostic.sourceId, "airport");
  const resolved = createResolved();
  const preview = await app.previewProfile(
    new Request("https://admin.example/preview"), { ...resolved.profile, target: "clash" },
    resolved.template, resolved.sources,
  );
  assert.equal(preview.status, 422);
  assert.equal((await preview.json()).sourceId, "airport");
});

test("delivery and preview skip conversion when every source lacks usable input", async () => {
  const app = setup({
    sourceFetch: async () => new Response("", { status: 503 }),
    convert: async () => {
      throw new Error("converter should not be called without usable source input");
    },
  });
  const response = await app.request();
  assert.equal(response.status, 500);
  assert.equal((await app.logs())[0].diagnostic.code, "SOURCE_UNAVAILABLE");
  const preview = await app.previewProfile(
    new Request("https://admin.example/preview"), { ...createResolved().profile, target: "clash" },
    createResolved().template, createResolved().sources,
  );
  assert.equal(preview.status, 502);
  assert.equal((await preview.json()).code, "SOURCE_UNAVAILABLE");
  assert.equal(app.conversions, 0);
  assert.equal(outputEntries(app).length, 0);
});

test("PullLog retains the Alias and excludes raw UA on both success and resolution failure", async () => {
  const app = setup();
  assert.equal((await app.request("Agent token=UA_W7", "https://sub.example/phone?target=clash")).status, 200);
  assert.equal((await app.request("Agent token=UA_W7", "https://sub.example/phone?target=auto")).status, 400);
  const logs = await app.logs();
  assert.equal(logs.length, 2);
  assert.ok(logs.every((log) => log.alias === "phone" && log.ua === ""));
  assert.ok(!JSON.stringify(logs).includes("UA_W7"));
});

test("late background output refresh cannot write after Alias generation invalidation", async (t) => {
  let now = Date.parse("2026-12-27T12:00:00.000Z");
  t.mock.method(Date, "now", () => now);
  let holdConversion = false;
  let releaseConversion;
  let conversionStarted;
  const started = new Promise((resolve) => { conversionStarted = resolve; });
  t.after(() => {
    releaseConversion?.(new Response("released after test", { status: 500 }));
  });
  const app = setup({
    convert: async () => {
      if (!holdConversion) return new Response("initial rendered output", {
        headers: { "content-type": "application/yaml" },
      });
      conversionStarted();
      return new Promise((resolve) => { releaseConversion = resolve; });
    },
  });

  const initial = await app.request();
  assert.equal(await initial.text(), "initial rendered output");
  const [outputKey, outputRaw] = oneOutputEntry(app);
  const oldOutput = JSON.parse(outputRaw);
  now += 600_000;
  app.stored.set(outputKey, JSON.stringify({
    ...oldOutput,
    updatedAtMs: now - 600_000,
  }));
  holdConversion = true;

  const stale = await app.request();
  assert.equal(await stale.text(), "initial rendered output");
  const staleLog = (await app.logs()).find((log) => log.diagnostic.outputCache === "stale");
  const parentGenerationId = staleLog.diagnostic.generationId;
  assert.equal(app.background.length, 1);
  await started;
  const aliasGeneration = await app.getCacheGeneration("alias", "phone");
  await app.invalidateCacheGeneration("alias", "phone");
  releaseConversion(new Response("late refreshed output", {
    headers: { "content-type": "application/yaml" },
  }));
  await Promise.all(app.background);

  assert.equal(app.stored.get(outputKey), JSON.stringify({
    ...oldOutput,
    updatedAtMs: now - 600_000,
  }));
  assert.notEqual(await app.getCacheGeneration("alias", "phone"), aliasGeneration);
  const logs = await app.logs();
  const refreshLog = logs.find((log) => log.diagnostic.outputCache === "refresh");
  assert.equal(staleLog.requestId, refreshLog.requestId);
  assert.equal(refreshLog.status, 500);
  assert.equal(refreshLog.diagnostic.outputCache, "refresh");
  assert.equal(refreshLog.diagnostic.code, "SOURCE_UNAVAILABLE");
  assert.equal(typeof refreshLog.diagnostic.generationId, "string");
  assert.notEqual(refreshLog.diagnostic.generationId, parentGenerationId);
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
  const [key] = oneOutputEntry(app);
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
  assert.equal(log.diagnostic.sourceHost, undefined);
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
