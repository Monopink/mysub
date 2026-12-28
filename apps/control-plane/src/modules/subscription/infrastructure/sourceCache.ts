import { getCloudflareContext } from "@opennextjs/cloudflare";
import type { Source } from "@/modules/subscription/domain/entities";
import { assertKvSchema } from "@/modules/subscription/infrastructure/kvClient";

type KvNamespaceLike = {
  get(key: string): Promise<string | null>;
  put(key: string, value: string, options?: { expirationTtl?: number }): Promise<void>;
};

export type CachePolicy = {
  freshMs: number;
  staleMs: number;
  ttlSeconds: number;
};

export type SourceSnapshot = {
  state: "fresh" | "stale" | "unusable";
  body: string;
  version: string;
  fetchedAtMs: number;
  expiresAtMs: number;
  status: number;
  contentType: string | null;
  headers: Headers;
};

export type SourceSnapshotContext = {
  key: string;
  sourceId: string;
  sourceInput: string;
  requestHeaders: Array<[string, string]>;
  globalGeneration: string;
  sourceGeneration: string;
  snapshot: SourceSnapshot | null;
  outcome: "new" | "fresh" | "fallback" | "auth" | "missing";
};

type StoredSnapshot = {
  schemaVersion: 1;
  body: string;
  version: string;
  fetchedAtMs: number;
  expiresAtMs: number;
  status: number;
  contentType: string | null;
  headers: Array<[string, string]>;
};

type SnapshotValidation = (
  body: string,
  metadata: { status: number; contentType: string | null; headers: Headers }
) => boolean | Promise<boolean>;

const FRESH_DEFAULT_SECONDS = 300;
const STALE_DEFAULT_SECONDS = 3600;
const MIN_TTL_SECONDS = 60;
const FETCH_TIMEOUT_MS = 30_000;
const GENERATION_PREFIX = "cache:generation:";
const SNAPSHOT_PREFIX = "cache:source:";
const LAST_SUCCESS_PREFIX = "cache:source:last-success:";
type Refreshes = {
  active: number;
  started: number;
  committed: number;
};
const refreshes = new Map<string, Refreshes>();
const commitQueues = new Map<string, Promise<void>>();
const pendingRevocations = new Map<string, string>();

function positiveInt(raw: string | undefined, fallback: number): number {
  const parsed = Number.parseInt(raw ?? "", 10);
  return Number.isFinite(parsed) && parsed > 0 ? parsed : fallback;
}

export function getCachePolicy(): CachePolicy {
  const freshSeconds = positiveInt(process.env.SUB_CACHE_FRESH_SECONDS, FRESH_DEFAULT_SECONDS);
  const staleSeconds = Math.max(
    positiveInt(process.env.SUB_CACHE_STALE_SECONDS, STALE_DEFAULT_SECONDS),
    freshSeconds
  );
  return {
    freshMs: freshSeconds * 1000,
    staleMs: staleSeconds * 1000,
    ttlSeconds: Math.max(staleSeconds + 120, MIN_TTL_SECONDS),
  };
}

function canonicalJson(value: unknown): string {
  const normalize = (item: unknown): unknown => {
    if (Array.isArray(item)) return item.map(normalize);
    if (item && typeof item === "object") {
      return Object.fromEntries(
        Object.keys(item)
          .sort()
          .map((key) => [key, normalize((item as Record<string, unknown>)[key])])
      );
    }
    return item;
  };
  return JSON.stringify(normalize(value)) ?? "null";
}

export async function cacheDigest(value: unknown): Promise<string> {
  const bytes = new TextEncoder().encode(canonicalJson(value));
  const digest = await crypto.subtle.digest("SHA-256", bytes);
  return Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("");
}

async function getKv(): Promise<KvNamespaceLike | null> {
  let kv: KvNamespaceLike | null;
  try {
    const context = await getCloudflareContext({ async: true });
    kv = (context.env as { MYSUB_KV?: KvNamespaceLike }).MYSUB_KV ?? null;
  } catch {
    return null;
  }
  if (kv) await assertKvSchema(kv);
  return kv;
}

type GenerationScope = "global" | "source" | "alias";

async function generationKey(kind: GenerationScope, id?: string): Promise<string> {
  const identity = kind === "global" ? ["global"] : [kind, id ?? ""];
  return `${GENERATION_PREFIX}${await cacheDigest(identity)}`;
}

function newGeneration(): string {
  return crypto.randomUUID();
}

