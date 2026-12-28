export const KV_KEYS = {
  schemaVersion: "meta:version",
  profile: (id: string) => `profile:${id}`,
  source: (id: string) => `source:${id}`,
  template: (id: string) => `template:${id}`,
  alias: (alias: string) => `alias:${alias}`,
  subCache: (alias: string, target: string, list = false, resource?: string) =>
    `cache:sub:${alias}:${target}:${resource ? `resource:${resource}` : list ? "nodes" : "config"}`,
  pullLog: (date: string, id: string) => `log:pull:${date}:${id}`,
} as const;

export const KV_SCHEMA_VERSION = "2.0.0";
