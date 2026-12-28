"use client";

import { useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import type { Template } from "@/modules/subscription/domain/entities";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { SortableTH, TD, TBody, THead, TR, Table } from "@/components/ui/table";
import {
  formatApiError,
  listTemplates,
  removeTemplate,
} from "@/app/admin/_lib/api";
import {
  InlineError,
  LinkButton,
  PageTitle,
} from "@/app/admin/_components/common";
import { RowActionItem, RowActions } from "@/app/admin/_components/row-actions";
import { nextTableSort, sortTableRows, type TableSortState } from "@/app/admin/_lib/table-sort";

type TemplateSortKey = "name" | "ref" | "enabled" | "updatedAt";

export default function TemplatesPage() {
  const [items, setItems] = useState<Template[]>([]);
  const [sort, setSort] = useState<TableSortState<TemplateSortKey>>({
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
      const templates = await listTemplates();
      setItems(templates);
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
    if (!window.confirm(`Delete config ${id}?`)) {
      return;
    }
    try {
      setDeletingId(id);
      setError("");
      await removeTemplate(id);
      toast.success("Config deleted");
      await refresh();
    } catch (err) {
      toast.error("Failed to delete config", {
        description: formatApiError(err),
        duration: Infinity,
      });
    } finally {
      setDeletingId("");
    }
  }

  return (
    <div className="space-y-4">
      <PageTitle title="Configs" />
      <InlineError message={error} />

      <Card>
        <CardHeader className="flex flex-row items-center justify-between">
          <CardTitle>Config List</CardTitle>
          <LinkButton href="/admin/configs/new">
            New Config
          </LinkButton>
        </CardHeader>
        <CardContent>
          {loading ? <p className="text-sm">Loading...</p> : null}
          <div className="overflow-x-auto">
            <Table>
              <THead>
                <TR>
                  <SortableTH direction={sort.key === "name" ? sort.direction : null} onSort={() => setSort((current) => nextTableSort(current, "name"))}>Name</SortableTH>
                  <SortableTH direction={sort.key === "ref" ? sort.direction : null} onSort={() => setSort((current) => nextTableSort(current, "ref"))}>Ref</SortableTH>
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
                    <TD className="max-w-sm break-all">{item.ref}</TD>
                    <TD>{item.enabled ? "yes" : "no"}</TD>
                    <TD>{new Date(item.updatedAt).toLocaleString()}</TD>
                    <TD>
                      <div className="flex justify-end gap-2 whitespace-nowrap">
                        <LinkButton
                          href={`/admin/configs/${encodeURIComponent(item.id)}/edit`}
                          variant="outline"
                        >
                          Edit
                        </LinkButton>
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
