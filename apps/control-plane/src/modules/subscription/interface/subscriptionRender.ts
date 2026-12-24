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
import { KV_KEYS } from "@/modules/subscription/infrastructure/kvKeys";
import { clientIpFromHeaders } from "@/modules/subscription/interface/http";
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

type SubscriptionCacheRecord = {
  schemaVersion: 2;
  signature: string;
  body: string;
  status: number;
  contentType: string;
  subscriptionUserInfo: string | null;
  updatedAtMs: number;
};

type RulesetDiag = {
  total?: number;
  inline?: number;
  fetchOk?: number;
  fetchFail?: number;
  failSample?: string;
};

const SUB_CACHE_FRESH_SECONDS_DEFAULT = 300;
const SUB_CACHE_STALE_SECONDS_DEFAULT = 3600;
const SUB_CACHE_MIN_TTL_SECONDS = 60;
// Bump when converter output changes without changing persisted inputs.
const SUBSCRIPTION_URL_HEADER = "x-subscription-url";
const RULESET_HEADER_TOTAL = "x-sub-ruleset-total";
const RULESET_HEADER_INLINE = "x-sub-ruleset-inline";
const RULESET_HEADER_FETCH_OK = "x-sub-ruleset-fetch-ok";
const RULESET_HEADER_FETCH_FAIL = "x-sub-ruleset-fetch-fail";
const RULESET_HEADER_FAIL_SAMPLE = "x-sub-ruleset-fail-sample";
const CONVERSION_REVISION_HEADER = "x-sub-conversion-revision";

type ManagedConverterSource = {
  id: string;
  name: string;
  url: string;
};

