import { NextResponse } from "next/server";
import { getCloudflareContext } from "@opennextjs/cloudflare";
import type {
  AliasMapping,
  ConversionDiagnostic,
  Profile,
  PullDiagnostic,
  PullLog,
  QuanxMitm,
  Source,
  SubscriptionErrorCode,
  TargetType,
  Template,
} from "@/modules/subscription/domain/entities";
import { assertAlias } from "@/modules/subscription/domain/rules";
import { kvGetJson, kvSetJson } from "@/modules/subscription/infrastructure/kvClient";
import {
  cacheDigest,
  getCacheGeneration,
  getCachePolicy,
  loadSourceSnapshot,
  readSourceSnapshot,
  type SourceSnapshotContext,
} from "@/modules/subscription/infrastructure/sourceCache";
import { clientIpFromHeaders } from "@/modules/subscription/interface/http";
import { resolveSourceUserAgent } from "@/modules/subscription/infrastructure/converterTargets";
import { getSubscriptionService } from "@/modules/subscription/interface/container";
import {
  conversionFailureFromHeaders,
  conversionMessage,
} from "@/modules/subscription/interface/conversionDiagnostics";

const RESERVED_ALIASES = new Set([
  "api",
  "admin",
  "health",
  "favicon.ico",
  "robots.txt",
  "sitemap.xml",
]);

type AliasFailureBody = "Not Found" | "Invalid target!" | null;

function aliasErrorStatus(status: number): number {
  return status >= 400 && status < 500 ? status : 500;
}

export function aliasFailureResponse(
  status = 500,
  body: AliasFailureBody = null
): NextResponse {
  const response = new NextResponse(body, { status });
  response.headers.set("cache-control", "no-store");
  if (body === null) response.headers.set("content-length", "0");
  return response;
}

type ResolvedAlias = {
  alias: AliasMapping;
  profile: Profile;
  template: Template;
  sources: Source[];
};

const OUTPUT_CACHE_SCHEMA = 4;

type SubscriptionCacheRecord = {
  schemaVersion: typeof OUTPUT_CACHE_SCHEMA;
  signature: string;
  body: string;
  status: number;
  contentType: string;
  subscriptionUserInfo: string | null;
  updatedAtMs: number;
  expiresAtMs: number;
  diagnostic: PullDiagnostic;
};

type RulesetDiag = {
  total?: number;
  inline?: number;
  fetchOk?: number;
  fetchFail?: number;
  forwarded?: number;
  failSample?: string;
};

const SUBSCRIPTION_URL_HEADER = "x-subscription-url";
const RULESET_HEADER_TOTAL = "x-sub-ruleset-total";
const RULESET_HEADER_INLINE = "x-sub-ruleset-inline";
const RULESET_HEADER_FETCH_OK = "x-sub-ruleset-fetch-ok";
const RULESET_HEADER_FETCH_FAIL = "x-sub-ruleset-fetch-fail";
const RULESET_HEADER_FAIL_SAMPLE = "x-sub-ruleset-fail-sample";
const CONVERSION_REVISION_HEADER = "x-sub-conversion-revision";

type ManagedConverterSource = Pick<Source, "id" | "name" | "kind" | "input" | "tags"> & {
  subscription?: { body: string; userInfo?: string | null };
};

type ManagedConversion = {
  sources: ManagedConverterSource[];
  sourceUserAgent: string;
  mitm?: QuanxMitm;
  quanxResource?: string;
  preview?: boolean;
};

class ConverterTimeoutError extends Error {}

type TargetResolution = {
  target: TargetType;
  targetSource: "user-agent" | "fixed";
  clientName: string | null;
  clientVersion: string | null;
  surgeVersion: number | null;
  clashNewName: boolean | null;
  sourceUserAgent: string;
  conversionRevision: string;
};

function sanitizeHeaderValue(value: string | undefined | null): string | undefined {
  const normalized = value?.trim();
  if (!normalized) {
    return undefined;
  }
  if (normalized.includes("\r") || normalized.includes("\n")) {
    return undefined;
  }
  return normalized;
}

function resolveTemplateRef(templateRefRaw: string): string {
  const templateRef = templateRefRaw.trim();
  if (!templateRef) {
    throw new Error("template.ref is required");
  }
  if (templateRef.startsWith("embedded://base/")) {
    return templateRef;
  }
  let parsed: URL;
  try {
    parsed = new URL(templateRef);
  } catch {
    throw new Error("template.ref must be a valid absolute URL or embedded://base/... reference");
  }
  if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
    throw new Error("template.ref must use http, https, or embedded://base/...");
  }
  return templateRef;
}