export async function getCacheGeneration(
  kind: GenerationScope,
  id?: string
): Promise<string> {
  const kv = await getKv();
  if (!kv) throw new Error("cache storage unavailable");
  const key = await generationKey(kind, id);
  if (pendingRevocations.has(key) || commitQueues.has(key)) {
    return withCommitLock(key, async () => {
      const pending = pendingRevocations.get(key);
      if (!pending) return (await kv.get(key)) ?? "0";
      await kv.put(key, pending);
      pendingRevocations.delete(key);
      return pending;
    });
  }
  return (await kv.get(key)) ?? "0";
}

export async function invalidateCacheGeneration(
  kind: GenerationScope,
  id?: string
): Promise<string> {
  const generation = newGeneration();
  const kv = await getKv();
  if (!kv) throw new Error("cache storage unavailable");
  const key = await generationKey(kind, id);
  await withCommitLock(key, async () => {
    await kv.put(key, generation);
    pendingRevocations.delete(key);
  });
  return generation;
}

async function revokeSource(sourceId: string, kv: KvNamespaceLike) {
  const key = await generationKey("source", sourceId);
  const generation = newGeneration();
  await withCommitLock(key, async () => {
    pendingRevocations.set(key, generation);
    await kv.put(key, generation);
    pendingRevocations.delete(key);
  });
}

function lastSuccessKey(sourceId: string): Promise<string> {
  return cacheDigest(["source-last-success", sourceId]).then(
    (digest) => `${LAST_SUCCESS_PREFIX}${digest}`
  );
}

export async function getSourceLastSuccessAt(sourceId: string): Promise<number | null> {
  const kv = await getKv();
  if (!kv) return null;
  try {
    const value = await kv.get(await lastSuccessKey(sourceId));
    if (!value) return null;
    const timestamp = Number(value);
    return Number.isFinite(timestamp) && timestamp > 0 ? timestamp : null;
  } catch {
    return null;
  }
}

function headerEntries(headers: Headers): Array<[string, string]> {
  return Array.from(headers.entries()).sort(([left], [right]) => left.localeCompare(right));
}

function toSnapshot(
  record: StoredSnapshot,
  now: number,
  policy: CachePolicy
): SourceSnapshot {
  const age = Math.max(0, now - record.fetchedAtMs);
  const state =
    age <= policy.freshMs ? "fresh" : age <= policy.staleMs ? "stale" : "unusable";
  return {
    state,
    body: record.body,
    version: record.version,
    fetchedAtMs: record.fetchedAtMs,
    expiresAtMs: record.expiresAtMs,
    status: record.status,
    contentType: record.contentType,
    headers: new Headers(record.headers),
  };
}

export async function readSourceSnapshot(
  source: Source,
  headers: Headers,
  globalGeneration: string,
  sourceGeneration?: string,
): Promise<SourceSnapshotContext | null> {
  if (source.kind !== "subscription") return null;
  sourceGeneration ??= await getCacheGeneration("source", source.id);
  const requestHeaders = headerEntries(headers);
  const identity = {
    sourceId: source.id,
    sourceUpdatedAt: source.updatedAt,
    kind: source.kind,
    input: source.input,
    headers: requestHeaders,
    globalGeneration,
    sourceGeneration,
  };
  const key = `${SNAPSHOT_PREFIX}${await cacheDigest(identity)}`;
  const context = {
    key,
    sourceId: source.id,
    sourceInput: source.input,
    requestHeaders,
    globalGeneration,
    sourceGeneration,
    snapshot: null,
    outcome: "missing",
  } satisfies SourceSnapshotContext;
  const kv = await getKv();
  if (!kv) return context;
  try {
    const raw = await kv.get(key);
    if (!raw) return context;
    const record = JSON.parse(raw) as StoredSnapshot;
    if (
      record.schemaVersion !== 1 ||
      typeof record.body !== "string" ||
      typeof record.version !== "string" ||
      !Number.isFinite(record.fetchedAtMs) ||
      !Number.isFinite(record.expiresAtMs) ||
      !Array.isArray(record.headers)
    ) {
      return context;
    }
    const snapshot = toSnapshot(record, Date.now(), getCachePolicy());
    return {
      ...context,
      snapshot,
      outcome:
        snapshot.state === "fresh"
          ? "fresh"
          : snapshot.state === "stale"
            ? "fallback"
            : "missing",
    };
  } catch {
    return context;
  }
}

function responseMetadata(response: Response): {
  status: number;
  contentType: string | null;
  headers: Headers;
} {
  const headers = new Headers();
  for (const name of [
    "content-type",
    "etag",
    "last-modified",
    "content-encoding",
    "subscription-userinfo",
  ]) {
    const value = response.headers.get(name);
    if (value !== null) headers.set(name, value);
  }
  return { status: response.status, contentType: response.headers.get("content-type"), headers };
}

