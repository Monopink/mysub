import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

export const CURRENT_SCHEMA = "2.0.0";
const VERSION_KEY = "meta:version";

function fail(message) {
  throw new Error(`Migration preflight failed: ${message}`);
}

function decodeValue(entry) {
  if (typeof entry.value !== "string") return entry.value;
  try {
    return JSON.parse(entry.value);
  } catch {
    return entry.value;
  }
}

function encode(entry) {
  return { key: entry.key, value: JSON.stringify(entry.value) };
}

export function createMigrationPlan(entries, mapping) {
  if (!Array.isArray(entries) || !mapping || typeof mapping !== "object") {
    fail("input must be a KV export array and a mapping object");
  }
  const byKey = new Map();
  for (const item of entries) {
    if (!item || typeof item.key !== "string" || byKey.has(item.key)) {
      fail("KV export contains a missing or duplicate key");
    }
    byKey.set(item.key, { key: item.key, value: decodeValue(item) });
  }
  const current = byKey.get(VERSION_KEY);
  if (current) {
    const schema = current.value?.schema_version;
    if (schema === CURRENT_SCHEMA) fail(`input already has schema ${CURRENT_SCHEMA}`);
    if (schema && schema !== "1.0.0") fail(`unsupported source schema ${schema}`);
  }

  const sourceMappings = mapping.sources ?? {};
  const scenarioMappings = mapping.scenarios ?? {};
  const sourceKeys = [...byKey.keys()].filter((key) => key.startsWith("source:"));
  const missingSources = sourceKeys
    .map((key) => key.slice("source:".length))
    .filter((id) => !Object.hasOwn(sourceMappings, id));
  const extraSources = Object.keys(sourceMappings).filter((id) => !byKey.has(`source:${id}`));
  if (missingSources.length || extraSources.length) {
    fail(`source mappings must match stored IDs; missing=[${missingSources.join(", ")}], unknown=[${extraSources.join(", ")}]`);
  }

  const sources = new Map();
  for (const key of sourceKeys) {
    const source = byKey.get(key).value;
    const id = key.slice("source:".length);
    const choice = sourceMappings[id];
    if (!choice || !["node", "subscription"].includes(choice.kind) ||
      !Array.isArray(choice.tags) || choice.tags.some((tag) => typeof tag !== "string")) {
      fail(`source ${id} requires an explicit kind and string tags array`);
    }
    const input = source.input ?? source.url;
    if (typeof input !== "string" || !input.trim()) fail(`source ${id} has no input/url`);
    const { url: _legacyUrl, ...rest } = source;
    const tags = [...new Set(choice.tags.map((tag) => tag.trim()).filter(Boolean))];
    sources.set(id, { ...rest, id, kind: choice.kind, input: input.trim(), tags });
  }

  const profiles = [...byKey.values()].filter((item) => item.key.startsWith("profile:"));
  const missingScenarios = profiles
    .map(({ value }) => value?.id)
    .filter((id) => typeof id !== "string" || !Object.hasOwn(scenarioMappings, id));
  const extraScenarios = Object.keys(scenarioMappings).filter(
    (id) => !byKey.has(`profile:${id}`)
  );
  if (missingScenarios.length || extraScenarios.length) {
    fail(`scenario mappings must match stored profile IDs; missing=[${missingScenarios.join(", ")}], unknown=[${extraScenarios.join(", ")}]`);
  }

  const templateRefs = new Map();
  for (const profile of profiles) {
    const scenario = scenarioMappings[profile.value.id];
    if (!scenario || typeof scenario.templateRef !== "string" || !scenario.templateRef.trim()) {
      fail(`scenario for profile ${profile.value.id} requires templateRef`);
    }
    if (!Array.isArray(profile.value.sourceIds)) {
      fail(`profile ${profile.value.id} sourceIds must be an array`);
    }
    const sourceIds = profile.value.sourceIds;
    for (const id of sourceIds) {
      if (!sources.has(id)) fail(`profile ${profile.value.id} references missing source:${id}`);
    }
    const templateRef = scenario.templateRef.trim();
    const roleAwareScenario = [
      "embedded://base/config/personal.ini",
      "embedded://base/config/shared.ini",
    ].includes(templateRef);
    if (roleAwareScenario) {
      let enabledPrimaryCount = 0;
      for (const id of sourceIds) {
        const { kind, tags, enabled } = sources.get(id);
        const primary = tags.includes("primary");
        const backup = tags.includes("backup");
        if (kind === "node") {
          if (primary || backup) {
            fail(`node source ${id} in ${profile.value.id} cannot have primary/backup role tags`);
          }
          continue;
        }
        if (enabled === false) continue;
        if (primary === backup) {
          fail(`enabled subscription source ${id} in ${profile.value.id} requires exactly one primary or backup tag`);
        }
        if (primary) enabledPrimaryCount += 1;
      }
      if (profile.value.enabled !== false && enabledPrimaryCount === 0) {
        fail(`enabled Personal/Shared profile ${profile.value.id} requires at least one enabled primary subscription`);
      }
    }
    if (typeof profile.value.templateId !== "string") {
      fail(`profile ${profile.value.id} has no templateId`);
    }
    const templateKey = `template:${profile.value.templateId}`;
    if (!byKey.has(templateKey)) fail(`profile ${profile.value.id} references missing ${templateKey}`);
    const priorRef = templateRefs.get(templateKey);
    if (priorRef && priorRef !== scenario.templateRef.trim()) {
      fail(`${templateKey} is shared by scenarios with different templateRef values`);
    }
    templateRefs.set(templateKey, templateRef);
  }

  for (const [key, item] of byKey) {
    if (!key.startsWith("template:") || templateRefs.has(key)) continue;
    const ref = item.value?.ref ?? item.value?.url;
    if (typeof ref !== "string" || !ref.trim()) fail(`unreferenced ${key} has no ref/url`);
    templateRefs.set(key, ref.trim());
  }

  const writes = Array.from(sources, ([id, value]) => ({ key: `source:${id}`, value }));
  for (const [key, ref] of templateRefs) {
    const template = byKey.get(key).value;
    const { url: _legacyUrl, ...rest } = template;
    writes.push({ key, value: { ...rest, id: template.id ?? key.slice("template:".length), ref } });
  }

  const version = {
    key: VERSION_KEY,
    value: { schema_version: CURRENT_SCHEMA, updated_at: "SET_AT_APPLY_TIME" },
  };
  return {
    format: "mysub-kv-migration-plan-v1",
    fromSchema: current?.value?.schema_version ?? "legacy-unmarked",
    toSchema: CURRENT_SCHEMA,
    writes,
    version,
    expected: {
      sourceIds: [...sources.keys()].sort(),
      profileIds: profiles.map(({ value }) => value.id).sort(),
      templateIds: [...templateRefs.keys()].map((key) => key.slice("template:".length)).sort(),
      aliases: [...byKey.values()].filter((item) => item.key.startsWith("alias:")).map(({ key, value }) => ({
        key,
        value,
      })),
      profiles: profiles.map(({ value }) => ({
        id: value.id,
        sourceIds: value.sourceIds,
        templateId: value.templateId,
      })),
    },
  };
}

