"use client";

import { useEffect, useMemo, useState } from "react";
import { useForm } from "react-hook-form";
import { z } from "zod";
import { zodResolver } from "@hookform/resolvers/zod";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select } from "@/components/ui/select";
import { SortableTH, TD, TH, TBody, THead, TR, Table } from "@/components/ui/table";
import {
  formatApiError,
  listPullLogs,
  type PullLogsResponse,
  type PullLogSortField,
} from "@/app/admin/_lib/api";
import { nextTableSort, type TableSortState } from "@/app/admin/_lib/table-sort";
import { InlineError, PageTitle } from "@/app/admin/_components/common";
import { PullLogRow } from "./_components/pull-log-row";
import { localDateInput, localDateRange } from "@/app/admin/_lib/local-time";

function dateOnly(offsetDays = 0): string {
  const date = new Date();
  date.setDate(date.getDate() + offsetDays);
  return localDateInput(date);
}

const schema = z.object({
  dateFrom: z.string().regex(/^\d{4}-\d{2}-\d{2}$/),
  dateTo: z.string().regex(/^\d{4}-\d{2}-\d{2}$/),
  alias: z.string(),
  status: z.string(),
  hideUnmatched: z.boolean(),
  limit: z.number().int().min(1).max(200),
});

type FormValue = z.infer<typeof schema>;

const DEFAULT_FORM: FormValue = {
  dateFrom: dateOnly(-1),
  dateTo: dateOnly(0),
  alias: "",
  status: "",
  hideUnmatched: false,
  limit: 50,
};

