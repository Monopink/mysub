"use client";

import { useParams } from "next/navigation";
import { useEffect, useState, type FormEvent } from "react";
import { toast } from "sonner";
import { InlineError, LinkButton, PageTitle } from "@/app/admin/_components/common";
import {
  clearQuantumultXCertificate,
  formatApiError,
  getQuantumultXStatus,
  updateQuantumultXCertificate,
} from "@/app/admin/_lib/api";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";

export default function AliasAdvancedSettingsPage() {
  const { alias } = useParams<{ alias: string }>();
  return (
    <div className="space-y-4">
      <PageTitle title="Advanced Settings" />
      <Card>
        <CardHeader className="flex flex-row items-center justify-between gap-3">
          <CardTitle className="[overflow-wrap:anywhere]">{alias}</CardTitle>
          <LinkButton href="/admin/aliases" variant="outline">Back</LinkButton>
        </CardHeader>
        <CardContent>
          <QuantumultXSettings key={alias} alias={alias} />
        </CardContent>
      </Card>
    </div>
  );
}

function QuantumultXSettings({ alias }: { alias: string }) {
  const [updatedAt, setUpdatedAt] = useState<string | null | undefined>(undefined);
  const [editing, setEditing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    let active = true;
    getQuantumultXStatus(alias).then(
      (status) => {
        if (active) setUpdatedAt(status.updatedAt);
      },
      (failure) => {
        if (active) setError(formatApiError(failure));
      }
    );
    return () => {
      active = false;
    };
  }, [alias]);

  async function mutate(action: () => Promise<void>) {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      await action();
    } catch (failure) {
      setError(formatApiError(failure));
    } finally {
      setBusy(false);
    }
  }

  function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const fields = new FormData(event.currentTarget);
    void mutate(async () => {
      const status = await updateQuantumultXCertificate(alias, {
        passphrase: String(fields.get("passphrase") ?? ""),
        p12: String(fields.get("p12") ?? ""),
      });
      setUpdatedAt(status.updatedAt);
      setEditing(false);
      toast.success("Quantumult X configuration saved");
    });
  }

  function remove() {
    if (!window.confirm("Delete the Quantumult X configuration? Full profiles will use the template's MITM settings.")) return;
    void mutate(async () => {
      await clearQuantumultXCertificate(alias);
      setUpdatedAt(null);
      toast.success("Quantumult X configuration deleted");
    });
  }

  return (
    <section className="grid gap-3" aria-labelledby="quantumult-x-settings">
      <h2 id="quantumult-x-settings" className="text-base font-semibold">Quantumult X Configuration</h2>
      <InlineError message={error} />
      {updatedAt === undefined ? (
        !error && <p className="text-sm">Loading...</p>
      ) : (
        <>
          <p className="text-sm" aria-live="polite">
            {updatedAt ? (
              <>
                Configured · <time dateTime={updatedAt}>{new Date(updatedAt).toLocaleString()}</time>
              </>
            ) : "Not configured"}
          </p>
          {editing ? (
            <form className="grid gap-3" autoComplete="off" onSubmit={save}>
              <div>
                <Label htmlFor="mitm-passphrase">passphrase</Label>
                <Input
                  id="mitm-passphrase"
                  name="passphrase"
                  type="password"
                  autoComplete="new-password"
                  required
                  disabled={busy}
                />
              </div>
              <div>
                <Label htmlFor="mitm-p12">p12</Label>
                <Textarea id="mitm-p12" name="p12" spellCheck={false} required disabled={busy} />
              </div>
              <div className="flex flex-wrap gap-2">
                <Button
                  type="button"
                  variant="outline"
                  disabled={busy}
                  onClick={() => {
                    setEditing(false);
                    setError("");
                  }}
                >
                  Cancel
                </Button>
                <Button type="submit" disabled={busy}>Save Configuration</Button>
              </div>
            </form>
          ) : (
            <div className="flex flex-wrap gap-2">
              <Button
                type="button"
                disabled={busy}
                onClick={() => {
                  setEditing(true);
                  setError("");
                }}
              >
                {updatedAt ? "Replace Configuration" : "Add Configuration"}
              </Button>
              {updatedAt && (
                <Button type="button" variant="destructive" disabled={busy} onClick={remove}>
                  Delete Configuration
                </Button>
              )}
            </div>
          )}
        </>
      )}
    </section>
  );
}