function requestProfile(profile: Profile, params: URLSearchParams): Profile {
  for (const key of ["target", "list", "resource"]) {
    if (params.getAll(key).length > 1) {
      throw new Error(`${key} must be specified once`);
    }
  }
  const resource = params.get("resource");
  if (resource !== null) {
    if (!/^[a-z][a-z0-9-]{0,31}$/.test(resource) || params.has("target") || params.has("list")) {
      throw new Error("invalid Quantumult X resource request");
    }
    return { ...profile, target: "quanx", converterOptions: { ...profile.converterOptions, list: true } };
  }
  let list = profile.converterOptions.list ?? false;
  if (params.has("list")) {
    const value = params.get("list")!.toLowerCase();
    if (["true", "1", "yes", "on"].includes(value)) {
      list = true;
    } else if (["false", "0", "no", "off"].includes(value)) {
      list = false;
    } else {
      throw new Error("list must be a boolean");
    }
  }
  return {
    ...profile,
    target: params.get("target") ?? profile.target,
    converterOptions: { ...profile.converterOptions, list },
  };
}

function subscriptionUrl(request: Request): string {
  const url = new URL(request.url);
  url.search = "";
  url.hash = "";
  return url.toString();
}

function buildConverterUrl(
  alias: string,
  profile: Profile,
  template: Template,
  selection: TargetResolution
): URL {
  const upstream = new URL("https://converter.internal/sub");
  upstream.searchParams.set("target", selection.target);
  upstream.searchParams.set("config", resolveTemplateRef(template.ref));

  const options = profile.converterOptions;
  const setStringOption = (key: string, value: string | undefined) => {
    const normalized = value?.trim();
    if (normalized) {
      upstream.searchParams.set(key, normalized);
    }
  };
  const setBooleanOption = (key: string, value: boolean | undefined) => {
    if (typeof value === "boolean") {
      upstream.searchParams.set(key, value ? "true" : "false");
    }
  };
  const setNumberOption = (key: string, value: number | undefined) => {
    if (typeof value === "number" && Number.isFinite(value) && value > 0) {
      upstream.searchParams.set(key, String(value));
    }
  };

  setStringOption("include", options.include);
  setStringOption("exclude", options.exclude);
  setStringOption("rename", options.rename);
  setStringOption("sort_script", options.sortScript);
  setStringOption("filter", options.filter);

  setBooleanOption("add_emoji", options.addEmoji);
  setBooleanOption("remove_emoji", options.removeEmoji);
  setBooleanOption("append_type", options.appendType);
  setBooleanOption("append_info", options.appendInfo);
  setBooleanOption("insert", options.insert);
  setBooleanOption("prepend", options.prepend);
  setBooleanOption("tfo", options.tfo);
  setBooleanOption("udp", options.udp);
  setBooleanOption("scv", options.scv);
  setBooleanOption("tls13", options.tls13);
  setBooleanOption("list", options.list);
  setBooleanOption("sort", options.sort);
  setBooleanOption("fdn", options.fdn);
  setBooleanOption("new_name", selection.clashNewName ?? undefined);
  setBooleanOption("strict", options.strict);
  setBooleanOption("script", options.script);
  setBooleanOption("classic", options.classic);
  setBooleanOption("expand", options.expand);

  setNumberOption("interval", options.interval);
  if (selection.surgeVersion !== null) {
    upstream.searchParams.set("ver", String(selection.surgeVersion));
  }
  setNumberOption("append_info_n", options.appendInfoN);

  const filename = alias;
  upstream.searchParams.set("filename", filename);
  return upstream;
}

function targetResolutionUrl(profile: Profile, template: Template): URL {
  const url = new URL("https://converter.internal/target/resolve");
  url.searchParams.set("target", profile.target);
  url.searchParams.set("list", String(profile.converterOptions.list ?? false));
  url.searchParams.set("config", resolveTemplateRef(template.ref));
  if (profile.converterOptions.ver !== undefined) {
    url.searchParams.set("ver", String(profile.converterOptions.ver));
  }
  if (profile.converterOptions.newName !== undefined) {
    url.searchParams.set("new_name", String(profile.converterOptions.newName));
  }
  return url;
}

function isTargetResolution(selection: TargetResolution): boolean {
  return typeof selection.target === "string" && selection.target !== "auto" &&
    ["user-agent", "fixed"].includes(selection.targetSource) &&
    Boolean(sanitizeHeaderValue(selection.sourceUserAgent)) &&
    typeof selection.conversionRevision === "string" &&
    /^[a-f0-9]{32}$/.test(selection.conversionRevision) &&
    (selection.surgeVersion === null ||
      (Number.isInteger(selection.surgeVersion) && selection.surgeVersion >= 0)) &&
    (selection.clashNewName === null || typeof selection.clashNewName === "boolean");
}

