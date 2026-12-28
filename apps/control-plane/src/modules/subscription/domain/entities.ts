// Target identifiers are supplied and validated by the Rust converter.
export type TargetType = string;

export interface ConverterOptions {
  include?: string;
  exclude?: string;
  rename?: string;
  addEmoji?: boolean;
  removeEmoji?: boolean;
  appendType?: boolean;
  appendInfo?: boolean;
  appendInfoN?: number;
  insert?: boolean;
  prepend?: boolean;
  tfo?: boolean;
  udp?: boolean;
  scv?: boolean;
  tls13?: boolean;
  list?: boolean;
  sort?: boolean;
  sortScript?: string;
  fdn?: boolean;
  newName?: boolean;
  interval?: number;
  strict?: boolean;
  filter?: string;
  script?: boolean;
  classic?: boolean;
  expand?: boolean;
  ver?: number;
}

export interface Profile {
  id: string;
  name: string;
  enabled: boolean;
  target: TargetType;
  templateId: string;
  sourceIds: string[];
  converterOptions: ConverterOptions;
  notes?: string;
  updatedAt: string;
}

export interface Source {
  id: string;
  name: string;
  enabled: boolean;
  kind: "node" | "subscription";
  input: string;
  tags: string[];
  updatedAt: string;
}

export type SourceWrite = Pick<Source, "name" | "enabled" | "kind" | "input" | "tags">;

export type SubscriptionErrorCode =
  | "OK"
  | "INVALID_REQUEST"
  | "ALIAS_NOT_FOUND"
  | "TARGET_RESOLUTION_FAILED"
  | "NO_ENABLED_SOURCES"
  | "INVALID_SOURCE_LINK"
  | "INVALID_SOURCE_ROLE"
  | "SOURCE_FETCH_FAILED"
  | "SOURCE_HTTP_ERROR"
  | "SOURCE_CONTENT_INVALID"
  | "SOURCE_EMPTY"
  | "SOURCE_UNAUTHORIZED"
  | "SOURCE_UNAVAILABLE"
  | "SOURCE_UNSUPPORTED"
  | "NO_NODES"
  | "REQUIRED_RULESETS_UNAVAILABLE"
  | "CONVERTER_REVISION_MISMATCH"
  | "CONVERSION_FAILED"
  | "CONVERTER_TIMEOUT"
  | "DELIVERY_FAILED";

export type DiagnosticStage =
  | "request"
  | "resolve"
  | "fetch"
  | "parse"
  | "load"
  | "convert"
  | "delivery";

export interface ConversionDiagnostic {
  stage: DiagnosticStage;
  sourceIndex?: number;
  sourceGroup?: "main" | "insert";
  upstreamStatus?: number;
  rulesets?: {
    total?: number;
    inline?: number;
    fetchOk?: number;
    fetchFail?: number;
    failSample?: string;
  };
}

export interface PullDiagnostic extends ConversionDiagnostic {
  code: SubscriptionErrorCode;
  converterStatus?: number;
  sourceId?: string;
  sourceName?: string;
  sourceProtocol?: string;
  sourceHost?: string;
  sourcePort?: number;
  sources?: { id: string; name: string; status: string; nodes?: number }[];
  groups?: number;
  forwardedRulesets?: number;
  sourceCache?: string;
  generatedSourceCache?: string;
  generatedSources?: PullDiagnostic["sources"];
  outputCache?: string;
  generatedAtMs?: number;
  generationId?: string;
  elapsedMs?: number;
  partial?: boolean;
}

export interface Template {
  id: string;
  name: string;
  enabled: boolean;
  ref: string;
  updatedAt: string;
}

export interface AliasMapping {
  alias: string;
  profileId: string;
  description?: string;
  updatedAt: string;
  quanxMitmUpdatedAt?: string;
}

export interface QuanxMitm {
  passphrase: string;
  p12: string;
}

export interface StoredAlias extends AliasMapping {
  quanxMitm?: QuanxMitm & { updatedAt: string };
}

export interface PullLog {
  ts: string;
  tsMs?: number;
  resource?: string | null;
  requestId?: string;
  alias: string;
  profileId: string;
  // Request-time snapshots. Older stored logs may omit these fields.
  profileName?: string | null;
  aliasDescription?: string | null;
  configId?: string | null;
  configName?: string | null;
  requestedTarget?: TargetType | null;
  target?: TargetType | null;
  targetSource?: "user-agent" | "fixed" | null;
  nodeList?: boolean | null;
  ip: string;
  ua: string;
  clientName?: string | null;
  clientVersion?: string | null;
  status: number;
  latencyMs: number;
  resultBytes: number;
  error: string | null;
  diagnostic?: PullDiagnostic | null;
}

export interface PullLogEntry extends PullLog {
  profileName: string | null;
  aliasDescription: string | null;
  // Display fallback for logs without a description snapshot.
  currentAliasDescription: string | null;
}
