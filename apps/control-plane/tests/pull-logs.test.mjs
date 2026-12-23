import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import ts from "typescript";

async function loadTypeScript(path) {
  const source = await readFile(new URL(path, import.meta.url), "utf8");
  const { outputText } = ts.transpileModule(source, {
    compilerOptions: {
      module: ts.ModuleKind.ESNext,
      target: ts.ScriptTarget.ES2022,
    },
  });
  return import(
    `data:text/javascript;base64,${Buffer.from(outputText).toString("base64")}`
  );
}

const { queryPullLogs } = await loadTypeScript(
  "../src/modules/subscription/application/pullLogs.ts"
);
const { listPullLogs } = await loadTypeScript("../src/app/admin/_lib/api.ts");

const aliases = [
  {
    alias: "phone",
    profileId: "phone-profile",
    description: "我的手机",
    updatedAt: "2026-12-08T00:00:00.000Z",
  },
  {
    alias: "tv",
    profileId: "tv-profile",
    description: "Living room TV",
    updatedAt: "2026-12-08T00:00:00.000Z",
  },
  {
    alias: "no-description",
    profileId: "phone-profile",
    updatedAt: "2026-12-08T00:00:00.000Z",
  },
];

function log(alias, minute, status = 200, profileId = "phone-profile") {
  return {
    ts: `2026-12-08T00:0${minute}:00.000Z`,
    alias,
    profileId,
    profileName: profileId === "unknown" ? null : `Original ${profileId}`,
    aliasDescription:
      aliases.find((item) => item.alias === alias)?.description?.trim() || null,
    ip: "203.0.113.7",
    ua: "Test client",
    status,
    latencyMs: 10,
    resultBytes: status === 200 ? 100 : 0,
    error: status === 200 ? null : "request failed",
  };
}

const logs = [
  log("phone", 2),
  log("wp-admin", 6, 404, "unknown"),
  log("tv", 1, 404, "tv-profile"),
  log("phone", 4, 504, "unknown"),
  log("missing", 5, 500),
  log("no-description", 3),
];

const defaults = { hideUnmatched: false, limit: 50, offset: 0 };

test("keeps unmatched requests by default and sorts newest first", () => {
  const result = queryPullLogs(logs, aliases, defaults);
  assert.equal(result.total, 6);
  assert.equal(result.hasMore, false);
  assert.deepEqual(
    result.items.map((item) => item.alias),
    ["wp-admin", "missing", "phone", "no-description", "phone", "tv"]
  );
});

test("matches aliases independently of HTTP status and profile resolution", () => {
  const result = queryPullLogs(logs, aliases, {
    ...defaults,
    hideUnmatched: true,
  });
  assert.equal(result.total, 4);
  assert.deepEqual(
    result.items.map((item) => [item.alias, item.status]),
    [
      ["phone", 504],
      ["no-description", 200],
      ["phone", 200],
      ["tv", 404],
    ]
  );
  assert.equal(result.items[0].profileId, "unknown");
});

test("filters before pagination and counts only matching requests", () => {
  const result = queryPullLogs(logs, aliases, {
    ...defaults,
    hideUnmatched: true,
    limit: 2,
  });
  assert.equal(result.total, 4);
  assert.equal(result.hasMore, true);
  assert.deepEqual(
    result.items.map((item) => item.alias),
    ["phone", "no-description"]
  );
});

test("applies the offset to filtered results and detects the last page", () => {
  const result = queryPullLogs(logs, aliases, {
    ...defaults,
    hideUnmatched: true,
    limit: 2,
    offset: 2,
  });
  assert.equal(result.total, 4);
  assert.equal(result.hasMore, false);
  assert.deepEqual(
    result.items.map((item) => [item.alias, item.status]),
    [["phone", 200], ["tv", 404]]
  );
});

test("sorts before pagination and keeps time descending by default", () => {
  const result = queryPullLogs(logs, aliases, {
    ...defaults,
    sortBy: "alias",
    sortDirection: "asc",
    limit: 2,
    offset: 2,
  });
  assert.deepEqual(
    result.items.map((item) => item.alias),
    ["phone", "phone"]
  );
  assert.deepEqual(
    queryPullLogs(logs, aliases, defaults).items.map((item) => item.ts),
    [...logs].map((item) => item.ts).sort((a, b) => b.localeCompare(a))
  );
});

test("combines alias, status, and unmatched-request filters", () => {
  const result = queryPullLogs(logs, aliases, {
    ...defaults,
    hideUnmatched: true,
    alias: "phone",
    status: 200,
  });
  assert.equal(result.total, 1);
  assert.equal(result.items[0].alias, "phone");
  assert.equal(result.items[0].status, 200);
});

test("returns an empty page when the requested alias is not configured", () => {
  const result = queryPullLogs(logs, aliases, {
    ...defaults,
    hideUnmatched: true,
    alias: "wp-admin",
  });
  assert.deepEqual(result, { items: [], total: 0, hasMore: false });
});