type ConverterService = {
  fetch(input: RequestInfo | URL, init?: RequestInit): Promise<Response>;
};

declare global {
  interface CloudflareEnv {
    CONVERTER_SERVICE?: ConverterService;
  }
}

function isAbortError(error: unknown): boolean {
  if (!(error instanceof Error)) {
    return false;
  }
  return error.name === "AbortError" || error.message.includes("aborted");
}

async function proxyConverter(
  request: Request,
  url: URL,
  managed?: ManagedConversion
): Promise<Response> {
  const ctx = await getCloudflareContext({ async: true });
  const service = ctx.env.CONVERTER_SERVICE;
  if (!service) {
    throw new Error("Cloudflare service binding `CONVERTER_SERVICE` is required");
  }
  const timeoutMs = Number.parseInt(process.env.SUBCONVERTER_TIMEOUT_MS ?? "45000", 10);
  const effectiveTimeoutMs = Number.isFinite(timeoutMs) && timeoutMs > 0 ? timeoutMs : 45000;
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), effectiveTimeoutMs);
  const passthroughHeaders = new Headers();
  const ua = request.headers.get("user-agent");
  if (ua) {
    passthroughHeaders.set("user-agent", ua);
  }
  let body: string | undefined;
  passthroughHeaders.set(SUBSCRIPTION_URL_HEADER, subscriptionUrl(request));
  if (managed) {
    passthroughHeaders.set("content-type", "application/json");
    body = JSON.stringify({
      query: url.searchParams.toString(),
      sources: managed.sources.map(({ id, kind, input, tags, subscription }) => ({
        id, kind, input, tags, subscription,
      })),
      sourceUserAgent: managed.sourceUserAgent,
      quanxMitm: managed.mitm,
      quanxResource: managed.quanxResource,
      preview: managed.preview,
    });
    url = new URL(url.pathname, url.origin);
  }
  try {
    return await service.fetch(url.toString(), {
      method: managed ? "POST" : "GET",
      body,
      headers: passthroughHeaders,
      signal: controller.signal,
      cache: "no-store",
    });
  } catch (error) {
    if (isAbortError(error)) {
      throw new ConverterTimeoutError(`converter request timeout after ${effectiveTimeoutMs}ms`);
    }
    throw error;
  } finally {
    clearTimeout(timer);
  }
}

function createSubscriptionHeaders(
  body: string,
  contentType: string,
  subscriptionUserInfo: string | null,
): Headers {
  const headers = new Headers();
  headers.set("content-type", contentType);
  headers.set("vary", "User-Agent");
  headers.set("cache-control", "private, no-store");
  headers.set("content-length", new TextEncoder().encode(body).length.toString());
  if (subscriptionUserInfo &&
      /^upload=\d+; download=\d+; total=\d+(?:; expire=-?\d+)?$/.test(subscriptionUserInfo)) {
    headers.set("subscription-userinfo", subscriptionUserInfo);
  }
  return headers;
}

function parsePositiveHeaderInt(value: string | null): number | undefined {
  if (!value) {
    return undefined;
  }
  const parsed = Number.parseInt(value, 10);
  if (!Number.isFinite(parsed) || parsed < 0) {
    return undefined;
  }
  return parsed;
}

function readRulesetDiagFromHeaders(headers: Headers): RulesetDiag | undefined {
  const total = parsePositiveHeaderInt(headers.get(RULESET_HEADER_TOTAL));
  const inline = parsePositiveHeaderInt(headers.get(RULESET_HEADER_INLINE));
  const fetchOk = parsePositiveHeaderInt(headers.get(RULESET_HEADER_FETCH_OK));
  const fetchFail = parsePositiveHeaderInt(headers.get(RULESET_HEADER_FETCH_FAIL));
  const forwarded = parsePositiveHeaderInt(headers.get("x-sub-ruleset-forwarded"));
  const failSample = sanitizeHeaderValue(headers.get(RULESET_HEADER_FAIL_SAMPLE))
    ?.split("|").filter((item) => item === "local ruleset" || /^[a-z0-9.:[\]-]+$/i.test(item))
    .slice(0, 3).join("|") || undefined;
  if (
    total === undefined &&
    inline === undefined &&
    fetchOk === undefined &&
    fetchFail === undefined &&
    forwarded === undefined &&
    !failSample
  ) {
    return undefined;
  }
  return { total, inline, fetchOk, fetchFail, forwarded, failSample };
}

function rulesetDiagFromUpstreamResponse(upstream: Response): RulesetDiag | undefined {
  return readRulesetDiagFromHeaders(upstream.headers);
}

