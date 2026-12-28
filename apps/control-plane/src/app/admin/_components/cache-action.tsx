"use client";

import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";

type CacheScope = "source" | "alias" | "global";

type CacheActionProps = {
  scope: CacheScope;
  id?: string;
  label?: string;
  showLastSuccess?: boolean;
};

type CacheStatus = {
  lastSuccessAt: number | null;
};

export function CacheAction({
  scope,
  id,
  label = "Refresh cache",
  showLastSuccess = false,
}: CacheActionProps) {
  const [pending, setPending] = useState(false);
  const [message, setMessage] = useState("");
  const [messageIsError, setMessageIsError] = useState(false);
  const [lastSuccessAt, setLastSuccessAt] = useState<number | null>(null);

  useEffect(() => {
    if (!showLastSuccess || !id) return;
    let active = true;
    void fetch(`/api/admin/cache?scope=source&id=${encodeURIComponent(id)}`, {
      cache: "no-store",
    })
      .then(async (response) => {
        if (!response.ok) return null;
        return (await response.json()) as CacheStatus;
      })
      .then((status) => {
        if (active && status) setLastSuccessAt(status.lastSuccessAt);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [id, showLastSuccess]);

  async function run() {
    setPending(true);
    setMessage("");
    setMessageIsError(false);
    try {
      const response = await fetch("/api/admin/cache", {
        method: "POST",
        headers: { "content-type": "application/json" },
        cache: "no-store",
        body: JSON.stringify({ scope, ...(id ? { id } : {}) }),
      });
      const body = (await response.json().catch(() => null)) as
        | { error?: string; outcome?: string; lastSuccessAt?: number | null }
        | null;
      if (!response.ok) {
        throw new Error(body?.error ?? `Cache action failed (${response.status})`);
      }
      if (body?.lastSuccessAt !== undefined) setLastSuccessAt(body.lastSuccessAt);
      setMessage(
        scope === "source" && body?.outcome === "refreshed"
          ? "Source refreshed"
          : scope === "source" && body?.outcome === "invalidated"
            ? "Source cache invalidated"
            : "Cache invalidated"
      );
    } catch (error) {
      setMessage(error instanceof Error ? error.message : "Cache action failed");
      setMessageIsError(true);
    } finally {
      setPending(false);
    }
  }

  return (
    <div className="flex flex-col items-end gap-1">
      <Button type="button" variant="outline" onClick={() => void run()} disabled={pending}>
        {pending ? "Working..." : label}
      </Button>
      {showLastSuccess ? (
        <span className="text-xs text-[var(--muted-foreground)]">
          Last success: {lastSuccessAt ? new Date(lastSuccessAt).toLocaleString() : "Never"}
        </span>
      ) : null}
      {message ? (
        <span
          role="status"
          className={`text-xs ${messageIsError ? "text-[var(--danger)]" : "text-[var(--muted-foreground)]"}`}
        >
          {message}
        </span>
      ) : null}
    </div>
  );
}