test("returns recorded descriptions and handles requests without a description", () => {
  const result = queryPullLogs(logs, aliases, defaults);
  assert.equal(
    result.items.find((item) => item.alias === "phone").aliasDescription,
    "我的手机"
  );
  assert.equal(
    result.items.find((item) => item.alias === "phone").currentAliasDescription,
    "我的手机"
  );
  assert.equal(
    result.items.find((item) => item.alias === "tv").aliasDescription,
    "Living room TV"
  );
  assert.equal(
    result.items.find((item) => item.alias === "tv").currentAliasDescription,
    "Living room TV"
  );
  for (const alias of ["wp-admin", "missing", "no-description"]) {
    assert.equal(
      result.items.find((item) => item.alias === alias).aliasDescription,
      null
    );
    assert.equal(
      result.items.find((item) => item.alias === alias).currentAliasDescription,
      null
    );
  }
});

test("preserves recorded descriptions and Profile names after edits or rebinding", () => {
  const updatedAliases = aliases.map((item) => ({
    ...item,
    profileId: "replacement-profile",
    description: item.alias === "phone" ? "New phone" : " ",
  }));
  const result = queryPullLogs(logs, updatedAliases, defaults);
  assert.equal(
    result.items.find((item) => item.alias === "phone").aliasDescription,
    "我的手机"
  );
  assert.equal(
    result.items.find((item) => item.alias === "phone").currentAliasDescription,
    "New phone"
  );
  assert.equal(
    result.items.find((item) => item.alias === "tv").aliasDescription,
    "Living room TV"
  );
  assert.equal(
    result.items.find((item) => item.alias === "tv").currentAliasDescription,
    null
  );
  assert.equal(
    result.items.find((item) => item.alias === "phone" && item.status === 200).profileName,
    "Original phone-profile"
  );
  assert.equal(
    result.items.find((item) => item.alias === "phone" && item.status === 200).profileId,
    "phone-profile"
  );
});

test("returns current descriptions for legacy display while preserving missing snapshots", () => {
  const { profileName, aliasDescription, ...legacy } = log("phone", 2);
  const result = queryPullLogs([legacy], aliases, defaults);
  assert.equal(result.items[0].profileId, "phone-profile");
  assert.equal(result.items[0].profileName, null);
  assert.equal(result.items[0].aliasDescription, null);
  assert.equal(result.items[0].currentAliasDescription, "我的手机");
  assert.ok(!("profileName" in legacy));
  assert.ok(!("aliasDescription" in legacy));
});

test("keeps an explicitly empty snapshot even when a description is added later", () => {
  const updatedAliases = aliases.map((item) => ({
    ...item,
    description: "A description added after the request",
  }));
  const result = queryPullLogs(
    [log("no-description", 3)],
    updatedAliases,
    defaults
  );
  assert.equal(result.items[0].aliasDescription, null);
  assert.equal(
    result.items[0].currentAliasDescription,
    "A description added after the request"
  );
  assert.equal(result.items[0].profileName, "Original phone-profile");
});

test("handles an empty alias list with the filter enabled and disabled", () => {
  const all = queryPullLogs(logs, [], defaults);
  assert.equal(all.total, logs.length);
  assert.ok(all.items.every((item) => item.currentAliasDescription === null));
  assert.equal(
    all.items.find((item) => item.alias === "phone").aliasDescription,
    "我的手机"
  );
  assert.equal(
    all.items.find((item) => item.alias === "tv").profileName,
    "Original tv-profile"
  );
  const filtered = queryPullLogs(logs, [], {
    ...defaults,
    hideUnmatched: true,
  });
  assert.deepEqual(filtered, { items: [], total: 0, hasMore: false });
});

test("does not reorder or modify stored logs", () => {
  const frozenLogs = Object.freeze(logs.map((item) => Object.freeze({ ...item })));
  const result = queryPullLogs(frozenLogs, aliases, defaults);
  assert.equal(frozenLogs[0].ts, logs[0].ts);
  assert.deepEqual(frozenLogs, logs);
  assert.ok(result.items.every((item) => !frozenLogs.includes(item)));
});

test("the API client sends the filter together with existing query parameters", async (t) => {
  let requestedUrl;
  t.mock.method(globalThis, "fetch", async (input) => {
    requestedUrl = new URL(input, "https://control-plane.test");
    return Response.json({ items: [], total: 0, hasMore: false });
  });
  await listPullLogs({
    dateFrom: "2026-12-07",
    dateTo: "2026-12-08",
    alias: "phone",
    status: "504",
    hideUnmatched: true,
    limit: 20,
    offset: 40,
    sortBy: "status",
    sortDirection: "asc",
  });
  assert.equal(requestedUrl.pathname, "/api/admin/logs/pulls");
  assert.deepEqual(Object.fromEntries(requestedUrl.searchParams), {
    dateFrom: "2026-12-07",
    dateTo: "2026-12-08",
    alias: "phone",
    status: "504",
    hideUnmatched: "true",
    limit: "20",
    offset: "40",
    sortBy: "status",
    sortDirection: "asc",
  });
});

test("the API client can explicitly disable filtering and returns descriptions", async (t) => {
  const items = queryPullLogs(logs, aliases, defaults).items;
  t.mock.method(globalThis, "fetch", async (input) => {
    const url = new URL(input, "https://control-plane.test");
    assert.equal(url.searchParams.get("hideUnmatched"), "false");
    return Response.json({ items, total: items.length, hasMore: false });
  });
  const result = await listPullLogs({
    dateFrom: "2026-12-08",
    dateTo: "2026-12-08",
    hideUnmatched: false,
  });
  assert.deepEqual(result.items, items);
});
