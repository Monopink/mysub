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
};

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
    .sort((a, b) => b.ts.localeCompare(a.ts));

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
