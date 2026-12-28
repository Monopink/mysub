"use client";

import { useEffect, useMemo, useRef, useState, type RefObject } from "react";
import type { Profile } from "@/modules/subscription/domain/entities";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select } from "@/components/ui/select";
import { InlineError } from "@/app/admin/_components/common";
import { listPullLogs, listTargets } from "@/app/admin/_lib/api";
import { localDateInput, localDateRange } from "@/app/admin/_lib/local-time";

type PreviewSource = {
  id: string;
  name: string;
  status: string;
  nodes?: number;
  eligible?: number;
};

type PreviewResult = {
  target: string;
  clientName: string | null;
  partial: boolean;
  sources: PreviewSource[];
  skipped: Record<string, number>;
  groups: Record<string, string[]>;
};

type PreviewError = {
  error: string;
  code?: string;
  stage?: string;
  sourceId?: string;
};

export function ProfilePreview({
  profile,
  open,
  onClose,
  returnFocus,
}: {
  profile: Profile | null;
  open: boolean;
  onClose: () => void;
  returnFocus: RefObject<HTMLButtonElement | null>;
}) {
  const [target, setTarget] = useState("");
  const [targets, setTargets] = useState<string[]>([]);
  const [customAgent, setCustomAgent] = useState<string>();
  const [recentAgents, setRecentAgents] = useState<string[]>([]);
  const [suggestedAgent, setSuggestedAgent] = useState("");
  const [result, setResult] = useState<PreviewResult | null>(null);
  const [error, setError] = useState<PreviewError | null>(null);
  const [loading, setLoading] = useState(false);
  const previewControllerRef = useRef<AbortController | null>(null);


  const targetOptions = useMemo(
    () => [...new Set([...(profile ? [profile.target] : []), ...targets])],
    [profile, targets]
  );
  const automatic = (target.trim() || profile?.target || "") === "auto";
  const userAgent = customAgent ?? (automatic ? suggestedAgent : "");

  useEffect(() => {
    if (!profile || !open) return;
    setTarget(profile.target);
    setTargets([]);
    setCustomAgent(undefined);
    setRecentAgents([]);
    setSuggestedAgent("");
    setResult(null);
    setError(null);
    setLoading(false);

    let active = true;
    previewControllerRef.current?.abort();
    const todayDate = new Date();
    const fromDate = new Date(todayDate);
    fromDate.setDate(fromDate.getDate() - 6);
    const dateFrom = localDateInput(fromDate);
    const dateTo = localDateInput(todayDate);
    const { fromMs, toMs } = localDateRange(dateFrom, dateTo);
    void Promise.all([
      listTargets().catch(() => []),
      listPullLogs({ dateFrom, dateTo, fromMs, toMs, limit: 200, hideUnmatched: true })
        .catch(() => ({ items: [] })),
    ]).then(([availableTargets, response]) => {
      if (!active) return;
      setTargets(availableTargets);
      const recent = response.items
        .filter(({ ua }) => ua?.trim() && ua.length <= 512 && !/[\u0000-\u001f\u007f]/u.test(ua))
        .sort((left, right) => Number(right.profileId === profile.id) - Number(left.profileId === profile.id));
      setRecentAgents([...new Set(recent.map(({ ua }) => ua))]);
      setSuggestedAgent(recent.find((item) => item.targetSource === "user-agent" && item.status === 200)?.ua ?? "");
    });
    return () => {
      active = false;
      previewControllerRef.current?.abort();
    };
  }, [open, profile]);

  async function preview(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!profile) return;
    if (automatic && !userAgent.trim()) {
      setError({ error: "Select or enter a client User-Agent to preview Auto." });
      return;
    }
    setLoading(true);
    setError(null);
    setResult(null);
    previewControllerRef.current?.abort();
    const controller = new AbortController();
    previewControllerRef.current = controller;
    try {
      const response = await fetch("/api/admin/preview", {
        method: "POST",
        headers: { "content-type": "application/json" },
        cache: "no-store",
        signal: controller.signal,
        body: JSON.stringify({
          profileId: profile.id,
          target: target.trim() || profile.target,
          ...(userAgent.trim() ? { userAgent: userAgent.trim() } : {}),
        }),
      });
      const body = (await response.json()) as PreviewResult | PreviewError;
      if (!response.ok || "error" in body) {
        setError("error" in body ? body : { error: `Preview failed (${response.status})` });
        return;
      }
      setResult(body);
    } catch {
      if (!controller.signal.aborted) setError({ error: "Preview request failed" });
    } finally {
      if (!controller.signal.aborted) setLoading(false);
    }
  }

  return (
    <Dialog open={open && Boolean(profile)} onOpenChange={(nextOpen) => !nextOpen && onClose()}>
      <DialogContent
        className="max-w-3xl"
        aria-describedby={undefined}
        onCloseAutoFocus={(event) => {
          if (returnFocus.current?.isConnected) {
            event.preventDefault();
            returnFocus.current.focus();
          }
        }}
      >
        <DialogHeader>
          <DialogTitle>Preview{profile ? ` · ${profile.name}` : ""}</DialogTitle>
          <Button variant="ghost" onClick={onClose}>Close</Button>
        </DialogHeader>
        <DialogBody className="space-y-4">
          {profile ? (
            <form className="grid gap-3 sm:grid-cols-2" onSubmit={preview}>
              <div>
                <Label htmlFor="preview-target">Target</Label>
                <Select
                  id="preview-target"
                  value={target}
                  onChange={(event) => setTarget(event.target.value)}
                >
                  {targetOptions.map((option) => (
                    <option key={option} value={option}>{option}</option>
                  ))}
                </Select>
              </div>
              <div>
                <Label htmlFor="preview-ua">User-Agent {automatic ? "(required for Auto)" : "(optional)"}</Label>
                <Input
                  id="preview-ua"
                  list="recent-ua"
                  value={userAgent}
                  onChange={(event) => setCustomAgent(event.target.value)}
                  placeholder="Select recent or enter a User-Agent"
                  maxLength={512}
                  autoComplete="off"
                />
                <datalist id="recent-ua">
                  {recentAgents.map((agent) => <option key={agent} value={agent} />)}
                </datalist>
              </div>
              <div className="sm:col-span-2">
                <Button type="submit" disabled={loading}>
                  {loading ? "Previewing..." : "Run preview"}
                </Button>
              </div>
            </form>
          ) : null}
          {error ? (
            <div className="space-y-1">
              <InlineError message={error.error} />
              {(error.code || error.stage) ? (
                <p className="text-xs text-[var(--muted-foreground)]">
                  {error.code ? `Code: ${error.code}` : ""}
                  {error.code && error.stage ? " · " : ""}
                  {error.stage ? `Stage: ${error.stage}` : ""}
                </p>
              ) : null}
              {error.sourceId ? <p className="text-xs text-[var(--muted-foreground)]">Source ID: {error.sourceId}</p> : null}
            </div>
          ) : null}
          {result ? (
            <div className="space-y-4 text-sm">
              <p>
                <span className="font-medium">{result.target}</span>
                {result.clientName ? ` · ${result.clientName}` : ""}
                {result.partial ? " · Partial result" : ""}
              </p>
              <div className="overflow-x-auto">
                <table className="w-full text-left text-xs">
                  <thead className="text-[var(--muted-foreground)]">
                    <tr>
                      <th className="py-1 pr-3">Source</th>
                      <th className="py-1 pr-3">Status</th>
                      <th className="py-1 pr-3">Nodes</th>
                      <th className="py-1">Eligible</th>
                    </tr>
                  </thead>
                  <tbody>
                    {result.sources.map((source) => (
                      <tr key={source.id} className="border-t border-[var(--border)]">
                        <td className="py-1 pr-3">
                          <span className="font-medium">{source.name}</span>
                          <span className="ml-1 text-[var(--muted-foreground)]">{source.id}</span>
                        </td>
                        <td className="py-1 pr-3">{source.status}</td>
                        <td className="py-1 pr-3">{source.nodes ?? "—"}</td>
                        <td className="py-1">{source.eligible ?? "—"}</td>
                      </tr>
                    ))}
                    {result.sources.length === 0 ? (
                      <tr><td colSpan={4} className="py-2 text-[var(--muted-foreground)]">No source results.</td></tr>
                    ) : null}
                  </tbody>
                </table>
              </div>
              {Object.keys(result.skipped).length > 0 ? (
                <div>
                  <h4 className="mb-1 font-medium">Skipped</h4>
                  <ul className="list-inside list-disc text-xs">
                    {Object.entries(result.skipped).map(([reason, count]) => <li key={reason}>{reason}: {count}</li>)}
                  </ul>
                </div>
              ) : null}
              {Object.keys(result.groups).length > 0 ? (
                <div className="space-y-1 text-xs">
                  {Object.entries(result.groups).map(([name, members]) => (
                    <details key={name}>
                      <summary className="cursor-pointer font-medium">
                        {name} <span className="text-[var(--muted-foreground)]">({members.length})</span>
                      </summary>
                      <p className="py-1 text-[var(--muted-foreground)]">
                        {members.join(", ") || "No members"}
                      </p>
                    </details>
                  ))}
                </div>
              ) : null}
            </div>
          ) : null}
        </DialogBody>
      </DialogContent>
    </Dialog>
  );
}
