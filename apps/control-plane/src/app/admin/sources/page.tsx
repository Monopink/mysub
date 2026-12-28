"use client";

import { useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import type { Source } from "@/modules/subscription/domain/entities";
import { Button } from "@/components/ui/button";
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
import { CacheAction } from "@/app/admin/_components/cache-action";
import { nextTableSort, sortTableRows, type TableSortState } from "@/app/admin/_lib/table-sort";

type SourceSortKey = "name" | "kind" | "input" | "enabled" | "updatedAt";

export default function SourcesPage() {
  const [items, setItems] = useState<Source[]>([]);
  const [sort, setSort] = useState<TableSortState<SourceSortKey>>({
    key: "name",
    direction: "asc",
  });
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const [deletingId, setDeletingId] = useState("");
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
                  <SortableTH direction={sort.key === "updatedAt" ? sort.direction : null} onSort={() => setSort((current) => nextTableSort(current, "updatedAt"))}>Updated At</SortableTH>
                  <th className="px-3 py-2 text-right text-xs font-semibold text-[var(--muted-foreground)]">Actions</th>
                </TR>
              </THead>
              <TBody>
                {sortedItems.map((item) => (
                  <TR key={item.id}>
                    <TD>
                      <div className="font-medium">{item.name}</div>
                      <div className="text-xs text-[var(--muted-foreground)]">{item.id}</div>
                    </TD>
                    <TD>{item.kind}</TD>
                    <TD className="max-w-sm break-all">
                      <div>{item.input}</div>
                      {item.tags.length > 0 ? (
                        <div className="text-xs text-[var(--muted-foreground)]">{item.tags.join(", ")}</div>
                      ) : null}
                    </TD>
                    <TD>{item.enabled ? "yes" : "no"}</TD>
                    <TD>{new Date(item.updatedAt).toLocaleString()}</TD>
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
                            showLastSuccess
                          />
                        <Button
                          variant="destructive"
                          onClick={() => onDelete(item.id)}
                          disabled={deletingId === item.id}
                        >
                          Delete
                        </Button>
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
