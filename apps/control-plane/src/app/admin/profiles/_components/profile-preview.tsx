"use client";

import { useState } from "react";
import type { Profile } from "@/modules/subscription/domain/entities";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { InlineError } from "@/app/admin/_components/common";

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

export function ProfilePreview({ profile }: { profile: Profile }) {
  const [open, setOpen] = useState(false);
  const [target, setTarget] = useState(profile.target);
  const [userAgent, setUserAgent] = useState("");
  const [result, setResult] = useState<PreviewResult | null>(null);
  const [error, setError] = useState<PreviewError | null>(null);
  const [loading, setLoading] = useState(false);

  async function preview(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setLoading(true);
    setError(null);
    setResult(null);
    try {
      const response = await fetch("/api/admin/preview", {
        method: "POST",
        headers: { "content-type": "application/json" },
        cache: "no-store",
        body: JSON.stringify({
          profileId: profile.id,
          target: target.trim() || profile.target,
          ...(userAgent.trim() ? { userAgent: userAgent.trim() } : {}),
        }),
      });
      const body = (await response.json()) as PreviewResult | PreviewError;
      if (!response.ok || "error" in body) {
        setError(
          "error" in body
            ? body
            : { error: `Preview failed (${response.status})` }
        );
        return;
      }
      setResult(body);
    } catch {
      setError({ error: "Preview request failed" });
    } finally {
      setLoading(false);
    }
  }

  return (
    <div className="inline-block">
      <Button
        type="button"
        variant="outline"
        onClick={() => setOpen((current) => !current)}
        aria-expanded={open}
      >
        {open ? "Close preview" : "Preview"}
      </Button>
      {open && (
        <Card className="mt-3 min-w-[min(42rem,80vw)] text-left">
          <CardHeader>
            <CardTitle>Preview · {profile.name}</CardTitle>
          </CardHeader>
          <CardContent className="space-y-4">
            <form className="grid gap-3 sm:grid-cols-2" onSubmit={preview}>
              <div>
                <Label htmlFor={`preview-target-${profile.id}`}>Target</Label>
                <Input
                  id={`preview-target-${profile.id}`}
                  value={target}
                  onChange={(event) => setTarget(event.target.value)}
                  placeholder={profile.target}
                />
              </div>
              <div>
                <Label htmlFor={`preview-ua-${profile.id}`}>User-Agent (optional for Auto)</Label>
                <Input
                  id={`preview-ua-${profile.id}`}
                  value={userAgent}
                  onChange={(event) => setUserAgent(event.target.value)}
                  placeholder="Auto target resolution"
                />
              </div>
              <div className="sm:col-span-2">
                <Button type="submit" disabled={loading}>
                  {loading ? "Previewing..." : "Run preview"}
                </Button>
              </div>
            </form>
            {error && (
              <div className="space-y-1">
                <InlineError message={error.error} />
                {(error.code || error.stage) && (
                  <p className="text-xs text-[var(--muted-foreground)]">
                    {error.code && <span>Code: {error.code}</span>}
                    {error.code && error.stage && " · "}
                    {error.stage && <span>Stage: {error.stage}</span>}
                  </p>
                )}
                {error.sourceId && (
                  <p className="text-xs text-[var(--muted-foreground)]">Source ID: {error.sourceId}</p>
                )}
              </div>
            )}
            {result && (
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
                          <td className="py-1">
                            {source.eligible ?? "—"}
                          </td>
                        </tr>
                      ))}
                      {result.sources.length === 0 && (
                        <tr>
                          <td colSpan={4} className="py-2 text-[var(--muted-foreground)]">
                            No source results.
                          </td>
                        </tr>
                      )}
                    </tbody>
                  </table>
                </div>
                {Object.keys(result.skipped).length > 0 && (
                  <div>
                    <h4 className="mb-1 font-medium">Skipped</h4>
                    <ul className="list-inside list-disc text-xs">
                      {Object.entries(result.skipped).map(([reason, count]) => (
                        <li key={reason}>{reason}: {count}</li>
                      ))}
                    </ul>
                  </div>
                )}
                {Object.keys(result.groups).length > 0 && (
                  <div>
                    <h4 className="mb-1 font-medium">Groups</h4>
                    <ul className="space-y-1 text-xs">
                      {Object.entries(result.groups).map(([name, members]) => (
                        <li key={name}>
                          <span className="font-medium">{name}</span>
                          <span className="text-[var(--muted-foreground)]"> · {members.join(", ") || "No members"}</span>
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
              </div>
            )}
          </CardContent>
        </Card>
      )}
    </div>
  );
}