function conversionFailure(
  upstream: Response,
  revision: string,
  rulesetDiag?: RulesetDiag
): SubscriptionErrorCode | undefined {
  if ((rulesetDiag?.fetchFail ?? 0) > 0) return "REQUIRED_RULESETS_UNAVAILABLE";
  if (upstream.ok && upstream.headers.get(CONVERSION_REVISION_HEADER) !== revision) {
    return "CONVERTER_REVISION_MISMATCH";
  }
  return undefined;
}

type SubscriptionDelivery = {
  response: NextResponse;
  status: number;
  resultBytes: number;
  error: string | null;
  diagnostic: PullDiagnostic | null;
};

type DeliveryOptions = {
  mitm?: QuanxMitm;
  quanxResource?: string;
};

async function readCache(cacheKey: string): Promise<SubscriptionCacheRecord | null> {
  try {
    const cached = await kvGetJson<SubscriptionCacheRecord>(cacheKey);
    return cached?.schemaVersion === OUTPUT_CACHE_SCHEMA && cached.body &&
      cached.expiresAtMs > Date.now() ? cached : null;
  } catch {
    console.error("[sub-cache] output read failed");
    return null;
  }
}

export async function validateFetchedSubscription(body: string): Promise<boolean> {
  if (!body.trim()) return false;
  const ctx = await getCloudflareContext({ async: true });
  const response = await ctx.env.CONVERTER_SERVICE?.fetch(
    "https://converter.internal/source/content/validate",
    {
      method: "POST",
      body: JSON.stringify({ body }),
      headers: { "content-type": "application/json" },
      signal: AbortSignal.timeout(10_000),
      cache: "no-store",
    },
  );
  return response?.ok === true;
}

