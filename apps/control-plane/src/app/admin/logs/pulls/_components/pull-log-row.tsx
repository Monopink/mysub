"use client";

import { useEffect, useId, useState } from "react";
import type { PullDiagnostic, PullLogEntry } from "@/modules/subscription/domain/entities";
import { Button } from "@/components/ui/button";
import { TD, TR } from "@/components/ui/table";
import { formatAlias } from "@/app/admin/_lib/format-alias";
import { cn } from "@/lib/utils";
import { localTimestamp } from "@/app/admin/_lib/local-time";

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) {
    return "—";
  }
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  const unit =
    bytes < 1 ? 0 : Math.min(Math.floor(Math.log2(bytes) / 10), units.length - 1);
  return `${(bytes / 1024 ** unit).toFixed(unit === 0 ? 0 : 2)} ${units[unit]}`;
}

function CopyButton({
  value,
  label,
  compact = false,
}: {
  value: string;
  label: string;
  compact?: boolean;
}) {
  const [state, setState] = useState<
    "idle" | "copying" | "copied" | "failed"
  >("idle");
  const feedback =
    state === "copied"
      ? `${label} copied`
      : state === "failed"
        ? "Copy failed. Select and copy the text."
        : "";

  useEffect(() => {
    if (state !== "copied" && state !== "failed") {
      return;
    }
    const timer = window.setTimeout(() => setState("idle"), 3000);
    return () => window.clearTimeout(timer);
  }, [state]);

  async function copy() {
    setState("copying");
    try {
      await navigator.clipboard.writeText(value);
      setState("copied");
    } catch {
      setState("failed");
    }
  }

  return (
    <span className="inline-flex shrink-0 items-center gap-2">
      <Button
        variant="ghost"
        className={cn(
          "h-7 px-2 text-xs",
          compact && "h-6 w-6 p-0",
          state === "failed" && "text-[var(--danger)]"
        )}
        disabled={!value || state === "copying"}
        aria-label={`Copy ${label}`}
        title={feedback || `Copy ${label}`}
        onClick={() => void copy()}
      >
        {compact ? (
          state === "copied" ? (
            <span aria-hidden="true">✓</span>
          ) : state === "failed" ? (
            <span aria-hidden="true">!</span>
          ) : (
            <svg
              aria-hidden="true"
              width="14"
              height="14"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              strokeWidth="1.5"
            >
              <rect x="8" y="8" width="12" height="13" rx="2" />
              <path d="M16 8V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h3" />
            </svg>
          )
        ) : state === "copied" ? (
          "Copied"
        ) : state === "failed" ? (
          "Retry copy"
        ) : (
          "Copy"
        )}
      </Button>
      <span
        role="status"
        className={
          compact || state !== "failed"
            ? "sr-only"
            : "text-xs text-[var(--danger)]"
        }
      >
        {feedback}
      </span>
    </span>
  );
}

function DetailField({
  label,
  value,
  copy = false,
  wide = false,
  monospace = false,
}: {
  label: string;
  value: string;
  copy?: boolean;
  wide?: boolean;
  monospace?: boolean;
}) {
  if (!value) return null;
  return (
    <div className={cn("min-w-0", wide && "sm:col-span-2")}>
      <dt className="mb-1 flex flex-wrap items-center gap-2 text-xs font-medium text-[var(--muted-foreground)]">
        {label}
        {copy && <CopyButton value={value} label={label} />}
      </dt>
      <dd
        className={cn(
          "whitespace-pre-wrap text-sm [overflow-wrap:anywhere]",
          monospace && "font-mono text-xs leading-5"
        )}
      >
        {value || "—"}
      </dd>
    </div>
  );
}

function SourceTable({ sources }: { sources: NonNullable<PullDiagnostic["sources"]> }) {
  return (
    <div className="min-w-0 sm:col-span-2">
      <dt className="mb-2 text-xs font-medium text-[var(--muted-foreground)]">Sources</dt>
      <dd className="overflow-x-auto">
        <table className="w-full text-left text-xs">
          <thead><tr className="border-b border-[var(--border)]"><th className="py-2 pr-4">Source</th><th className="py-2 pr-4">Status</th><th className="py-2">Nodes</th></tr></thead>
          <tbody>{sources.map(source => (
            <tr key={source.id} className="border-b border-[var(--border)] last:border-0">
              <td className="py-2 pr-4"><span className="font-medium">{source.name || source.id}</span><span className="ml-2 text-[var(--muted-foreground)]">{source.id}</span></td>
              <td className="py-2 pr-4">{source.status}</td><td className="py-2">{source.nodes ?? "—"}</td>
            </tr>
          ))}</tbody>
        </table>
      </dd>
    </div>
  );
}

function DetailSection({ title, children, collapsed = false }: {
  title: string;
  children: React.ReactNode;
  collapsed?: boolean;
}) {
  return (
    <details open={!collapsed} className="rounded-lg border border-[var(--border)] bg-[var(--card)]">
      <summary className="cursor-pointer px-4 py-3 text-sm font-semibold">{title}</summary>
      <dl className="grid min-w-0 gap-x-6 gap-y-4 border-t border-[var(--border)] p-4 sm:grid-cols-2">{children}</dl>
    </details>
  );
}

