"use client";

import { useEffect, useState } from "react";
import { useForm } from "react-hook-form";
import { z } from "zod";
import { zodResolver } from "@hookform/resolvers/zod";
import type { Source } from "@/modules/subscription/domain/entities";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

const schema = z.object({
  name: z.string().trim().min(1, "name is required"),
  kind: z.enum(["node", "subscription"]),
  input: z.string().trim().min(1, "input is required"),
  tags: z.string(),
  enabled: z.boolean(),
});

export type SourceFormValue = z.infer<typeof schema>;

type SourcePreview = {
  protocol: string;
  address: string;
  port: number;
  authenticated: boolean;
  tls: boolean;
  remark: string;
};

export function SourceForm({
  mode,
  initial,
  submitting,
  onSubmit,
}: {
  mode: "create" | "edit";
  initial?: Source;
  submitting: boolean;
  onSubmit: (value: SourceFormValue) => Promise<void>;
}) {
  const [preview, setPreview] = useState<SourcePreview | null>(null);
  const [previewing, setPreviewing] = useState(false);
  const [previewError, setPreviewError] = useState("");
  const form = useForm<SourceFormValue>({
    resolver: zodResolver(schema),
    defaultValues: {
      name: initial?.name ?? "",
      kind: initial?.kind ?? "subscription",
      input: initial?.input ?? "",
      tags: initial?.tags.join(", ") ?? "",
      enabled: initial?.enabled ?? true,
    },
  });
  const kind = form.watch("kind");
  const input = form.watch("input");

  useEffect(() => {
    setPreview(null);
    setPreviewError("");
  }, [kind, input]);

  async function handlePreview() {
    setPreview(null);
    setPreviewError("");
    setPreviewing(true);
    try {
      const response = await fetch("/api/admin/sources/preview", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ kind, input: input.trim() }),
        cache: "no-store",
      });
      const body = await response.json();
      if (!response.ok) throw new Error("Source preview failed");
      if (form.getValues("kind") === kind && form.getValues("input").trim() === input.trim()) {
        setPreview(body as SourcePreview);
      }
    } catch {
      if (form.getValues("kind") === kind && form.getValues("input").trim() === input.trim()) {
        setPreviewError("Unable to preview this single-node source.");
      }
    } finally {
      setPreviewing(false);
    }
  }

  return (
    <form
      onSubmit={form.handleSubmit(async (value) => {
        await onSubmit(value);
      })}
      className="grid gap-3"
    >
      <div>
        <Label htmlFor="name">Name</Label>
        <Input id="name" {...form.register("name")} />
      </div>
      <div>
        <Label htmlFor="kind">Kind</Label>
        <select id="kind" className="w-full rounded-md border bg-background px-3 py-2 text-sm" {...form.register("kind")}>
          <option value="subscription">Subscription</option>
          <option value="node">Single node</option>
        </select>
      </div>
      <div>
        <Label htmlFor="input">Input</Label>
        <Input id="input" {...form.register("input")} />
      </div>
      <div className="grid gap-2">
        <div>
          <Button
            type="button"
            variant="outline"
            disabled={kind !== "node" || !input.trim() || previewing}
            onClick={handlePreview}
          >
            {previewing ? "Validating..." : "Preview single node"}
          </Button>
        </div>
        {previewError ? <p role="alert" className="text-sm text-destructive">{previewError}</p> : null}
        {preview ? (
          <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 rounded-md border p-3 text-sm">
            <dt className="text-muted-foreground">Protocol</dt><dd>{preview.protocol}</dd>
            <dt className="text-muted-foreground">Address</dt><dd>{preview.address}:{preview.port}</dd>
            <dt className="text-muted-foreground">Authentication</dt><dd>{preview.authenticated ? "Configured" : "None"}</dd>
            <dt className="text-muted-foreground">TLS</dt><dd>{preview.tls ? "Enabled" : "Disabled"}</dd>
            <dt className="text-muted-foreground">Remark</dt><dd>{preview.remark || "—"}</dd>
          </dl>
        ) : null}
      </div>
      <div>
        <Label htmlFor="tags">Tags</Label>
        <Input id="tags" placeholder="main, media" {...form.register("tags")} />
      </div>
      <label className="flex items-center gap-2 text-sm">
        <Checkbox {...form.register("enabled")} />
        <span>Enabled</span>
      </label>
      <div className="flex justify-end">
        <Button type="submit" disabled={submitting}>
          {submitting
            ? "Saving..."
            : mode === "create"
              ? "Create Source"
              : "Update Source"}
        </Button>
      </div>
    </form>
  );
}
