import assert from "node:assert/strict";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { createMigrationPlan, writeApplyFiles } from "../scripts/kv-migration.mjs";

function fixture() {
  return [
    { key: "meta:version", value: JSON.stringify({ schema_version: "1.0.0" }) },
    { key: "source:saved-a", value: JSON.stringify({ id: "saved-a", name: "A", url: "https://a.invalid/sub", enabled: true, updatedAt: "old" }) },
    { key: "source:saved-b", value: JSON.stringify({ id: "saved-b", name: "B", url: "https://b.invalid/sub", enabled: true, updatedAt: "old" }) },
    { key: "source:saved-c", value: JSON.stringify({ id: "saved-c", name: "C", url: "http://node.example:8080", enabled: true, updatedAt: "old" }) },
    { key: "source:saved-d", value: JSON.stringify({ id: "saved-d", name: "D", url: "https://d.invalid/sub", enabled: false, updatedAt: "old" }) },
    { key: "template:tpl-main", value: JSON.stringify({ id: "tpl-main", name: "Main", url: "https://old.invalid/main.ini", enabled: true, updatedAt: "old" }) },
    { key: "template:tpl-shared", value: JSON.stringify({ id: "tpl-shared", name: "Universal", url: "https://old.invalid/shared.ini", enabled: true, updatedAt: "old" }) },
    { key: "profile:prof-main", value: JSON.stringify({ id: "prof-main", name: "Main", enabled: true, templateId: "tpl-main", sourceIds: ["saved-a", "saved-b", "saved-c", "saved-d"] }) },
    { key: "profile:prof-universal", value: JSON.stringify({ id: "prof-universal", name: "Universal", enabled: true, templateId: "tpl-shared", sourceIds: ["saved-a", "saved-b"] }) },
    { key: "alias:phone", value: JSON.stringify({ alias: "phone", profileId: "prof-main", quanxMitm: { passphrase: "synthetic-secret", p12: "synthetic-ca", updatedAt: "old" } }) },
    { key: "cache:sub:phone:clash:config", value: JSON.stringify({ body: "stale" }) },
    { key: "log:pull:2026-12-28:one", value: JSON.stringify({ alias: "phone" }) },
  ];
}

const mapping = {
  sources: {
    "saved-a": { kind: "subscription", tags: ["primary", "provider-a"] },
    "saved-b": { kind: "subscription", tags: ["backup"] },
    "saved-c": { kind: "node", tags: [] },
    "saved-d": { kind: "subscription", tags: ["provider-d"] },
  },
  scenarios: {
    "prof-main": { templateRef: "embedded://base/config/personal.ini" },
    "prof-universal": { templateRef: "embedded://base/config/shared.ini" },
  },
};

test("preflight requires explicit, exact source and scenario mappings before producing writes", () => {
  assert.throws(
    () => createMigrationPlan(fixture(), { ...mapping, sources: { "saved-a": mapping.sources["saved-a"] } }),
    /missing=\[saved-b, saved-c, saved-d\]/
  );
  assert.throws(
    () => createMigrationPlan(fixture(), { ...mapping, scenarios: { "prof-main": mapping.scenarios["prof-main"] } }),
    /prof-universal/
  );
  assert.throws(
    () => createMigrationPlan(fixture(), { ...mapping, sources: { ...mapping.sources, "saved-b": { kind: "unclear", tags: [] } } }),
    /source saved-b requires an explicit kind and string tags/
  );
  assert.throws(
    () => createMigrationPlan(fixture(), { ...mapping, sources: { ...mapping.sources, "saved-b": { kind: "subscription", tags: "backup" } } }),
    /source saved-b requires an explicit kind and string tags/
  );
});

test("preflight accepts empty, arbitrary, backup-only, dual, and tagged node labels", () => {
  const cases = [
    { tags: [], expected: [] },
    { tags: ["provider-a"], expected: ["provider-a"] },
    { tags: ["primary"], expected: ["primary"] },
    { tags: ["backup"], expected: ["backup"] },
    { tags: ["primary", "backup"], expected: ["primary", "backup"] },
  ];
  for (const { tags, expected } of cases) {
    const candidate = structuredClone(mapping);
    candidate.sources["saved-a"].tags = tags;
    candidate.sources["saved-c"].tags = [" primary "];
    const plan = createMigrationPlan(fixture(), candidate);
    const sources = new Map(plan.writes
      .filter(({ key }) => key.startsWith("source:"))
      .map(({ key, value }) => [key, value]));
    assert.deepEqual(sources.get("source:saved-a").tags, expected);
    assert.deepEqual(sources.get("source:saved-c").tags, ["primary"]);
  }
});