export function PullLogRow({
  item,
  expanded,
  onToggle,
}: {
  item: PullLogEntry;
  expanded: boolean;
  onToggle: () => void;
}) {
  const detailsId = useId();
  const diagnostic = item.diagnostic;
  const pullLog = item as typeof item & {
    resource?: string | null;
    tsMs?: number;
  };
  const timestampMs =
    typeof pullLog.tsMs === "number" && Number.isFinite(pullLog.tsMs)
      ? pullLog.tsMs
      : Date.parse(item.ts);
  const date = new Date(timestampMs);
  const timestampUtc = Number.isFinite(timestampMs)
    ? date.toISOString()
    : item.ts;
  const generatedAtLocal =
    typeof diagnostic?.generatedAtMs === "number" &&
    Number.isFinite(diagnostic.generatedAtMs)
      ? localTimestamp(diagnostic.generatedAtMs)
      : "";
  const aliasAtDownload = formatAlias(item.alias, item.aliasDescription);
  const aliasLabel = formatAlias(
    item.alias,
    item.aliasDescription?.trim() || item.currentAliasDescription
  );
  const profileName = item.profileName?.trim();
  const statusColor =
    item.status >= 500
      ? "bg-red-500/10 text-red-700 dark:text-red-300"
      : item.status >= 400
        ? "bg-amber-500/10 text-amber-800 dark:text-amber-300"
        : item.status >= 300
          ? "bg-blue-500/10 text-blue-700 dark:text-blue-300"
          : "bg-emerald-500/10 text-emerald-700 dark:text-emerald-300";

  return (
    <>
      <TR
        className={
          expanded ? "bg-[var(--muted)]/50" : "hover:bg-[var(--muted)]/30"
        }
      >
        <TD>
          <time
            dateTime={timestampUtc}
            title={localTimestamp(timestampMs)}
            className="block whitespace-nowrap text-xs leading-5 tabular-nums"
          >
            <span className="block">{Number.isFinite(timestampMs) ? date.toLocaleDateString() : "Invalid timestamp"}</span>
            <span className="block text-[var(--muted-foreground)]">
              {Number.isFinite(timestampMs) ? date.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit", second: "2-digit", fractionalSecondDigits: 3, hourCycle: "h23" }) : "—"}
            </span>
          </time>
        </TD>
        <TD>
          <div
            className="line-clamp-2 whitespace-pre-wrap font-medium [overflow-wrap:anywhere]"
            title={aliasLabel}
          >
            {aliasLabel}
          </div>
        </TD>
        <TD>
          <div
            className="line-clamp-2 [overflow-wrap:anywhere]"
            title={item.ua || undefined}
          >
            {item.clientName ? `${item.clientName}${item.clientVersion ? ` / ${item.clientVersion}` : ""}` : item.ua.trim() || "Unknown client"}
          </div>
        </TD>
        <TD>
          <span
            className={cn(
              "inline-flex rounded-md px-2 py-0.5 text-xs font-semibold tabular-nums",
              statusColor
            )}
          >
            {item.status}
          </span>
          {item.error && (
            <div
              className="mt-1 truncate text-xs leading-5 text-[var(--danger)]"
              title={item.error}
            >
              {item.error}
            </div>
          )}
        </TD>
        <TD className="whitespace-nowrap text-xs leading-5 tabular-nums">
          <div>{item.latencyMs.toLocaleString()} ms</div>
          <div
            className="text-[var(--muted-foreground)]"
            title={`${item.resultBytes.toLocaleString()} bytes`}
          >
            {formatBytes(item.resultBytes)}
          </div>
        </TD>
        <TD>
          <div className="flex min-w-0 items-center gap-1">
            <span
              className="min-w-0 truncate font-mono text-xs"
              title={item.ip}
            >
              {item.ip || "—"}
            </span>
            {item.ip && item.ip !== "unknown" && (
              <CopyButton value={item.ip} label="IP" compact />
            )}
          </div>
        </TD>
        <TD className="text-right">
          <Button
            variant="outline"
            className="h-7 px-2 text-xs"
            aria-expanded={expanded}
            aria-controls={expanded ? detailsId : undefined}
            aria-label={`${expanded ? "Hide" : "Show"} details for ${item.alias}`}
            onClick={onToggle}
          >
            {expanded ? "Hide" : "Details"}
          </Button>
        </TD>
      </TR>
      {expanded && (
        <TR id={detailsId} className="bg-[var(--muted)]/30">
          <TD colSpan={7} className="p-4">
            <div
              aria-label={`Request details for ${item.alias}`}
              className="grid min-w-0 gap-3"
            >
              <DetailSection title="Request and response">
              <DetailField label="Time (local)" value={localTimestamp(timestampMs)} />
              <DetailField label="Alias at download" value={aliasAtDownload} />
              <DetailField
                label="Profile at download"
                value={
                  profileName ||
                  (item.profileId === "unknown"
                    ? "Profile not resolved"
                    : "Historical name not recorded")
                }
              />
              <DetailField
                label="Config at download"
                value={item.configName || (item.configId ? "Historical name not recorded" : "Config not recorded")}
              />
              <DetailField label="Requested Target" value={item.requestedTarget || "Not recorded"} monospace />
              <DetailField label="Target" value={item.target || "Not recorded"} monospace />
              <DetailField
                label="Node list"
                value={item.nodeList === true ? "Yes" : item.nodeList === false ? "No" : "Not recorded"}
              />
              <DetailField
                label="Target selected by"
                value={
                  item.targetSource === "user-agent"
                    ? "User-Agent"
                    : item.targetSource === "fixed"
                      ? "Fixed"
                      : "Not recorded"
                }
              />
              <DetailField label="Resource" value={pullLog.resource || ""} monospace />
              <DetailField label="Status" value={String(item.status)} />
              <DetailField label="Latency" value={`${item.latencyMs.toLocaleString()} ms`} />
              <DetailField label="Response size" value={`${item.resultBytes.toLocaleString()} bytes`} />
              </DetailSection>
              {diagnostic && (item.status >= 400 || item.error) && (
                <DetailSection title="Failure diagnosis">
                <>
                  <DetailField label="Error code" value={diagnostic.code} monospace />
                  <DetailField label="Error stage" value={diagnostic.stage} monospace />
                  <DetailField
                    label="Source position"
                    value={
                      diagnostic.sourceIndex === undefined
                        ? ""
                        : `${diagnostic.sourceGroup || "source"} #${diagnostic.sourceIndex}`
                    }
                  />
                  <DetailField label="Source ID" value={diagnostic.sourceId || ""} monospace />
                  <DetailField label="Source name" value={diagnostic.sourceName || ""} />
                  <DetailField label="Source protocol" value={diagnostic.sourceProtocol || ""} monospace />
                  <DetailField label="Source host" value={diagnostic.sourceHost || ""} monospace />
                  <DetailField
                    label="Source port"
                    value={diagnostic.sourcePort?.toString() || ""}
                    monospace
                  />
                  <DetailField
                    label="Upstream status"
                    value={diagnostic.upstreamStatus?.toString() || ""}
                    monospace
                  />
                  <DetailField
                    label="Converter status"
                    value={diagnostic.converterStatus?.toString() || ""}
                    monospace
                  />
                  {diagnostic.rulesets && (
                    <>
                      <DetailField
                        label="Rulesets"
                        value={`${diagnostic.rulesets.fetchOk ?? 0} loaded, ${diagnostic.rulesets.fetchFail ?? 0} failed, ${diagnostic.rulesets.total ?? "?"} total`}
                      />
                      <DetailField
                        label="Ruleset failure sample"
                        value={diagnostic.rulesets.failSample || ""}
                        monospace
                        wide
                      />
                    </>
                  )}
                  <DetailField label="Error" value={item.error || ""} copy wide monospace />
                </>
                </DetailSection>
              )}
              {diagnostic && (
                <>
                <DetailSection title="Sources and cache · this request">
                  <DetailField label="Source cache" value={diagnostic.sourceCache || ""} monospace />
                  <DetailField label="Output cache" value={diagnostic.outputCache || ""} monospace />
                  <DetailField label="Partial result" value={diagnostic.partial === undefined ? "" : diagnostic.partial ? "Yes" : "No"} />
                  <DetailField label="Groups" value={diagnostic.groups?.toString() ?? ""} />
                  <DetailField label="Forwarded rulesets" value={diagnostic.forwardedRulesets?.toString() ?? ""} />
                  {diagnostic.sources && <SourceTable sources={diagnostic.sources} />}
                </DetailSection>
                {(diagnostic.generationId || generatedAtLocal || diagnostic.generatedSources || diagnostic.generatedSourceCache) && (
                <DetailSection title="Original generation" collapsed>
                  {diagnostic.generatedSourceCache && (
                    <DetailField label="Source cache at generation" value={diagnostic.generatedSourceCache} monospace />
                  )}
                  <DetailField label="Generation ID" value={diagnostic.generationId || ""} monospace />
                  <DetailField
                    label="Generated at (local)"
                    value={generatedAtLocal}
                    monospace
                  />
                  <DetailField label="Generation elapsed" value={diagnostic.elapsedMs === undefined ? "" : `${diagnostic.elapsedMs} ms`} />
                  {diagnostic.generatedSources && <SourceTable sources={diagnostic.generatedSources} />}
                </DetailSection>
                )}
                </>
              )}
              {item.error && !diagnostic && <DetailSection title="Failure"><DetailField label="Error" value={item.error} copy wide monospace /></DetailSection>}
              <DetailSection title="User-Agent and request identifiers" collapsed>
              <DetailField label="IP" value={item.ip} copy monospace />
              <DetailField label="Request ID" value={item.requestId || ""} copy monospace />
              <DetailField label="Timestamp (UTC)" value={timestampUtc} copy monospace />
              <DetailField label="UA" value={item.ua} copy wide monospace />
              </DetailSection>
            </div>
          </TD>
        </TR>
      )}
    </>
  );
}
