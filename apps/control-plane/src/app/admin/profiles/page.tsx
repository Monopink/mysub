"use client";

import { Fragment, useEffect, useMemo, useRef, useState } from "react";
import { toast } from "sonner";
import type { AliasMapping, Profile, Template } from "@/modules/subscription/domain/entities";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { SortableTH, TD, TBody, THead, TR, Table } from "@/components/ui/table";
import {
  formatApiError,
  listAliases,
  listProfiles,
  listTemplates,
  removeProfile,
} from "@/app/admin/_lib/api";
import { formatAlias } from "@/app/admin/_lib/format-alias";
import { ProfilePreview } from "./_components/profile-preview";
import { RowActionItem, RowActions } from "@/app/admin/_components/row-actions";
import {
  InlineError,
  LinkButton,
  PageTitle,
} from "@/app/admin/_components/common";
import { nextTableSort, sortTableRows, type TableSortState } from "@/app/admin/_lib/table-sort";

type ProfileSortKey = "name" | "target" | "config" | "sources" | "enabled" | "updatedAt";

function templateNameById(templates: Template[], templateId: string): string {
  const found = templates.find((item) => item.id === templateId);
  return found ? found.name : templateId;
}

export default function ProfilesPage() {
  const [items, setItems] = useState<Profile[]>([]);
  const [sort, setSort] = useState<TableSortState<ProfileSortKey>>({
    key: "name",
    direction: "asc",
  });
  const [templates, setTemplates] = useState<Template[]>([]);
  const [aliases, setAliases] = useState<AliasMapping[]>([]);
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const [deletingId, setDeletingId] = useState("");
  const [previewProfile, setPreviewProfile] = useState<Profile | null>(null);
  const previewTrigger = useRef<HTMLButtonElement | null>(null);
  const sortedItems = useMemo(
    () =>
      sortTableRows(items, sort.direction, (item) => {
        switch (sort.key) {
          case "config":
            return templateNameById(templates, item.templateId);
          case "sources":
            return item.sourceIds.length;
          default:
            return item[sort.key];
        }
      }),
    [items, sort, templates]
  );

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
                  <SortableTH direction={sort.key === "name" ? sort.direction : null} onSort={() => setSort((current) => nextTableSort(current, "name"))}>Name</SortableTH>
                  <SortableTH direction={sort.key === "target" ? sort.direction : null} onSort={() => setSort((current) => nextTableSort(current, "target"))}>Target</SortableTH>
                  <SortableTH direction={sort.key === "config" ? sort.direction : null} onSort={() => setSort((current) => nextTableSort(current, "config"))}>Config</SortableTH>
                  <SortableTH direction={sort.key === "sources" ? sort.direction : null} onSort={() => setSort((current) => nextTableSort(current, "sources"))}>Sources</SortableTH>
                  <SortableTH direction={sort.key === "enabled" ? sort.direction : null} onSort={() => setSort((current) => nextTableSort(current, "enabled"))}>Enabled</SortableTH>
                  <SortableTH direction={sort.key === "updatedAt" ? sort.direction : null} onSort={() => setSort((current) => nextTableSort(current, "updatedAt"))}>Updated At</SortableTH>
                  <th className="px-3 py-2 text-right text-xs font-semibold text-[var(--muted-foreground)]">Actions</th>
                </TR>
              </THead>
              <TBody>
                {sortedItems.map((item) => {
                  const profileAliases = aliasesByProfileId.get(item.id);

                  return (
                    <Fragment key={item.id}>
                      <TR className={profileAliases ? "border-b-0" : undefined}>
                        <TD>
                          <LinkButton
                            href={`/admin/profiles/${encodeURIComponent(item.id)}/edit`}
                            variant="ghost"
                            className="h-auto px-0 py-0 font-medium"
                          >
                            {item.name}
                          </LinkButton>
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
                            <Button variant="outline" onClick={(event) => { previewTrigger.current = event.currentTarget; setPreviewProfile(item); }}>
                              Preview
                            </Button>
                            <RowActions>
                              <RowActionItem href={`/admin/profiles/new?from=${encodeURIComponent(item.id)}`}>
                                Duplicate
                              </RowActionItem>
                              <RowActionItem
                                destructive
                                onSelect={() => void onDelete(item.id)}
                                disabled={deletingId === item.id}
                              >
                                Delete
                              </RowActionItem>
                            </RowActions>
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
      <ProfilePreview
        profile={previewProfile}
        open={previewProfile !== null}
        onClose={() => setPreviewProfile(null)}
        returnFocus={previewTrigger}
      />
    </div>
  );
}
