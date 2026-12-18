"use client";

import { Fragment, useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import type { AliasMapping, Profile, Template } from "@/modules/subscription/domain/entities";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { TD, TH, TBody, THead, TR, Table } from "@/components/ui/table";
import {
  formatApiError,
  listAliases,
  listProfiles,
  listTemplates,
  removeProfile,
} from "@/app/admin/_lib/api";
import { formatAlias } from "@/app/admin/_lib/format-alias";
import {
  InlineError,
  LinkButton,
  PageTitle,
} from "@/app/admin/_components/common";

function templateNameById(templates: Template[], templateId: string): string {
  const found = templates.find((item) => item.id === templateId);
  return found ? found.name : templateId;
}

export default function ProfilesPage() {
  const [items, setItems] = useState<Profile[]>([]);
  const [templates, setTemplates] = useState<Template[]>([]);
  const [aliases, setAliases] = useState<AliasMapping[]>([]);
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const [deletingId, setDeletingId] = useState("");

  const aliasesByProfileId = useMemo(() => {
    const grouped = new Map<string, AliasMapping[]>();
    for (const alias of aliases) {
      const { profileId } = alias;
      const group = grouped.get(profileId) ?? [];
      group.push(alias);
      grouped.set(profileId, group);
    }
    return grouped;
  }, [aliases]);

  async function refresh() {
    try {
      setLoading(true);
      setError("");
      const [profiles, allTemplates, allAliases] = await Promise.all([
        listProfiles(),
        listTemplates(),
        listAliases(),
      ]);
      setItems(profiles);
      setTemplates(allTemplates);
      setAliases(allAliases);
    } catch (err) {
      setError(formatApiError(err));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    void refresh();
  }, []);

  async function onDelete(id: string) {
    if (!window.confirm(`Delete profile ${id}?`)) {
      return;
    }
    try {
      setDeletingId(id);
      setError("");
      await removeProfile(id);
      toast.success("Profile deleted");
      await refresh();
    } catch (err) {
      toast.error("Failed to delete profile", {
        description: formatApiError(err),
        duration: Infinity,
      });
    } finally {
      setDeletingId("");
    }
  }

  return (
    <div className="space-y-4">
      <PageTitle title="Profiles" />

      <InlineError message={error} />

      <Card>
        <CardHeader className="flex flex-row items-center justify-between">
          <CardTitle>Profile List</CardTitle>
          <LinkButton href="/admin/profiles/new">
            New Profile
          </LinkButton>
        </CardHeader>
        <CardContent>
          {loading ? <p className="text-sm">Loading...</p> : null}
          <div className="overflow-x-auto">
            <Table>
              <THead>
                <TR>
                  <TH>Name</TH>
                  <TH>Target</TH>
                  <TH>Config</TH>
                  <TH>Sources</TH>
                  <TH>Enabled</TH>
                  <TH>Updated At</TH>
                  <TH className="w-px">Actions</TH>
                </TR>
              </THead>
              <TBody>
                {items.map((item) => {
                  const profileAliases = aliasesByProfileId.get(item.id);

                  return (
                    <Fragment key={item.id}>
                      <TR className={profileAliases ? "border-b-0" : undefined}>
                        <TD>
                          <div className="font-medium">{item.name}</div>
                          <div className="text-xs text-[var(--muted-foreground)]">{item.id}</div>
                        </TD>
                        <TD>{item.target}</TD>
                        <TD className="max-w-xs break-all">
                          {templateNameById(templates, item.templateId)}
                        </TD>
                        <TD>{item.sourceIds.length}</TD>
                        <TD>{item.enabled ? "yes" : "no"}</TD>
                        <TD>{new Date(item.updatedAt).toLocaleString()}</TD>
                        <TD>
                          <div className="flex justify-end gap-2 whitespace-nowrap">
                            <LinkButton
                              href={`/admin/profiles/${encodeURIComponent(item.id)}/edit`}
                              variant="outline"
                            >
                              Edit
                            </LinkButton>
                            <LinkButton
                              href={`/admin/profiles/new?from=${encodeURIComponent(item.id)}`}
                              variant="outline"
                            >
                              Duplicate
                            </LinkButton>
                            <Button
                              variant="destructive"
                              onClick={() => onDelete(item.id)}
                              disabled={deletingId === item.id}
                            >
                              Delete
                            </Button>
                          </div>
                        </TD>
                      </TR>
                      {profileAliases && (
                        <TR>
                          <TD colSpan={7} className="pt-0">
                            <div className="flex flex-wrap gap-1">
                              {profileAliases.map(({ alias, description }) => (
                                <Badge key={alias} className="max-w-full [overflow-wrap:anywhere]">
                                  {formatAlias(alias, description)}
                                </Badge>
                              ))}
                            </div>
                          </TD>
                        </TR>
                      )}
                    </Fragment>
                  );
                })}
              </TBody>
            </Table>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
