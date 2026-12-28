"use client";

import { useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import type { Source } from "@/modules/subscription/domain/entities";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { SortableTH, TD, TBody, THead, TR, Table } from "@/components/ui/table";
import {
  formatApiError,
  listSources,
  removeSource,
} from "@/app/admin/_lib/api";
import {
  InlineError,
  LinkButton,
  PageTitle,
} from "@/app/admin/_components/common";
import { CacheAction, SourceCacheStatus } from "@/app/admin/_components/cache-action";
import { RowActionItem, RowActions } from "@/app/admin/_components/row-actions";
import { nextTableSort, sortTableRows, type TableSortState } from "@/app/admin/_lib/table-sort";

type SourceSortKey = "name" | "kind" | "input" | "enabled" | "updatedAt";

function summarizeInput(value: string, kind: Source["kind"]): string {
  try {
    const url = new URL(value);
    return kind === "subscription"
      ? `${url.protocol}//${url.host}`
      : `${url.protocol}••••`;
  } catch {
    return value.trim() ? `${kind} input ••••` : "—";
  }
}

export default function SourcesPage() {
  const [items, setItems] = useState<Source[]>([]);
  const [sort, setSort] = useState<TableSortState<SourceSortKey>>({
    key: "name",
    direction: "asc",
  });
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const [deletingId, setDeletingId] = useState("");
  const [cacheStatusVersions, setCacheStatusVersions] = useState<Record<string, number>>({});
  const sortedItems = useMemo(
    () => sortTableRows(items, sort.direction, (item) => item[sort.key]),
    [items, sort]
  );

  async function refresh() {
    try {
      setLoading(true);
      setError("");
      const sources = await listSources();
      setItems(sources);
    } catch (err) {
      setError(formatApiError(err));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    void refresh();
  }, []);

  async function onDelete(id: string) {
    if (!window.confirm(`Delete source ${id}?`)) {
      return;
    }
    try {
      setDeletingId(id);
      setError("");
      await removeSource(id);
      toast.success("Source deleted");
      await refresh();
    } catch (err) {
      toast.error("Failed to delete source", {
        description: formatApiError(err),
        duration: Infinity,
      });
    } finally {
      setDeletingId("");
    }
  }

  return (
    <div className="space-y-4">
      <PageTitle title="Sources" />
      <InlineError message={error} />

      <Card>
        <CardHeader className="flex flex-row items-center justify-between">
          <CardTitle>Source List</CardTitle>
          <LinkButton href="/admin/sources/new">
            New Source
          </LinkButton>
        </CardHeader>
        <CardContent>
          {loading ? <p className="text-sm">Loading...</p> : null}
          <div className="overflow-x-auto">
            <Table>
              <THead>
                <TR>
                  <SortableTH direction={sort.key === "name" ? sort.direction : null} onSort={() => setSort((current) => nextTableSort(current, "name"))}>Name</SortableTH>
                  <SortableTH direction={sort.key === "kind" ? sort.direction : null} onSort={() => setSort((current) => nextTableSort(current, "kind"))}>Kind</SortableTH>
                  <SortableTH direction={sort.key === "input" ? sort.direction : null} onSort={() => setSort((current) => nextTableSort(current, "input"))}>Input</SortableTH>
                  <SortableTH direction={sort.key === "enabled" ? sort.direction : null} onSort={() => setSort((current) => nextTableSort(current, "enabled"))}>Enabled</SortableTH>
                  <SortableTH direction={sort.key === "updatedAt" ? sort.direction : null} onSort={() => setSort((current) => nextTableSort(current, "updatedAt"))}>Status</SortableTH>
                  <th className="px-3 py-2 text-right text-xs font-semibold text-[var(--muted-foreground)]">Actions</th>
                </TR>
              </THead>
              <TBody>
                {sortedItems.map((item) => (
                  <TR key={item.id}>
                    <TD>
                      <div className="font-medium">{item.name}</div>
                      <div className="text-xs text-[var(--muted-foreground)]">{item.id}</div>
                      {item.tags.length > 0 ? (
                        <div className="text-xs text-[var(--muted-foreground)]">{item.tags.join(", ")}</div>
                      ) : null}
                    </TD>
                    <TD>{item.kind}</TD>
                    <TD className="max-w-xs">
                      <div className="max-w-56 truncate">
                        {summarizeInput(item.input, item.kind)}
                      </div>
                    </TD>
                    <TD>{item.enabled ? "yes" : "no"}</TD>
                    <TD>
                      <div className="text-xs" title={new Date(item.updatedAt).toLocaleString()}>
                        Updated {new Date(item.updatedAt).toLocaleDateString()}
                      </div>
                      {item.kind === "subscription" ? <SourceCacheStatus id={item.id} refreshKey={cacheStatusVersions[item.id] ?? 0} /> : <div className="text-xs text-[var(--muted-foreground)]">Last fetched —</div>}
                    </TD>
                    <TD>
                      <div className="flex justify-end gap-2 whitespace-nowrap">
                        <LinkButton
                          href={`/admin/sources/${encodeURIComponent(item.id)}/edit`}
                          variant="outline"
                        >
                          Edit
                        </LinkButton>
                          <CacheAction
                            scope="source"
                            id={item.id}
                            label={item.kind === "subscription" ? "Refresh" : "Invalidate"}
                            onComplete={() => {
                              setCacheStatusVersions((current) => ({
                                ...current,
                                [item.id]: (current[item.id] ?? 0) + 1,
                              }));
                            }}
                          />
                        <RowActions>
                          <RowActionItem
                            destructive
                            onSelect={() => void onDelete(item.id)}
                            disabled={deletingId === item.id}
                          >
                            Delete
                          </RowActionItem>
                        </RowActions>
                      </div>
                    </TD>
                  </TR>
                ))}
              </TBody>
            </Table>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
