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
  url: string;
  tags: string[];
  updatedAt: string;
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
}

export interface PullLogEntry extends PullLog {
  profileName: string | null;
  aliasDescription: string | null;
  // Display fallback for logs without a description snapshot.
  currentAliasDescription: string | null;
}