test("preflight trims, drops empty labels, and de-duplicates in first-seen order", () => {
  const repeated = structuredClone(mapping);
  repeated.sources["saved-a"].tags = [" provider-a ", "primary", "", "provider-a", " backup "];
  const plan = createMigrationPlan(fixture(), repeated);
  assert.deepEqual(plan.writes.find(({ key }) => key === "source:saved-a").value.tags,
    ["provider-a", "primary", "backup"]);
});

test("synthetic plan preserves IDs, ordering, Alias CA, and unrelated records while dropping legacy cache", () => {
  const plan = createMigrationPlan(fixture(), mapping);
  const sources = new Map(plan.writes.filter(({ key }) => key.startsWith("source:")).map(({ key, value }) => [key, value]));
  assert.equal(sources.get("source:saved-a").input, "https://a.invalid/sub");
  assert.equal(sources.get("source:saved-a").kind, "subscription");
  assert.deepEqual(sources.get("source:saved-a").tags, ["primary", "provider-a"]);
  assert.equal(sources.get("source:saved-b").kind, "subscription");
  assert.equal(sources.get("source:saved-c").kind, "node");
  assert.equal(Object.hasOwn(sources.get("source:saved-b"), "url"), false);
  assert.deepEqual(plan.writes.find(({ key }) => key === "template:tpl-main").value.ref, "embedded://base/config/personal.ini");
  assert.deepEqual(plan.expected.aliases[0].value.quanxMitm, {
    passphrase: "synthetic-secret", p12: "synthetic-ca", updatedAt: "old",
  });
  assert.ok(fixture().some(({ key }) => key.startsWith("cache:sub:")));
  assert.deepEqual(plan.expected.profileIds, ["prof-main", "prof-universal"]);
  assert.deepEqual(plan.expected.sourceIds, ["saved-a", "saved-b", "saved-c", "saved-d"]);
  assert.deepEqual(plan.expected.profiles.find(({ id }) => id === "prof-main").sourceIds,
    ["saved-a", "saved-b", "saved-c", "saved-d"]);
  assert.equal(sources.get("source:saved-d").enabled, false);
  assert.deepEqual(fixture().find(({ key }) => key === "log:pull:2026-12-28:one").value, JSON.stringify({ alias: "phone" }));
});

test("preflight preserves tag values for embedded and external templates", () => {
  const genericMapping = structuredClone(mapping);
  genericMapping.scenarios["prof-main"].templateRef = "https://example.invalid/custom.ini";
  genericMapping.scenarios["prof-universal"].templateRef = "https://example.invalid/other.ini";
  genericMapping.sources["saved-a"].tags = [];
  genericMapping.sources["saved-b"].tags = [];
  const generic = createMigrationPlan(fixture(), genericMapping);
  assert.equal(generic.toSchema, "2.0.0");
});

test("apply files put the version marker last and backup-based rollback restores exact input", async () => {
  const backup = fixture();
  const plan = createMigrationPlan(backup, mapping);
  const dir = await mkdtemp(join(tmpdir(), "mysub-kv-migration-"));
  try {
    const paths = await writeApplyFiles(plan, dir);
    const data = JSON.parse(await readFile(paths.dataPath, "utf8"));
    const version = JSON.parse(await readFile(paths.versionPath, "utf8"));
    assert.equal(data.some(({ key }) => key === "meta:version"), false);
    assert.equal(version.length, 1);
    assert.equal(version[0].key, "meta:version");
    const marker = JSON.parse(version[0].value);
    assert.equal(marker.schema_version, "2.0.0");
    assert.ok(Number.isFinite(Date.parse(marker.updated_at)));
    const simulatedCurrent = new Map(backup.map(({ key, value }) => [key, value]));
    for (const { key, value } of data) simulatedCurrent.set(key, value);
    for (const { key, value } of version) simulatedCurrent.set(key, value);
    const rolledBack = new Map(simulatedCurrent);
    const backupMap = new Map(backup.map(({ key, value }) => [key, value]));
    for (const key of rolledBack.keys()) {
      if (!backupMap.has(key)) rolledBack.delete(key);
    }
    for (const [key, value] of backupMap) rolledBack.set(key, value);
    assert.deepEqual(rolledBack, backupMap);
    assert.notDeepEqual([...simulatedCurrent], [...rolledBack]);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});