function safePreviewLabel(name: string): string {
  if (name.length > 256 || /[\u0000-\u001f\u007f]|:\/\/|[?&#](?:token|key|auth|password)=/iu.test(name)) {
    return "[redacted]";
  }
  return name;
}

export async function previewProfile(
  request: Request, profile: Profile, template: Template, sources: Source[],
): Promise<NextResponse> {
  const failure = (code: SubscriptionErrorCode, stage: ConversionDiagnostic["stage"], status: number,
    sourceId?: string) => NextResponse.json({ error: conversionMessage(code), code, stage, sourceId }, {
      status, headers: { "cache-control": "private, no-store" },
    });
  const selectionResponse = await proxyConverter(request, targetResolutionUrl(profile, template));
  if (!selectionResponse.ok) {
    return failure("TARGET_RESOLUTION_FAILED", "resolve", aliasErrorStatus(selectionResponse.status));
  }
  const selection = await selectionResponse.json() as TargetResolution;
  if (!isTargetResolution(selection)) return failure("TARGET_RESOLUTION_FAILED", "resolve", 502);
  const sourceUserAgent = resolveSourceUserAgent(selection);
  const sourceHeaders = new Headers({ "user-agent": sourceUserAgent });
  const global = await getCacheGeneration("global");
  const contexts = await Promise.all(sources.map(async (source) => {
    const context = await readSourceSnapshot(source, sourceHeaders, global);
    return context && loadSourceSnapshot(context, validateFetchedSubscription);
  }));
  const convert = sources.map((source, index) => managedSource(source, contexts[index]));
  if (!convert.some(hasSourceInput)) return failure("SOURCE_UNAVAILABLE", "fetch", 502);
  const response = await proxyConverter(request, buildConverterUrl("preview", profile, template, selection), {
    sources: convert, sourceUserAgent, preview: true,
  });
  const rulesets = rulesetDiagFromUpstreamResponse(response);
  const code = conversionFailure(response, selection.conversionRevision, rulesets);
  if (code) return failure(code, "convert", 502);
  if (!response.ok) {
    const { pullDiagnostic } = conversionFailureFromHeaders(response.headers, convert);
    return failure(pullDiagnostic.code, pullDiagnostic.stage, aliasErrorStatus(response.status),
      pullDiagnostic.sourceId);
  }
  const payload = await response.json() as { summary?: {
    sourceNodes?: Record<string, number>;
    eligibleNodes?: Record<string, number>;
    skipped?: Record<string, number>;
    groups?: Record<string, string[]>;
  } };
  const summary = payload.summary;
  if (!summary) return failure("CONVERSION_FAILED", "convert", 502);
  const count = (value: unknown) =>
    typeof value === "number" && Number.isSafeInteger(value) && value >= 0 ? value : undefined;
  return NextResponse.json({
    target: selection.target,
    clientName: selection.clientName,
    partial: !convert.every(hasSourceInput),
    sources: sources.map((source, index) => ({
      id: source.id,
      name: source.name,
      status: source.kind === "node" ? "node" : contexts[index]?.outcome ?? "missing",
      nodes: count(summary.sourceNodes?.[source.id]),
      eligible: count(summary.eligibleNodes?.[source.id]),
    })),
    skipped: Object.fromEntries(Object.entries(summary.skipped ?? {}).filter(
      ([reason, value]) => /^[A-Z_]+$/.test(reason) && count(value) !== undefined
    )),
    groups: Object.fromEntries(Object.entries(summary.groups ?? {}).map(
      ([name, members]) => [safePreviewLabel(name), members.map(safePreviewLabel)]
    )),
  }, { headers: { "cache-control": "private, no-store" } });
}

function managedSource(source: Source, context: SourceSnapshotContext | null): ManagedConverterSource {
  if (source.kind === "node") return source;
  const snapshot = context?.snapshot;
  return {
    ...source,
    input: "",
    subscription: snapshot && snapshot.expiresAtMs > Date.now()
      ? { body: snapshot.body, userInfo: snapshot.headers.get("subscription-userinfo") }
      : undefined,
  };
}

function hasSourceInput(source: ManagedConverterSource): boolean {
  return source.kind === "node" || source.subscription !== undefined;
}

async function fetchAndBuildResponse(
  request: Request,
  sourceUserAgent: string,
  upstreamUrl: URL,
  conversionRevision: string,
  sources: ManagedConverterSource[],
  options: DeliveryOptions
): Promise<SubscriptionDelivery> {
  const upstream = await proxyConverter(request, upstreamUrl, {
    sources,
    sourceUserAgent,
    quanxResource: options.quanxResource,
    mitm: options.mitm,
  });
  const upstreamBody = await upstream.text();
  const rulesetDiag = rulesetDiagFromUpstreamResponse(upstream);
  const failureCode = conversionFailure(upstream, conversionRevision, rulesetDiag) ??
    (upstream.ok && !upstreamBody.trim() ? "NO_NODES" : undefined);
  if (failureCode || !upstream.ok) {
    const parsed = upstream.ok
      ? undefined
      : conversionFailureFromHeaders(upstream.headers, sources);
    const code = failureCode ?? parsed?.pullDiagnostic.code ?? "CONVERSION_FAILED";
    const rulesets = rulesetDiag
      ? { rulesets: rulesetDiag }
      : {};
    const diagnostic: ConversionDiagnostic = {
      ...(parsed?.diagnostic ?? { stage: "convert" }),
      ...rulesets,
    };
    const pullDiagnostic: PullDiagnostic = {
      code,
      ...(parsed?.pullDiagnostic ?? diagnostic),
      converterStatus: upstream.status,
      ...rulesets,
    };
    const message = conversionMessage(code, diagnostic);
    const status = failureCode ? 500 : aliasErrorStatus(upstream.status);
    const responseBody = !failureCode &&
      status === 400 &&
      upstreamBody.trim() === "Invalid target!"
      ? "Invalid target!"
      : null;
    const response = aliasFailureResponse(status, responseBody);
    return {
      response,
      status,
      resultBytes: 0,
      error: message,
      diagnostic: pullDiagnostic,
    };
  }
  const body = upstreamBody;
  const status = upstream.status;
  const resultBytes = new TextEncoder().encode(body).length;
  const headers = createSubscriptionHeaders(
    body,
    upstream.headers.get("content-type") ?? "text/plain; charset=utf-8",
    upstreamUrl.searchParams.get("append_info") === "false" ? null : upstream.headers.get("subscription-userinfo"),
  );
  if (options.mitm) headers.set("Referrer-Policy", "no-referrer");
  return {
    response: new NextResponse(body, { status, headers }),
    status,
    resultBytes,
    error: null,
    diagnostic: {
      code: "OK",
      stage: "convert",
      rulesets: rulesetDiag,
      groups: parsePositiveHeaderInt(upstream.headers.get("x-sub-groups")),
      sources: sources.map((source, index) => ({
        id: source.id,
        name: source.name,
        status: "parsed",
        nodes: parsePositiveHeaderInt(
          upstream.headers.get("x-sub-source-counts")?.split(",")[index] ?? null
        ),
      })),
      forwardedRulesets: rulesetDiag?.forwarded ?? (rulesetDiag && Math.max(0,
        (rulesetDiag.total ?? 0) - (rulesetDiag.inline ?? 0) - (rulesetDiag.fetchOk ?? 0)
      )),
    },
  };
}

async function deliver(
  request: Request,
  resolved: ResolvedAlias,
  selected: TargetResolution,
  upstreamUrl: URL,
  sourceUserAgent: string,
  options: DeliveryOptions,
  schedule?: (refresh: Promise<SubscriptionDelivery>) => void,
): Promise<SubscriptionDelivery> {
  const started = Date.now();
  const [globalGeneration, aliasGeneration, ...sourceGenerations] = await Promise.all([
    getCacheGeneration("global"),
    getCacheGeneration("alias", resolved.alias.alias),
    ...resolved.sources.map(({ id }) => getCacheGeneration("source", id)),
  ]);
  const headers = new Headers({ "user-agent": sourceUserAgent });
  const contexts = await Promise.all(
    resolved.sources.map((source, index) =>
      readSourceSnapshot(source, headers, globalGeneration, sourceGenerations[index])),
  );
  const policy = getCachePolicy();
  const outputIdentity = async (current: (SourceSnapshotContext | null)[]) => {
    const fingerprint = await cacheDigest({
      globalGeneration,
      aliasGeneration,
      alias: resolved.alias.alias,
      aliasUpdatedAt: resolved.alias.updatedAt,
      profile: resolved.profile,
      template: resolved.template,
      upstream: upstreamUrl.search,
      clashClient: selected.target === "clash" || selected.target === "clashr" ? selected.clientName : null,
      revision: selected.conversionRevision,
      resource: options.quanxResource ?? null,
      publicUrl: subscriptionUrl(request),
      sourceUserAgent,
      sources: resolved.sources.map((source, index) => ({
        ...source,
        generation: sourceGenerations[index],
        snapshotKey: current[index]?.key,
        contentVersion: current[index]?.snapshot?.version,
      })),
    });
    return { key: `cache:v2:output:${fingerprint}`, fingerprint };
  };
  const complete = (items: (SourceSnapshotContext | null)[]) => items.every(
    (entry, index) => resolved.sources[index].kind === "node" ||
      (entry?.snapshot && entry.snapshot.expiresAtMs > Date.now()),
  );
  const generationCurrent = async (items: (SourceSnapshotContext | null)[]) => {
    const used = resolved.sources.map((source, index) =>
      source.kind === "node" || Boolean(items[index]?.snapshot));
    try {
      const current = await Promise.all([
        getCacheGeneration("global"),
        getCacheGeneration("alias", resolved.alias.alias),
        ...resolved.sources.map((source, index) =>
          used[index] ? getCacheGeneration("source", source.id) : null),
      ]);
      return current[0] === globalGeneration && current[1] === aliasGeneration &&
        used.every((usedSource, index) => !usedSource || sourceGenerations[index] === current[index + 2]);
    } catch {
      return false;
    }
  };
  const cached = !options.mitm && complete(contexts) ? await outputIdentity(contexts) : null;
  const saved = cached ? await readCache(cached.key) : null;
  if (schedule && saved && cached?.fingerprint === saved.signature &&
      await generationCurrent(contexts)) {
    const stale = Date.now() - saved.updatedAtMs >= policy.freshMs ||
      contexts.some((entry) => entry?.snapshot?.state === "stale");
    if (stale) schedule(deliver(request, resolved, selected, upstreamUrl, sourceUserAgent, options));
    return {
      response: new NextResponse(saved.body, {
        status: saved.status,
        headers: createSubscriptionHeaders(saved.body, saved.contentType, saved.subscriptionUserInfo),
      }),
      status: saved.status,
      resultBytes: new TextEncoder().encode(saved.body).length,
      error: null,
      diagnostic: {
        ...saved.diagnostic,
        outputCache: stale ? "stale" : "fresh",
        sourceCache: "not-used",
        sources: undefined,
        generatedSourceCache: saved.diagnostic.sourceCache,
        generatedSources: saved.diagnostic.sources,
      },
    };
  }

  const refreshed = await Promise.all(contexts.map((entry) =>
    entry ? loadSourceSnapshot(entry, validateFetchedSubscription, { force: !schedule }) : null
  ));
  const managedSources = resolved.sources.map((source, index) => managedSource(source, refreshed[index]));
  const sources: NonNullable<PullDiagnostic["sources"]> = [];
  for (const [index, source] of resolved.sources.entries()) {
    if (source.kind === "node") {
      sources.push({ id: source.id, name: source.name, status: "node" });
      continue;
    }
    const context = refreshed[index];
    const snapshot = context?.snapshot;
    sources.push({
      id: source.id,
      name: source.name,
      status: context?.outcome ?? (snapshot?.state ?? "unavailable"),
    });
  }
  const generatedAtMs = Date.now();
  const generationId = crypto.randomUUID();
  const partial = !managedSources.every(hasSourceInput);
  const current = await generationCurrent(refreshed);
  const unavailable = (code: SubscriptionErrorCode): SubscriptionDelivery => ({
    response: aliasFailureResponse(),
    status: 500,
    resultBytes: 0,
    error: conversionMessage(code),
    diagnostic: { code, stage: "fetch" },
  });
  let delivery = current && managedSources.some(hasSourceInput)
    ? await fetchAndBuildResponse(request, sourceUserAgent, upstreamUrl, selected.conversionRevision,
        managedSources, options)
    : unavailable("SOURCE_UNAVAILABLE");
  if (!await generationCurrent(refreshed)) delivery = unavailable("SOURCE_UNAVAILABLE");
  const diagnostic: PullDiagnostic = {
    ...(delivery.diagnostic ?? { code: "CONVERSION_FAILED", stage: "convert" }),
    sources: sources.map((source) => ({
      ...source,
      nodes: delivery.diagnostic?.sources?.find((parsed) => parsed.id === source.id)?.nodes,
    })),
    partial,
    sourceCache: sources.map((source) => source.status).join(","),
    outputCache: options.mitm ? "bypass" : "miss",
    generatedAtMs,
    generationId,
    elapsedMs: Date.now() - started,
  };
  delivery.diagnostic = diagnostic;
  if (!delivery.response.ok || options.mitm || partial || !complete(refreshed)) return delivery;
  const expiresAtMs = Math.min(
    generatedAtMs + policy.staleMs,
    ...refreshed.map((entry) => entry?.snapshot?.expiresAtMs ?? Infinity),
  );
  if (expiresAtMs <= Date.now()) return delivery;
  const { key, fingerprint } = await outputIdentity(refreshed);
  try {
    const body = await delivery.response.clone().text();
    await kvSetJson(key, {
      schemaVersion: OUTPUT_CACHE_SCHEMA,
      signature: fingerprint,
      body,
      status: delivery.status,
      contentType: delivery.response.headers.get("content-type") ?? "text/plain; charset=utf-8",
      subscriptionUserInfo: delivery.response.headers.get("subscription-userinfo"),
      updatedAtMs: generatedAtMs,
      expiresAtMs,
      diagnostic,
    } satisfies SubscriptionCacheRecord, policy.ttlSeconds);
  } catch {
    console.error("[sub-cache] output write failed");
  }
  return delivery;
}

export async function renderAliasSubscription(
  request: Request,
  alias: string
): Promise<NextResponse> {
  const requestId = crypto.randomUUID();
  if (RESERVED_ALIASES.has(alias)) {
    return aliasFailureResponse(404, "Not Found");
  }
  try {
    assertAlias(alias);
  } catch {
    return aliasFailureResponse(404, "Not Found");
  }

  const startedAt = Date.now();
  const svc = getSubscriptionService();
  const appendLog = async (log: Parameters<typeof svc.appendPullLog>[0]) => {
    try {
      await svc.appendPullLog({ ...log, ts: new Date(startedAt).toISOString(), tsMs: startedAt });
    } catch {
      console.error("[sub-log] write failed");
    }
  };
  const ip = clientIpFromHeaders(request.headers);
  // The raw UA is attacker-controlled and can contain credentials with no recognizable syntax.
  const ua = "";
  let logContext: Pick<
    PullLog,
    "requestId" | "alias" | "profileId" | "profileName" | "aliasDescription" |
    "configId" | "configName" | "requestedTarget" | "target" | "targetSource" | "clientName" | "clientVersion" | "nodeList"
  > = {
    requestId,
    alias,
    profileId: "unknown",
    profileName: null,
    aliasDescription: null,
    configId: null,
    configName: null,
    requestedTarget: null,
    target: null,
    targetSource: null,
    clientName: null,
    clientVersion: null,
    nodeList: null,
  };

  try {
    const resolved = await svc.resolveAlias(alias);
    if (!resolved) {
      await appendLog({
        ...logContext,
        ip,
        ua,
        status: 404,
        latencyMs: Date.now() - startedAt,
        resultBytes: 0,
        error: conversionMessage("ALIAS_NOT_FOUND"),
        diagnostic: { code: "ALIAS_NOT_FOUND", stage: "resolve" },
      });
      return aliasFailureResponse(404, "Not Found");
    }

    // Capture names before conversion/cache access so subsequent failures retain
    // the resolved identity and later edits cannot alter this request's log.
    logContext = {
      requestId,
      alias: resolved.alias.alias,
      profileId: resolved.profile.id,
      profileName: resolved.profile.name,
      aliasDescription: resolved.alias.description?.trim() || null,
      configId: resolved.template.id,
      configName: resolved.template.name,
      requestedTarget: resolved.profile.target,
      target: null,
      targetSource: null,
      clientName: null,
      clientVersion: null,
      nodeList: null,
    };
    const params = new URL(request.url).searchParams;
    const quanxResource = params.get("resource") ?? undefined;
    const targetOverride = params.get("target");
    if (targetOverride !== null) {
      logContext.requestedTarget = targetOverride === "auto" ? "auto" : null;
    }
    let profile: Profile;
    try {
      profile = requestProfile(resolved.profile, params);
    } catch {
      const code: SubscriptionErrorCode = "INVALID_REQUEST";
      const diagnostic: ConversionDiagnostic = { stage: "request" };
      const status = 400;
      await appendLog({ ...logContext, ip, ua, status,
        latencyMs: Date.now() - startedAt, resultBytes: 0,
        error: conversionMessage(code), diagnostic: { code, ...diagnostic } });
      return aliasFailureResponse(status);
    }
    logContext.nodeList = profile.converterOptions.list!;
    const selectionUrl = targetResolutionUrl(profile, resolved.template);
    const selectionResponse = await proxyConverter(request, selectionUrl);
    const selectionBody = await selectionResponse.json() as TargetResolution & { error?: string };
    logContext.clientName = typeof selectionBody.clientName === "string" &&
      /^[a-z0-9 ./_+-]{1,64}$/i.test(selectionBody.clientName) ? selectionBody.clientName : null;
    logContext.clientVersion = typeof selectionBody.clientVersion === "string" &&
      /^\d+(?:\.\d+)*$/.test(selectionBody.clientVersion) &&
      selectionBody.clientVersion.length <= 32 ? selectionBody.clientVersion : null;
    if (!selectionResponse.ok) {
      const status = aliasErrorStatus(selectionResponse.status);
      const code: SubscriptionErrorCode = "TARGET_RESOLUTION_FAILED";
      const diagnostic: ConversionDiagnostic = { stage: "resolve" };
      await appendLog({ ...logContext, ip, ua, status,
        latencyMs: Date.now() - startedAt, resultBytes: 0,
        error: conversionMessage(code), diagnostic: {
          code, ...diagnostic, converterStatus: selectionResponse.status,
        } });
      const body = selectionResponse.status === 400 &&
        selectionBody.error === "Invalid target!"
        ? "Invalid target!"
        : null;
      return aliasFailureResponse(status, body);
    }
    if (!isTargetResolution(selectionBody)) throw new Error("Converter returned invalid target resolution");
    const selected = selectionBody;
    if (targetOverride !== null) logContext.requestedTarget = profile.target;
    logContext.target = selected.target;
    logContext.targetSource = selected.targetSource;
    if (resolved.sources.length === 0) {
      await appendLog({
        ...logContext,
        ip,
        ua,
        status: 400,
        latencyMs: Date.now() - startedAt,
        resultBytes: 0,
        error: conversionMessage("NO_ENABLED_SOURCES"),
        diagnostic: { code: "NO_ENABLED_SOURCES", stage: "resolve" },
      });
      return aliasFailureResponse(400);
    }

    const upstreamUrl = buildConverterUrl(
      resolved.alias.alias,
      profile,
      resolved.template,
      selected
    );
    const sourceUserAgent = resolveSourceUserAgent(selected);
    const storedMitm = resolved.alias.quanxMitm;
    const mitm = storedMitm && selected.target === "quanx" && !profile.converterOptions.list
      ? { passphrase: storedMitm.passphrase, p12: storedMitm.p12 }
      : undefined;
    const ctx = await getCloudflareContext({ async: true });
    const delivery = await deliver(
      request, { ...resolved, profile }, selected, upstreamUrl, sourceUserAgent,
      { mitm, quanxResource },
      (refresh) => ctx.ctx.waitUntil(refresh.then(async (refreshed) => {
        await appendLog({
          ...logContext, resource: quanxResource ?? null, ip, ua,
          status: refreshed.status, latencyMs: refreshed.diagnostic?.elapsedMs ?? 0,
          resultBytes: refreshed.resultBytes, error: refreshed.error,
          diagnostic: refreshed.diagnostic && { ...refreshed.diagnostic, outputCache: "refresh" },
        });
      }).catch(() => console.error("[sub-cache] background refresh failed"))),
    );
    await appendLog({
      ...logContext, resource: quanxResource ?? null, ip, ua,
      status: delivery.status,
      latencyMs: Date.now() - startedAt,
      resultBytes: delivery.resultBytes,
      error: delivery.error,
      diagnostic: delivery.diagnostic,
    });
    return delivery.response;
  } catch (caught) {
    const code: SubscriptionErrorCode = caught instanceof ConverterTimeoutError
      ? "CONVERTER_TIMEOUT"
      : "DELIVERY_FAILED";
    const status = 500;
    const diagnostic: ConversionDiagnostic = {
      stage: code === "CONVERTER_TIMEOUT" ? "fetch" : "delivery",
    };
    const message = conversionMessage(code);
    await appendLog({
      ...logContext,
      ip,
      ua,
      status,
      latencyMs: Date.now() - startedAt,
      resultBytes: 0,
      error: message,
      diagnostic: { code, ...diagnostic },
    });
    return aliasFailureResponse();
  }
}
