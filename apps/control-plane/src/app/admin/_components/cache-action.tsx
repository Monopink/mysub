"use client";

import { useEffect, useState } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { DropdownMenuItem } from "@/components/ui/dropdown-menu";

type CacheScope = "source" | "alias" | "global";

type CacheActionProps = {
  scope: CacheScope;
  id?: string;
  label?: string;
  menuItem?: boolean;
  destructive?: boolean;
  onComplete?: () => void;
};

type CacheStatus = {
  lastSuccessAt: number | null;
};

export function CacheAction({
  scope,
  id,
  label = "Refresh cache",
  menuItem = false,
  destructive = false,
  onComplete,
}: CacheActionProps) {
  const [pending, setPending] = useState(false);

  async function run() {
    setPending(true);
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
      onComplete?.();
      toast.success(
        scope === "source" && body?.outcome === "refreshed"
          ? "Source refreshed"
          : scope === "source" && body?.outcome === "invalidated"
            ? "Source cache invalidated"
            : "Cache invalidated"
      );
    } catch (error) {
      const errorMessage = error instanceof Error ? error.message : "Cache action failed";
      toast.error(errorMessage);
    } finally {
      setPending(false);
    }
  }

  return (
    <>
      {menuItem ? (
        <DropdownMenuItem disabled={pending} onSelect={() => void run()}>
          {pending ? "Working..." : label}
        </DropdownMenuItem>
      ) : (
        <div className="flex flex-col items-end gap-1">
          <Button type="button" variant={destructive ? "destructive" : "outline"} onClick={() => void run()} disabled={pending}>
            {pending ? "Working..." : label}
          </Button>
        </div>
      )}
    </>
  );
}

export function SourceCacheStatus({
  id,
  refreshKey = 0,
}: {
  id: string;
  refreshKey?: number;
}) {
  const [lastSuccessAt, setLastSuccessAt] = useState<number | null>(null);

  useEffect(() => {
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
  }, [id, refreshKey]);

  return (
    <div className="text-xs text-[var(--muted-foreground)]">
      <span>Last fetched </span>
      <time
        dateTime={lastSuccessAt ? new Date(lastSuccessAt).toISOString() : undefined}
        title={lastSuccessAt ? new Date(lastSuccessAt).toLocaleString() : "Never"}
      >
        {lastSuccessAt
          ? new Date(lastSuccessAt).toLocaleString(undefined, {
              month: "numeric",
              day: "numeric",
              hour: "numeric",
              minute: "2-digit",
            })
          : "Never"}
      </time>
    </div>
  );
}
