import type {
  ConversionDiagnostic,
  DiagnosticStage,
  PullDiagnostic,
  Source,
  SubscriptionErrorCode,
} from "@/modules/subscription/domain/entities";

const errorMessages: Record<SubscriptionErrorCode, string> = {
  OK: "Conversion succeeded",
  INVALID_REQUEST: "Alias request is invalid",
  ALIAS_NOT_FOUND: "Alias was not found",
  TARGET_RESOLUTION_FAILED: "Target resolution failed",
  NO_ENABLED_SOURCES: "No enabled sources are configured",
  INVALID_SOURCE_LINK: "Source link format is invalid",
  INVALID_SOURCE_ROLE: "Source must have exactly one configured role tag",
  SOURCE_FETCH_FAILED: "Source could not be reached",
  SOURCE_HTTP_ERROR: "Source returned an HTTP error",
  SOURCE_CONTENT_INVALID: "Source content could not be parsed",
  SOURCE_EMPTY: "Source response is empty",
  SOURCE_UNAUTHORIZED: "Source access is not authorized",
  SOURCE_UNAVAILABLE: "Source is unavailable",
  SOURCE_UNSUPPORTED: "Source type is not supported",
  NO_NODES: "No proxy nodes were found",
  REQUIRED_RULESETS_UNAVAILABLE: "Required rulesets are unavailable",
  CONVERTER_REVISION_MISMATCH: "Converter changed during delivery",
  CONVERSION_FAILED: "Alias conversion failed",
  CONVERTER_TIMEOUT: "Alias conversion timed out",
  DELIVERY_FAILED: "Alias delivery failed",
};

const stages = new Set<DiagnosticStage>([
  "request",
  "resolve",
  "fetch",
  "parse",
  "load",
  "convert",
  "delivery",
]);

function parseHeaderInteger(value: string | null): number | undefined {
  if (!value || !/^[1-9]\d*$/.test(value)) return undefined;
  const parsed = Number(value);
  return Number.isSafeInteger(parsed) ? parsed : undefined;
}

function readCode(value: string | null): SubscriptionErrorCode {
  return value && Object.hasOwn(errorMessages, value)
    ? value as SubscriptionErrorCode
    : "CONVERSION_FAILED";
}

function readStage(value: string | null): DiagnosticStage {
  return value && stages.has(value as DiagnosticStage)
    ? value as DiagnosticStage
    : "convert";
}

function sourceDetails(source: Pick<Source, "input">): Pick<
  PullDiagnostic,
  "sourceProtocol" | "sourceHost" | "sourcePort"
> {
  try {
    const url = new URL(source.input);
    return {
      sourceProtocol: url.protocol.slice(0, -1),
      ...(url.hostname ? { sourceHost: url.hostname } : {}),
      ...(url.port ? { sourcePort: Number(url.port) } : {}),
    };
  } catch {
    return { sourceProtocol: "unknown" };
  }
}

export function conversionFailureFromHeaders(
  headers: Headers,
  sources: Pick<Source, "id" | "name" | "input">[]
): { diagnostic: ConversionDiagnostic; pullDiagnostic: PullDiagnostic } {
  const code = readCode(headers.get("x-sub-error-code"));
  const sourceIndex = parseHeaderInteger(headers.get("x-sub-error-source-index"));
  const sourceGroupHeader = headers.get("x-sub-error-source-group");
  const sourceGroup =
    sourceGroupHeader === "main" || sourceGroupHeader === "insert"
      ? sourceGroupHeader
      : undefined;
  const source =
    sourceGroup === "main" && sourceIndex !== undefined
      ? sources[sourceIndex - 1]
      : undefined;
  const upstreamStatus = code === "SOURCE_HTTP_ERROR"
    ? parseHeaderInteger(headers.get("x-sub-error-upstream-status"))
    : undefined;
  const diagnostic: ConversionDiagnostic = {
    stage: readStage(headers.get("x-sub-error-stage")),
    ...(sourceIndex !== undefined ? { sourceIndex } : {}),
    ...(sourceGroup ? { sourceGroup } : {}),
    ...(upstreamStatus !== undefined ? { upstreamStatus } : {}),
  };
  const pullDiagnostic: PullDiagnostic = {
    code,
    ...diagnostic,
    ...(source ? {
      sourceId: source.id,
      sourceName: source.name,
      ...sourceDetails(source),
    } : {}),
  };
  return { diagnostic, pullDiagnostic };
}

export function conversionMessage(
  code: SubscriptionErrorCode,
  diagnostic?: Pick<ConversionDiagnostic, "upstreamStatus">
): string {
  return diagnostic?.upstreamStatus === undefined
    ? errorMessages[code]
    : `${errorMessages[code]} (${diagnostic.upstreamStatus})`;
}