export async function writeApplyFiles(plan, outputDir) {
  if (plan?.format !== "mysub-kv-migration-plan-v1") fail("invalid migration plan");
  await mkdir(outputDir, { recursive: true });
  const dataPath = join(outputDir, "01-data-put.json");
  const versionPath = join(outputDir, "02-version-put.json");
  await writeFile(dataPath, JSON.stringify(plan.writes.map(encode), null, 2) + "\n");
  const version = {
    ...plan.version,
    value: { ...plan.version.value, updated_at: new Date().toISOString() },
  };
  await writeFile(versionPath, JSON.stringify([encode(version)], null, 2) + "\n");
  await writeFile(join(outputDir, "verify.json"), JSON.stringify(plan.expected, null, 2) + "\n");
  return { dataPath, versionPath };
}

async function readJson(path) {
  return JSON.parse(await readFile(path, "utf8"));
}

async function main(args) {
  const [command, ...rest] = args;
  const options = Object.fromEntries(rest.map((arg, index) =>
    arg.startsWith("--") ? [arg.slice(2), rest[index + 1]] : []
  ));
  if (command === "plan" && options.input && options.mapping && options.out) {
    const plan = createMigrationPlan(await readJson(options.input), await readJson(options.mapping));
    await mkdir(dirname(options.out), { recursive: true });
    await writeFile(options.out, JSON.stringify(plan, null, 2) + "\n");
    console.log(`Preflight passed: ${plan.writes.length} data writes; version marker last.`);
    return;
  }
  if (command === "apply" && options.plan && options.out) {
    const plan = await readJson(options.plan);
    const paths = await writeApplyFiles(plan, options.out);
    console.log(`Apply files written: ${Object.values(paths).join(", ")}; version marker is in the final file. Existing cache keys remain untouched and are ignored by the V2 output namespace.`);
    return;
  }
  throw new Error("Usage: node scripts/kv-migration.mjs plan --input backup.json --mapping mapping.json --out plan.json | apply --plan plan.json --out apply-dir");
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  main(process.argv.slice(2)).catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
