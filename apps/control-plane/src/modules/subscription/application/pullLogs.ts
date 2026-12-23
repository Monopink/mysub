import type {
  AliasMapping,
  PullLog,
  PullLogEntry,
} from "@/modules/subscription/domain/entities";

type PullLogQuery = {
  alias?: string | null;
  status?: number | null;
  hideUnmatched: boolean;
  limit: number;
  offset: number;
  sortBy?: PullLogSortField;
  sortDirection?: "asc" | "desc";
};

export type PullLogSortField = "ts" | "alias" | "clientName" | "status" | "latencyMs" | "resultBytes" | "ip";

export function queryPullLogs(
  logs: PullLog[],
  aliases: AliasMapping[],
  query: PullLogQuery
): { items: PullLogEntry[]; total: number; hasMore: boolean } {
  const aliasesByName = new Map(aliases.map((item) => [item.alias, item]));
  const filtered = logs
    .filter((item) => {
      if (query.hideUnmatched && !aliasesByName.has(item.alias)) {
        return false;
      }
      if (query.alias && item.alias !== query.alias) {
        return false;
      }
      if (query.status != null && item.status !== query.status) {
        return false;
      }
      return true;
    })
    .sort((a, b) => {
      const field = query.sortBy ?? "ts";
      const direction = query.sortDirection ?? "desc";
      const left = field === "clientName" ? a.clientName ?? a.ua : a[field];
      const right = field === "clientName" ? b.clientName ?? b.ua : b[field];
      const compared =
        typeof left === "number" && typeof right === "number"
          ? left - right
          : String(left ?? "").localeCompare(String(right ?? ""), undefined, {
              numeric: true,
              sensitivity: "base",
            });
      return compared * (direction === "asc" ? 1 : -1);
    });

  const items = filtered
    .slice(query.offset, query.offset + query.limit)
    .map((item) => ({
      ...item,
      profileName: item.profileName ?? null,
      aliasDescription: item.aliasDescription ?? null,
      configId: item.configId ?? null,
      configName: item.configName ?? null,
      requestedTarget: item.requestedTarget ?? null,
      target: item.target ?? null,
      targetSource: item.targetSource ?? null,
      currentAliasDescription:
        aliasesByName.get(item.alias)?.description?.trim() || null,
    }));

  return {
    items,
    total: filtered.length,
    hasMore: query.offset + items.length < filtered.length,
  };
}