function usableFallback(context: SourceSnapshotContext): SourceSnapshot | null {
  return context.snapshot && context.snapshot.expiresAtMs > Date.now() ? context.snapshot : null;
}

function missing(context: SourceSnapshotContext): SourceSnapshotContext {
  return { ...context, snapshot: null, outcome: "missing" };
}

async function failureResult(context: SourceSnapshotContext): Promise<SourceSnapshotContext> {
  const snapshot = await generationsMatch(context) ? usableFallback(context) : null;
  return { ...context, snapshot, outcome: snapshot ? "fallback" : "missing" };
}

async function generationsMatch(context: SourceSnapshotContext): Promise<boolean> {
  try {
    const [sourceGeneration, globalGeneration] = await Promise.all([
      getCacheGeneration("source", context.sourceId),
      getCacheGeneration("global"),
    ]);
    return sourceGeneration === context.sourceGeneration && globalGeneration === context.globalGeneration;
  } catch {
    return false;
  }
}

async function withCommitLock<T>(key: string, commit: () => Promise<T>): Promise<T> {
  const previous = commitQueues.get(key);
  let release!: () => void;
  const tail = new Promise<void>((resolve) => { release = resolve; });
  commitQueues.set(key, tail);
  await previous;
  try {
    return await commit();
  } finally {
    release();
    if (commitQueues.get(key) === tail) commitQueues.delete(key);
  }
}

export async function loadSourceSnapshot(
  context: SourceSnapshotContext,
  validate: SnapshotValidation,
  options: { force?: boolean; requireWrite?: boolean } = {}
): Promise<SourceSnapshotContext> {
  const previous = context.snapshot;
  if (!options.force && previous?.state === "fresh") {
    if (!(await generationsMatch(context)) || !usableFallback(context)) return missing(context);
    return { ...context, outcome: "fresh" };
  }
  const kv = await getKv();
  if (!kv || !(await generationsMatch(context))) return missing(context);

  const controller = new AbortController();
  const state = refreshes.get(context.key) ?? {
    active: 0, started: 0, committed: 0,
  };
  refreshes.set(context.key, state);
  state.active += 1;
  const ticket = ++state.started;
  const timer = setTimeout(() => controller.abort(), FETCH_TIMEOUT_MS);
  try {
    const response = await fetch(context.sourceInput, {
      method: "GET",
      headers: new Headers(context.requestHeaders),
      cache: "no-store",
      signal: controller.signal,
    });
    if (response.status === 401 || response.status === 403) {
      try {
        await revokeSource(context.sourceId, kv);
      } catch {
        // Pending revocations fence this isolate and retry on the next generation read.
        console.error("[sub-cache] source revocation write failed");
      }
      return { ...context, snapshot: null, outcome: "auth" };
    }
    if (!response.ok) return failureResult(context);
    const body = await response.text();
    const metadata = responseMetadata(response);
    if (!(await validate(body, metadata))) {
      return failureResult(context);
    }
    const headers = headerEntries(metadata.headers);
    const version = await cacheDigest({
      body,
      status: metadata.status,
      contentType: metadata.contentType,
      headers,
    });
    return await withCommitLock(context.key, async () => {
      if (!(await generationsMatch(context)) || ticket < state.committed) return missing(context);
      const fetchedAtMs = Date.now();
      const policy = getCachePolicy();
      const record: StoredSnapshot = {
        schemaVersion: 1,
        body,
        version,
        fetchedAtMs,
        expiresAtMs: fetchedAtMs + policy.staleMs,
        status: metadata.status,
        contentType: metadata.contentType,
        headers,
      };
      state.committed = ticket;
      try {
        await kv.put(context.key, JSON.stringify(record), { expirationTtl: policy.ttlSeconds });
      } catch {
        // The validated response remains usable even when cache storage is degraded.
        return options.requireWrite ? missing(context) :
          await generationsMatch(context)
            ? { ...context, snapshot: toSnapshot(record, fetchedAtMs, policy), outcome: "new" }
            : missing(context);
      }
      if (!(await generationsMatch(context))) return missing(context);
      try {
        await kv.put(await lastSuccessKey(context.sourceId), String(fetchedAtMs));
      } catch {
        // Last-success display is best effort when cache storage is degraded.
      }
      return {
        ...context,
        snapshot: toSnapshot(record, fetchedAtMs, policy),
        outcome: "new",
      };
    });
  } catch {
    return failureResult(context);
  } finally {
    clearTimeout(timer);
    state.active -= 1;
    if (state.active === 0) refreshes.delete(context.key);
  }
}