export default function PullLogsPage() {
  const [timezone, setTimezone] = useState("");
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const [result, setResult] = useState<PullLogsResponse | null>(null);
  const [offset, setOffset] = useState(0);
  const [appliedFilter, setAppliedFilter] = useState<FormValue>(DEFAULT_FORM);
  const [expandedIndex, setExpandedIndex] = useState<number | null>(null);
  const [sort, setSort] = useState<TableSortState<PullLogSortField>>({
    key: "ts",
    direction: "desc",
  });

  const form = useForm<FormValue>({
    resolver: zodResolver(schema),
    defaultValues: DEFAULT_FORM,
  });

  useEffect(() => {
    const defaults = { ...DEFAULT_FORM, dateFrom: dateOnly(-1), dateTo: dateOnly(0) };
    form.reset(defaults);
    setAppliedFilter(defaults);
    setTimezone(Intl.DateTimeFormat().resolvedOptions().timeZone);
  }, [form]);

  async function load(
    nextOffset = 0,
    filters = form.getValues(),
    nextSort = sort
  ) {
    try {
      setLoading(true);
      setError("");
      const value = schema.parse(filters);
      const response = await listPullLogs({
        dateFrom: value.dateFrom,
        dateTo: value.dateTo,
        ...localDateRange(value.dateFrom, value.dateTo),
        alias: value.alias.trim() || undefined,
        status: value.status.trim() || undefined,
        hideUnmatched: value.hideUnmatched,
        limit: value.limit,
        offset: nextOffset,
        sortBy: nextSort.key,
        sortDirection: nextSort.direction,
      });
      setOffset(nextOffset);
      setAppliedFilter(value);
      setResult(response);
      setSort(nextSort);
      setExpandedIndex(null);
    } catch (err) {
      setError(formatApiError(err));
    } finally {
      setLoading(false);
    }
  }

  const hasPrev = offset > 0;
  const hasNext = Boolean(result?.hasMore);
  const from = result?.items.length ? offset + 1 : 0;
  const to = result?.items.length ? offset + result.items.length : 0;
  const total = result?.total ?? 0;

  const subtitle = useMemo(() => {
    if (!result) {
      return "No query yet";
    }
    return `${result.dateFrom} ~ ${result.dateTo}`;
  }, [result]);

  return (
    <div className="min-w-0 space-y-4">
      <PageTitle title="Pull Logs" />

      <InlineError message={error} />

      <Card>
        <CardHeader>
          <CardTitle>Filters</CardTitle>
          <p className="text-xs text-[var(--muted-foreground)]">
            Dates and times use your browser timezone{timezone ? ` · ${timezone}` : ""}
          </p>
        </CardHeader>
        <CardContent>
          <form
            className="grid gap-3 md:grid-cols-3"
            onSubmit={(event) => {
              event.preventDefault();
              void load(0);
            }}
          >
            <div>
              <Label htmlFor="dateFrom">Date From</Label>
              <Input id="dateFrom" type="date" {...form.register("dateFrom")} />
            </div>
            <div>
              <Label htmlFor="dateTo">Date To</Label>
              <Input id="dateTo" type="date" {...form.register("dateTo")} />
            </div>
            <div>
              <Label htmlFor="alias">Alias</Label>
              <Input id="alias" {...form.register("alias")} placeholder="optional" />
            </div>
            <div>
              <Label htmlFor="status">Status</Label>
              <Select id="status" {...form.register("status")}>
                <option value="">All</option>
                <option value="200">200</option>
                <option value="400">400</option>
                <option value="401">401</option>
                <option value="404">404</option>
                <option value="500">500</option>
                <option value="502">502</option>
                <option value="503">503</option>
              </Select>
            </div>
            <div>
              <Label htmlFor="limit">Limit</Label>
              <Select id="limit" {...form.register("limit", { valueAsNumber: true })}>
                <option value="20">20</option>
                <option value="50">50</option>
                <option value="100">100</option>
                <option value="200">200</option>
              </Select>
            </div>
            <div className="space-y-1 self-end">
              <label className="flex items-center gap-2 text-sm">
                <Checkbox {...form.register("hideUnmatched")} />
                <span>Hide unmatched aliases</span>
              </label>
              <p className="text-xs text-[var(--muted-foreground)]">
                Only show requests for currently configured aliases.
              </p>
            </div>
            <div className="flex items-end gap-2">
              <Button type="submit" disabled={loading}>
                {loading ? "Loading..." : "Search"}
              </Button>
              <Button
                type="button"
                variant="outline"
                disabled={loading}
                onClick={() => {
                  const defaults = { ...DEFAULT_FORM, dateFrom: dateOnly(-1), dateTo: dateOnly(0) };
                  form.reset(defaults);
                  setResult(null);
                  setError("");
                  setOffset(0);
                  setAppliedFilter(defaults);
                  setExpandedIndex(null);
                }}
              >
                Reset
              </Button>
            </div>
          </form>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Result · {subtitle}</CardTitle>
        </CardHeader>
        <CardContent className="space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2 text-sm">
            <span>
              Showing {from}-{to} / {total}
            </span>
            <div className="flex gap-2">
              <Button
                variant="outline"
                onClick={() =>
                  load(Math.max(0, offset - appliedFilter.limit), appliedFilter)
                }
                disabled={!hasPrev || loading}
              >
                Prev
              </Button>
              <Button
                variant="outline"
                onClick={() => load(offset + appliedFilter.limit, appliedFilter)}
                disabled={!hasNext || loading}
              >
                Next
              </Button>
            </div>
          </div>
          <div
            className="relative overflow-x-auto"
            role="region"
            aria-label="Pull log results"
            tabIndex={0}
          >
            <Table className="min-w-[1040px] table-fixed">
              <caption className="sr-only">
                Pull request summaries. Expand Details to view the full user agent,
                alias description, profile, and error.
              </caption>
              <colgroup>
                <col className="w-[120px]" />
                <col className="w-[190px]" />
                <col />
                <col className="w-[116px]" />
                <col className="w-[112px]" />
                <col className="w-[184px]" />
                <col className="w-[88px]" />
              </colgroup>
              <THead>
                <TR>
                  <SortableTH scope="col" direction={sort.key === "ts" ? sort.direction : null} onSort={() => { const next = nextTableSort(sort, "ts", "desc"); void load(0, appliedFilter, next); }}>Time</SortableTH>
                  <SortableTH scope="col" direction={sort.key === "alias" ? sort.direction : null} onSort={() => { const next = nextTableSort(sort, "alias"); void load(0, appliedFilter, next); }}>Description / Alias</SortableTH>
                  <SortableTH scope="col" direction={sort.key === "clientName" ? sort.direction : null} onSort={() => { const next = nextTableSort(sort, "clientName"); void load(0, appliedFilter, next); }}>Client / UA</SortableTH>
                  <SortableTH scope="col" direction={sort.key === "status" ? sort.direction : null} onSort={() => { const next = nextTableSort(sort, "status"); void load(0, appliedFilter, next); }}>Status</SortableTH>
                  <SortableTH scope="col" direction={sort.key === "latencyMs" ? sort.direction : null} onSort={() => { const next = nextTableSort(sort, "latencyMs"); void load(0, appliedFilter, next); }}>Latency / Size</SortableTH>
                  <SortableTH scope="col" direction={sort.key === "ip" ? sort.direction : null} onSort={() => { const next = nextTableSort(sort, "ip"); void load(0, appliedFilter, next); }}>IP</SortableTH>
                  <TH scope="col">Details</TH>
                </TR>
              </THead>
              <TBody>
                {(result?.items ?? []).map((item, index) => (
                  <PullLogRow
                    key={`${item.ts}-${item.alias}-${index}`}
                    item={item}
                    expanded={expandedIndex === index}
                    onToggle={() =>
                      setExpandedIndex((current) =>
                        current === index ? null : index
                      )
                    }
                  />
                ))}
                {!result?.items.length && (
                  <TR>
                    <TD
                      colSpan={7}
                      className="py-10 text-center text-[var(--muted-foreground)]"
                    >
                      {loading
                        ? "Loading..."
                        : result
                          ? "No matching pull logs."
                          : "Choose filters and search to view pull logs."}
                    </TD>
                  </TR>
                )}
              </TBody>
            </Table>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
