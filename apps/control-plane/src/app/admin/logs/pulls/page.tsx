"use client";

import { useEffect, useMemo, useState } from "react";
import { useForm } from "react-hook-form";
import { z } from "zod";
import { zodResolver } from "@hookform/resolvers/zod";
import type { Profile } from "@/modules/subscription/domain/entities";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select } from "@/components/ui/select";
import { TD, TH, TBody, THead, TR, Table } from "@/components/ui/table";
import {
  formatApiError,
  listProfiles,
  listPullLogs,
  type PullLogsResponse,
} from "@/app/admin/_lib/api";
import { InlineError, PageTitle } from "@/app/admin/_components/common";
import { PullLogRow } from "./_components/pull-log-row";

function dateOnly(offsetDays = 0): string {
  const date = new Date();
  date.setUTCDate(date.getUTCDate() + offsetDays);
  return date.toISOString().slice(0, 10);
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
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const [result, setResult] = useState<PullLogsResponse | null>(null);
  const [offset, setOffset] = useState(0);
  const [appliedFilter, setAppliedFilter] = useState<FormValue>(DEFAULT_FORM);
  const [expandedIndex, setExpandedIndex] = useState<number | null>(null);

  const form = useForm<FormValue>({
    resolver: zodResolver(schema),
    defaultValues: DEFAULT_FORM,
  });

  const profileNameById = useMemo(
    () => new Map(profiles.map((item) => [item.id, item.name])),
    [profiles]
  );

  useEffect(() => {
    let alive = true;

    async function loadProfiles() {
      try {
        const items = await listProfiles();
        if (alive) {
          setProfiles(items);
        }
      } catch (err) {
        if (alive) {
          setError(formatApiError(err));
        }
      }
    }

    void loadProfiles();

    return () => {
      alive = false;
    };
  }, []);

  async function load(nextOffset = 0, filters = form.getValues()) {
    try {
      setLoading(true);
      setError("");
      const value = schema.parse(filters);
      const response = await listPullLogs({
        dateFrom: value.dateFrom,
        dateTo: value.dateTo,
        alias: value.alias.trim() || undefined,
        status: value.status.trim() || undefined,
        hideUnmatched: value.hideUnmatched,
        limit: value.limit,
        offset: nextOffset,
      });
      setOffset(nextOffset);
      setAppliedFilter(value);
      setResult(response);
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
      <PageTitle
        title="Pull Logs"
        description="Query pull logs by date range, alias, and status code, with optional filtering of unmatched aliases."
      />

      <InlineError message={error} />

      <Card>
        <CardHeader>
          <CardTitle>Filters</CardTitle>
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
                  form.reset(DEFAULT_FORM);
                  setResult(null);
                  setError("");
                  setOffset(0);
                  setAppliedFilter(DEFAULT_FORM);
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
                <col className="w-[220px]" />
                <col className="w-[116px]" />
                <col className="w-[112px]" />
                <col className="w-[184px]" />
                <col className="w-[88px]" />
              </colgroup>
              <THead>
                <TR>
                  <TH scope="col">Time</TH>
                  <TH scope="col">Alias / Description</TH>
                  <TH scope="col">Client / UA</TH>
                  <TH scope="col">Status</TH>
                  <TH scope="col">Latency / Size</TH>
                  <TH scope="col">IP</TH>
                  <TH scope="col">Details</TH>
                </TR>
              </THead>
              <TBody>
                {(result?.items ?? []).map((item, index) => (
                  <PullLogRow
                    key={`${item.ts}-${item.alias}-${index}`}
                    item={item}
                    profileName={
                      profileNameById.get(item.profileId) ?? item.profileId
                    }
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