type ManagedConversion = {
  sources: ManagedConverterSource[];
  sourceUserAgent: string;
  mitm?: QuanxMitm;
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

function envKeyForTargetUa(target: TargetType): string {
  return `SUB_SOURCE_UA_TARGET_${target.toUpperCase().replace(/[^A-Z0-9]/g, "_")}`;
}

function resolveSourceUserAgent(selection: TargetResolution): string {
  const target = selection.target;
  const byTargetEnv = sanitizeHeaderValue(process.env[envKeyForTargetUa(target)]);
  if (byTargetEnv) {
    return byTargetEnv;
  }
  const globalDefault = sanitizeHeaderValue(process.env.SUB_SOURCE_UA_DEFAULT);
  if (globalDefault) {
    return globalDefault;
  }
  return selection.sourceUserAgent;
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
  for (const key of ["target", "list"]) {
    if (params.getAll(key).length > 1) {
      throw new Error(`${key} must be specified once`);
    }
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
      sources: managed.sources.map(({ url: sourceUrl }) => ({ url: sourceUrl })),
      sourceUserAgent: managed.sourceUserAgent,
      quanxMitm: managed.mitm,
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

function copyResponseHeaders(upstream: Response, body: string): Headers {
  const contentType = upstream.headers.get("content-type");
  return createSubscriptionHeaders(
    body,
    contentType ?? "text/plain; charset=utf-8",
    upstream.headers.get("subscription-userinfo")
  );
}

function createSubscriptionHeaders(
  body: string,
  contentType: string,
  subscriptionUserInfo: string | null = null
): Headers {
  const headers = new Headers();
  headers.set("content-type", contentType);
  headers.set("vary", "User-Agent");
  headers.set("cache-control", "private, no-store");
  headers.set("content-length", new TextEncoder().encode(body).length.toString());
  if (subscriptionUserInfo) {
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
  const failSample = sanitizeHeaderValue(headers.get(RULESET_HEADER_FAIL_SAMPLE));
  if (
    total === undefined &&
    inline === undefined &&
    fetchOk === undefined &&
    fetchFail === undefined &&
    !failSample
  ) {
    return undefined;
  }
  return { total, inline, fetchOk, fetchFail, failSample };
}

function rulesetDiagFromUpstreamResponse(upstream: Response): RulesetDiag | undefined {
  return readRulesetDiagFromHeaders(upstream.headers);
}

function parsePositiveInt(raw: string | undefined, fallback: number): number {
  const parsed = Number.parseInt(raw ?? "", 10);
  if (!Number.isFinite(parsed) || parsed <= 0) {
    return fallback;
  }
  return parsed;
}

function getCachePolicy(): {
  freshMs: number;
  staleMs: number;
  ttlSeconds: number;
} {
  const freshSeconds = parsePositiveInt(
    process.env.SUB_CACHE_FRESH_SECONDS,
    SUB_CACHE_FRESH_SECONDS_DEFAULT
  );
  const staleSeconds = parsePositiveInt(
    process.env.SUB_CACHE_STALE_SECONDS,
    SUB_CACHE_STALE_SECONDS_DEFAULT
  );
  const normalizedStaleSeconds = Math.max(staleSeconds, freshSeconds);
  const ttlSeconds = Math.max(normalizedStaleSeconds + 120, SUB_CACHE_MIN_TTL_SECONDS);
  return {
    freshMs: freshSeconds * 1000,
    staleMs: normalizedStaleSeconds * 1000,
    ttlSeconds,
  };
}

function buildSignature(
  resolved: ResolvedAlias,
  selection: TargetResolution,
  sourceUserAgent: string,
  publicUrl: string
): string {
  const options = Object.entries(resolved.profile.converterOptions ?? {})
    .filter(([, value]) => {
      if (value === undefined || value === null) {
        return false;
      }
      if (typeof value === "string") {
        return value.trim().length > 0;
      }
      return true;
    })
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([key, value]) => `${key}=${String(value)}`)
    .join("&");

  const sourceRefs = resolved.sources
    .map((source) => `${source.id}|${source.updatedAt}|${source.url}`)
    .join("||");

  return [
    `conversionRevision=${selection.conversionRevision}`,
    `alias=${resolved.alias.alias}`,
    `profile=${resolved.profile.id}`,
    `profileUpdatedAt=${resolved.profile.updatedAt}`,
    `target=${selection.target}`,
    `surgeVersion=${selection.surgeVersion}`,
    `clashNewName=${selection.clashNewName}`,
    `requestedTarget=${resolved.profile.target}`,
    `template=${resolved.template.id}`,
    `templateUpdatedAt=${resolved.template.updatedAt}`,
    `templateRef=${resolved.template.ref}`,
    `sourceRefs=${sourceRefs}`,
    `options=${options}`,
    `sourceUserAgent=${sourceUserAgent}`,
    `subscriptionUrl=${publicUrl}`,
  ].join("\n");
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

type SubscriptionCacheWrite = { key: string; signature: string; ttlSeconds: number };

type SubscriptionDelivery = {
  response: NextResponse;
  status: number;
  resultBytes: number;
  error: string | null;
  diagnostic: PullDiagnostic | null;
};

async function readCache(cacheKey: string): Promise<SubscriptionCacheRecord | null> {
  const cached = await kvGetJson<SubscriptionCacheRecord>(cacheKey);
  if (
    !cached ||
    cached.schemaVersion !== 2 ||
    !cached.body ||
    (cached.subscriptionUserInfo !== null && typeof cached.subscriptionUserInfo !== "string")
  ) {
    return null;
  }
  if (typeof cached.updatedAtMs !== "number" || !Number.isFinite(cached.updatedAtMs)) {
    return null;
  }
  return cached;
}

async function writeCache(
  cacheKey: string,
  record: SubscriptionCacheRecord,
  ttlSeconds: number
): Promise<void> {
  await kvSetJson(cacheKey, record, ttlSeconds);
}

async function refreshCacheInBackground(
  request: Request,
  cache: SubscriptionCacheWrite,
  sourceUserAgent: string,
  upstreamUrl: URL,
  conversionRevision: string,
  sources: ManagedConverterSource[]
): Promise<void> {
  try {
    const upstream = await proxyConverter(request, upstreamUrl, {
      sources,
      sourceUserAgent,
    });
    const status = upstream.status;
    const body = await upstream.text();
    const rulesetDiag = rulesetDiagFromUpstreamResponse(upstream);
    if (!upstream.ok || !body || conversionFailure(upstream, conversionRevision, rulesetDiag)) {
      return;
    }
    const record: SubscriptionCacheRecord = {
      schemaVersion: 2,
      signature: cache.signature,
      body,
      status,
      contentType: upstream.headers.get("content-type") ?? "text/plain; charset=utf-8",
      subscriptionUserInfo: upstream.headers.get("subscription-userinfo"),
      updatedAtMs: Date.now(),
    };
    await writeCache(cache.key, record, cache.ttlSeconds);
  } catch {
    console.error("[sub-cache] background refresh failed");
  }
}

async function fetchAndBuildResponse(
  request: Request,
  sourceUserAgent: string,
  upstreamUrl: URL,
  conversionRevision: string,
  sources: ManagedConverterSource[],
  options: { cache: SubscriptionCacheWrite } | { mitm: QuanxMitm }
): Promise<SubscriptionDelivery> {
  const upstream = await proxyConverter(request, upstreamUrl, {
    sources,
    sourceUserAgent,
    ...("mitm" in options ? { mitm: options.mitm } : {}),
  });
  const upstreamBody = await upstream.text();
  const rulesetDiag = rulesetDiagFromUpstreamResponse(upstream);
  const failureCode = conversionFailure(upstream, conversionRevision, rulesetDiag);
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
  const headers = copyResponseHeaders(upstream, body);
  if ("mitm" in options) headers.set("Referrer-Policy", "no-referrer");
  if ("cache" in options && body) {
    const record: SubscriptionCacheRecord = {
      schemaVersion: 2,
      signature: options.cache.signature,
      body,
      status,
      contentType: upstream.headers.get("content-type") ?? "text/plain; charset=utf-8",
      subscriptionUserInfo: upstream.headers.get("subscription-userinfo"),
      updatedAtMs: Date.now(),
    };
    await writeCache(options.cache.key, record, options.cache.ttlSeconds);
  }
  return {
    response: new NextResponse(body, { status, headers }),
    status,
    resultBytes,
    error: null,
    diagnostic: null,
  };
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
  const ip = clientIpFromHeaders(request.headers);
  const ua = request.headers.get("user-agent") ?? "";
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
      await svc.appendPullLog({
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
    logContext.requestedTarget = params.get("target") ?? resolved.profile.target;
    let profile: Profile;
    try {
      profile = requestProfile(resolved.profile, params);
    } catch {
      const code: SubscriptionErrorCode = "INVALID_REQUEST";
      const diagnostic: ConversionDiagnostic = { stage: "request" };
      const status = 400;
      await svc.appendPullLog({ ...logContext, ip, ua, status,
        latencyMs: Date.now() - startedAt, resultBytes: 0,
        error: conversionMessage(code), diagnostic: { code, ...diagnostic } });
      return aliasFailureResponse(status);
    }
    logContext.nodeList = profile.converterOptions.list!;
    const selectionUrl = new URL("https://converter.internal/target/resolve");
    selectionUrl.searchParams.set("target", profile.target);
    selectionUrl.searchParams.set("list", String(profile.converterOptions.list));
    selectionUrl.searchParams.set("config", resolveTemplateRef(resolved.template.ref));
    if (profile.converterOptions.ver !== undefined) {
      selectionUrl.searchParams.set("ver", String(profile.converterOptions.ver));
    }
    if (profile.converterOptions.newName !== undefined) {
      selectionUrl.searchParams.set("new_name", String(profile.converterOptions.newName));
    }
    const selectionResponse = await proxyConverter(request, selectionUrl);
    const selectionBody = await selectionResponse.json() as TargetResolution & { error?: string };
    logContext.clientName = selectionBody.clientName ?? null;
    logContext.clientVersion = selectionBody.clientVersion ?? null;
    if (!selectionResponse.ok) {
      const status = aliasErrorStatus(selectionResponse.status);
      const code: SubscriptionErrorCode = "TARGET_RESOLUTION_FAILED";
      const diagnostic: ConversionDiagnostic = { stage: "resolve" };
      await svc.appendPullLog({ ...logContext, ip, ua, status,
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
    if (
      typeof selectionBody.target !== "string" || selectionBody.target === "auto" ||
      !["user-agent", "fixed"].includes(selectionBody.targetSource) ||
      !sanitizeHeaderValue(selectionBody.sourceUserAgent) ||
      typeof selectionBody.conversionRevision !== "string" ||
      !/^[a-f0-9]{32}$/.test(selectionBody.conversionRevision) ||
      !(selectionBody.surgeVersion === null || (Number.isInteger(selectionBody.surgeVersion) && selectionBody.surgeVersion >= 0)) ||
      !(selectionBody.clashNewName === null || typeof selectionBody.clashNewName === "boolean")
    ) throw new Error("Converter returned invalid target resolution");
    const selected = selectionBody;
    logContext.target = selected.target;
    logContext.targetSource = selected.targetSource;
    if (resolved.sources.length === 0) {
      await svc.appendPullLog({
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
    const managedSources = resolved.sources.map((source) => ({
      id: source.id,
      name: source.name,
      url: source.url,
    }));
    const sourceUserAgent = resolveSourceUserAgent(selected);
    const storedMitm = resolved.alias.quanxMitm;
    if (storedMitm && selected.target === "quanx" && profile.converterOptions.list === false) {
      const { passphrase, p12 } = storedMitm;
      const delivery = await fetchAndBuildResponse(
        request,
        sourceUserAgent,
        upstreamUrl,
        selected.conversionRevision,
        managedSources,
        { mitm: { passphrase, p12 } },
      );
      await svc.appendPullLog({
        ...logContext,
        ip,
        ua,
        status: delivery.status,
        latencyMs: Date.now() - startedAt,
        resultBytes: delivery.resultBytes,
        error: delivery.error,
        diagnostic: delivery.diagnostic,
      });
      return delivery.response;
    }
    const signature = buildSignature(
      { ...resolved, profile }, selected, sourceUserAgent, subscriptionUrl(request)
    );
    const cachePolicy = getCachePolicy();
    const nowMs = Date.now();
    const cacheKey = KV_KEYS.subCache(resolved.alias.alias, selected.target, profile.converterOptions.list);
    const cacheWrite = { key: cacheKey, signature, ttlSeconds: cachePolicy.ttlSeconds };
    const cache = await readCache(cacheKey);
    let status: number;
    let resultBytes: number;
    let response: NextResponse;
    let error: string | null = null;
    let diagnostic: PullDiagnostic | null = null;

    if (cache && cache.signature === signature) {
      const ageMs = nowMs - cache.updatedAtMs;
      if (ageMs <= cachePolicy.freshMs) {
        const headers = createSubscriptionHeaders(
          cache.body,
          cache.contentType,
          cache.subscriptionUserInfo
        );
        status = cache.status;
        resultBytes = new TextEncoder().encode(cache.body).length;
        response = new NextResponse(cache.body, { status, headers });
      } else if (ageMs <= cachePolicy.staleMs) {
        const headers = createSubscriptionHeaders(
          cache.body,
          cache.contentType,
          cache.subscriptionUserInfo
        );
        status = cache.status;
        resultBytes = new TextEncoder().encode(cache.body).length;
        response = new NextResponse(cache.body, { status, headers });
        try {
          const context = await getCloudflareContext({ async: true });
          context.ctx.waitUntil(
            refreshCacheInBackground(
              request,
              cacheWrite,
              sourceUserAgent,
              upstreamUrl,
              selected.conversionRevision,
              managedSources
            )
          );
        } catch (error) {
          console.error("[sub-cache] waitUntil unavailable", error);
        }
      } else {
        const fetched = await fetchAndBuildResponse(
          request,
          sourceUserAgent,
          upstreamUrl,
          selected.conversionRevision,
          managedSources,
          { cache: cacheWrite }
        );
        ({ status, resultBytes, response, error, diagnostic } = fetched);
      }
    } else {
      const fetched = await fetchAndBuildResponse(
        request,
        sourceUserAgent,
        upstreamUrl,
        selected.conversionRevision,
        managedSources,
        { cache: cacheWrite }
      );
      ({ status, resultBytes, response, error, diagnostic } = fetched);
    }

    await svc.appendPullLog({
      ...logContext,
      ip,
      ua,
      status,
      latencyMs: Date.now() - startedAt,
      resultBytes,
      error,
      diagnostic,
    });

    return response;
  } catch (caught) {
    const code: SubscriptionErrorCode = caught instanceof ConverterTimeoutError
      ? "CONVERTER_TIMEOUT"
      : "DELIVERY_FAILED";
    const status = 500;
    const diagnostic: ConversionDiagnostic = {
      stage: code === "CONVERTER_TIMEOUT" ? "fetch" : "delivery",
    };
    const message = conversionMessage(code);
    await svc.appendPullLog({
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
