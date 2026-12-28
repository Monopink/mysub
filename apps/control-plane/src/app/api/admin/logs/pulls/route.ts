import { NextResponse } from "next/server";
import { dateOnlyIso } from "@/modules/subscription/domain/rules";
import { queryPullLogs, type PullLogSortField } from "@/modules/subscription/application/pullLogs";
import { getSubscriptionService } from "@/modules/subscription/interface/container";
import { requireAdminAccess } from "@/modules/subscription/interface/adminAuth";

function fail(message: string, status = 400, details: unknown = null): NextResponse {
  return NextResponse.json({ error: message, details }, { status, headers: { "cache-control": "private, no-store" } });
}

const DAY_MS = 24 * 60 * 60 * 1000;
const MAX_DATE_RANGE_DAYS = 31;

function parseDateOnly(input: string | null | undefined): Date | null {
  if (!input) {
    return null;
  }
  if (!/^\d{4}-\d{2}-\d{2}$/.test(input)) {
    return null;
  }
  const parsed = new Date(`${input}T00:00:00.000Z`);
  if (
    Number.isNaN(parsed.getTime()) ||
    parsed.toISOString().slice(0, 10) !== input
  ) {
    return null;
  }
  return parsed;
}

function logTimestampMs(log: { ts?: string; tsMs?: number }): number | null {
  if (typeof log.tsMs === "number" && Number.isFinite(log.tsMs)) {
    return log.tsMs;
  }
  if (typeof log.ts !== "string") {
    return null;
  }
  const parsed = Date.parse(log.ts);
  return Number.isFinite(parsed) ? parsed : null;
}

function toDateOnlyIso(date: Date): string {
  return date.toISOString().slice(0, 10);
}

function datesInRange(from: Date, to: Date): string[] {
  const result: string[] = [];
  for (let t = from.getTime(); t <= to.getTime(); t += DAY_MS) {
    result.push(toDateOnlyIso(new Date(t)));
  }
  return result;
}

function daySpanInclusive(from: Date, to: Date): number {
  return Math.floor((to.getTime() - from.getTime()) / DAY_MS) + 1;
}

function parsePositiveInt(
  value: string | null,
  fallback: number,
  max: number
): number {
  if (!value) {
    return fallback;
  }
  const parsed = Number.parseInt(value, 10);
  if (!Number.isFinite(parsed) || parsed < 0) {
    return fallback;
  }
  return Math.min(parsed, max);
}

export async function GET(request: Request) {
  try {
    const auth = await requireAdminAccess(request);
    if (!auth.ok) {
      return auth.response;
    }

    const url = new URL(request.url);
    const dateFromRaw = url.searchParams.get("dateFrom");
    const dateToRaw = url.searchParams.get("dateTo");
    const alias = url.searchParams.get("alias");
    const statusRaw = url.searchParams.get("status");
    const hideUnmatchedRaw = url.searchParams.get("hideUnmatched");
    const sortByRaw = url.searchParams.get("sortBy") ?? "ts";
    const sortDirectionRaw = url.searchParams.get("sortDirection") ?? "desc";
    const sortFields: PullLogSortField[] = [
      "ts",
      "alias",
      "clientName",
      "status",
      "latencyMs",
      "resultBytes",
      "ip",
    ];
    if (!sortFields.includes(sortByRaw as PullLogSortField)) {
      return fail("invalid sort field", 400, "sortBy is not supported");
    }
    if (sortDirectionRaw !== "asc" && sortDirectionRaw !== "desc") {
      return fail("invalid sort direction", 400, "sortDirection must be asc or desc");
    }
    if (
      hideUnmatchedRaw !== null &&
      hideUnmatchedRaw !== "true" &&
      hideUnmatchedRaw !== "false"
    ) {
      return fail("invalid filter", 400, "hideUnmatched must be true or false");
    }
    const hideUnmatched = hideUnmatchedRaw === "true";
    const limit = parsePositiveInt(url.searchParams.get("limit"), 50, 200);
    const offset = parsePositiveInt(url.searchParams.get("offset"), 0, 100000);

    const defaultDate = dateOnlyIso();
    const rangeFrom = parseDateOnly(dateFromRaw ?? defaultDate);
    const rangeTo = parseDateOnly(dateToRaw ?? defaultDate);
    if (!rangeFrom || !rangeTo) {
      return fail("invalid date range", 400, "dateFrom/dateTo must be YYYY-MM-DD");
    }
    if (rangeFrom.getTime() > rangeTo.getTime()) {
      return fail("invalid date range", 400, "dateFrom cannot be after dateTo");
    }
    if (daySpanInclusive(rangeFrom, rangeTo) > MAX_DATE_RANGE_DAYS) {
      return fail(
        "invalid date range",
        400,
        `date range cannot exceed ${MAX_DATE_RANGE_DAYS} days`
      );
    }

    const fromMsRaw = url.searchParams.get("fromMs");
    const toMsRaw = url.searchParams.get("toMs");
    const rangeStartMs = fromMsRaw === null ? rangeFrom.getTime() : Number(fromMsRaw);
    const rangeEndExclusiveMs = toMsRaw === null ? rangeTo.getTime() + DAY_MS : Number(toMsRaw);
    if ((fromMsRaw === null) !== (toMsRaw === null) ||
        fromMsRaw === "" || toMsRaw === "" ||
        !Number.isSafeInteger(rangeStartMs) || !Number.isSafeInteger(rangeEndExclusiveMs) ||
        Math.abs(rangeStartMs - rangeFrom.getTime()) > DAY_MS ||
        Math.abs(rangeEndExclusiveMs - (rangeTo.getTime() + DAY_MS)) > DAY_MS ||
        rangeEndExclusiveMs <= rangeStartMs ||
        rangeEndExclusiveMs - rangeStartMs > (MAX_DATE_RANGE_DAYS + 1) * DAY_MS) {
      return fail("invalid time range", 400, "fromMs/toMs must describe the selected local date range");
    }

    let statusFilter: number | null = null;
    if (statusRaw) {
      const parsed = Number.parseInt(statusRaw, 10);
      if (!Number.isFinite(parsed) || parsed < 100 || parsed > 599) {
        return fail("invalid status", 400, "status must be an HTTP status code");
      }
      statusFilter = parsed;
    }

    const svc = getSubscriptionService();

    const dates = datesInRange(
      new Date(Math.floor(rangeStartMs / DAY_MS) * DAY_MS),
      new Date(Math.floor((rangeEndExclusiveMs - 1) / DAY_MS) * DAY_MS),
    );
    const [chunks, aliases] = await Promise.all([
      Promise.all(dates.map((date) => svc.listPullLogsByDate(date))),
      svc.listAliases(),
    ]);
    const logsInRange = chunks
      .flat()
      .filter((log) => {
        const timestamp = logTimestampMs(log);
        return (
          timestamp !== null &&
          timestamp >= rangeStartMs &&
          timestamp < rangeEndExclusiveMs
        );
      });
    const page = queryPullLogs(logsInRange, aliases, {
      alias,
      status: statusFilter,
      hideUnmatched,
      limit,
      offset,
      sortBy: sortByRaw as PullLogSortField,
      sortDirection: sortDirectionRaw,
    });

    return NextResponse.json({
      dateFrom: toDateOnlyIso(rangeFrom),
      dateTo: toDateOnlyIso(rangeTo),
      limit,
      offset,
      hideUnmatched,
      sortBy: sortByRaw,
      sortDirection: sortDirectionRaw,
      ...page,
    }, { headers: { "cache-control": "private, no-store" } });
  } catch (error) {
    return fail("failed to list pull logs", 500, String(error));
  }
}
