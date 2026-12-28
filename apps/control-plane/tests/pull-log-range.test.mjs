import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import ts from "typescript";

async function loadRoute({ authorized = true } = {}) {
  const source = await readFile(
    new URL("../src/app/api/admin/logs/pulls/route.ts", import.meta.url),
    "utf8"
  );
  const { outputText } = ts.transpileModule(source, {
    compilerOptions: {
      module: ts.ModuleKind.CommonJS,
      target: ts.ScriptTarget.ES2022,
    },
  });
  const datesRead = [];
  const storedLogs = new Map();
  const bindings = {
    "next/server": {
      NextResponse: {
        json(body, init = {}) {
          return Response.json(body, init);
        },
      },
    },
    "@/modules/subscription/domain/rules": {
      dateOnlyIso: () => "2026-12-27",
    },
    "@/modules/subscription/application/pullLogs": {
      queryPullLogs(logs, _aliases, options) {
        const sorted = [...logs].sort((left, right) =>
          options.sortDirection === "asc"
            ? left.ts.localeCompare(right.ts)
            : right.ts.localeCompare(left.ts)
        );
        const items = sorted.slice(options.offset, options.offset + options.limit);
        return {
          items,
          total: sorted.length,
          hasMore: options.offset + items.length < sorted.length,
        };
      },
    },
    "@/modules/subscription/interface/container": {
      getSubscriptionService: () => ({
        async listPullLogsByDate(date) {
          datesRead.push(date);
          return storedLogs.get(date) ?? [];
        },
        async listAliases() {
          return [];
        },
      }),
    },
    "@/modules/subscription/interface/adminAuth": {
      async requireAdminAccess() {
        return authorized
          ? { ok: true, identity: { subject: "admin", email: "admin@example.test" } }
          : { ok: false, response: Response.json({ error: "missing access token" }, { status: 401 }) };
      },
    },
  };
  const module = { exports: {} };
  new Function("require", "module", "exports", outputText)(
    (id) => {
      if (!(id in bindings)) throw new Error(`Unexpected import: ${id}`);
      return bindings[id];
    },
    module,
    module.exports
  );
  return { GET: module.exports.GET, datesRead, storedLogs };
}

function log(ts, extra = {}) {
  return {
    ts,
    alias: "phone",
    profileId: "profile",
    ip: "203.0.113.10",
    ua: "fixture",
    status: 200,
    latencyMs: 1,
    resultBytes: 1,
    error: null,
    ...extra,
  };
}

test("rejects impossible and malformed calendar dates", async () => {
  const route = await loadRoute();
  for (const date of ["2026-02-30", "2026-13-01", "2026-2-03", "2026-12-27T00:00Z"]) {
    const response = await route.GET(
      new Request(`https://control.example/api/admin/logs/pulls?dateFrom=${encodeURIComponent(date)}&dateTo=2026-12-27`)
    );
    assert.equal(response.status, 400, date);
  }
  assert.deepEqual(route.datesRead, []);
});

test("uses inclusive UTC calendar days and exact millisecond boundaries", async () => {
  const route = await loadRoute();
  route.storedLogs.set("2026-12-26", [
    log("2026-12-25T23:59:59.999Z"),
    log("2026-12-26T00:00:00.000Z"),
    log("2026-12-26T23:59:59.999Z"),
  ]);
  route.storedLogs.set("2026-12-27", [
    log("2026-12-27T00:00:00.000Z", { tsMs: Date.parse("2026-12-27T00:00:00.000Z") }),
    log("2026-12-28T00:00:00.000Z"),
  ]);
  const response = await route.GET(
    new Request("https://control.example/api/admin/logs/pulls?dateFrom=2026-12-26&dateTo=2026-12-27")
  );
  const body = await response.json();
  assert.equal(response.status, 200);
  assert.deepEqual(route.datesRead, ["2026-12-26", "2026-12-27"]);
  assert.deepEqual(body.items.map((entry) => entry.ts), [
    "2026-12-27T00:00:00.000Z",
    "2026-12-26T23:59:59.999Z",
    "2026-12-26T00:00:00.000Z",
  ]);
  assert.equal(body.total, 3);
  assert.equal(body.dateFrom, "2026-12-26");
  assert.equal(body.dateTo, "2026-12-27");
});

test("requires admin authorization before reading any pull logs", async () => {
  const route = await loadRoute({ authorized: false });
  const response = await route.GET(
    new Request("https://control.example/api/admin/logs/pulls?dateFrom=2026-12-26&dateTo=2026-12-27")
  );
  assert.equal(response.status, 401);
  assert.deepEqual(route.datesRead, []);
});

test("local calendar range reads adjacent UTC partitions and excludes the next local day", async () => {
  const route = await loadRoute();
  route.storedLogs.set("2026-12-26", [
    log("2026-12-26T14:59:59.999Z"),
    log("2026-12-26T15:00:00.000Z"),
  ]);
  route.storedLogs.set("2026-12-27", [
    log("2026-12-27T14:59:59.999Z"),
    log("2026-12-27T15:00:00.000Z"),
  ]);
  const query = new URLSearchParams({
    dateFrom: "2026-12-27", dateTo: "2026-12-27",
    fromMs: String(Date.parse("2026-12-26T15:00:00Z")),
    toMs: String(Date.parse("2026-12-27T15:00:00Z")),
  });
  const response = await route.GET(new Request(`https://control.example/api/admin/logs/pulls?${query}`));
  assert.equal(response.status, 200);
  assert.deepEqual(route.datesRead, ["2026-12-26", "2026-12-27"]);
  assert.deepEqual((await response.json()).items.map(entry => entry.ts), [
    "2026-12-27T14:59:59.999Z", "2026-12-26T15:00:00.000Z",
  ]);
});
