"use client";

import { useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import { useForm } from "react-hook-form";
import { z } from "zod";
import { zodResolver } from "@hookform/resolvers/zod";
import type { AliasMapping, Profile, Template } from "@/modules/subscription/domain/entities";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select } from "@/components/ui/select";
import { SortableTH, TD, TH, TBody, THead, TR, Table } from "@/components/ui/table";
import {
  createAlias,
  formatApiError,
  listAliases,
  listProfiles,
  listTemplates,
  removeAlias,
  updateAlias,
} from "@/app/admin/_lib/api";
import { Modal } from "@/app/admin/_components/modal";
import { CacheAction } from "@/app/admin/_components/cache-action";
import { RowActionItem, RowActions } from "@/app/admin/_components/row-actions";
import {
  InlineError,
  LinkButton,
  PageTitle,
} from "@/app/admin/_components/common";
import { nextTableSort, sortTableRows, type TableSortState } from "@/app/admin/_lib/table-sort";

type AliasSortKey = "alias" | "description" | "profile" | "updatedAt";

const schema = z.object({
  alias: z.string().regex(/^[a-z0-9-_]+$/, "alias must match [a-z0-9-_]"),
  profileId: z.string().min(1, "profile is required"),
  description: z.string(),
});

type FormValue = z.infer<typeof schema>;

const EMPTY_FORM: FormValue = {
  alias: "",
  profileId: "",
  description: "",
};

export default function AliasesPage() {
  const [items, setItems] = useState<AliasMapping[]>([]);
  const [sort, setSort] = useState<TableSortState<AliasSortKey>>({
    key: "alias",
    direction: "asc",
  });
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [templates, setTemplates] = useState<Template[]>([]);
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const [deletingAlias, setDeletingAlias] = useState("");
  const [open, setOpen] = useState(false);
  const [confirmClearAll, setConfirmClearAll] = useState(false);
  const [editingAlias, setEditingAlias] = useState<string | null>(null);
  const form = useForm<FormValue>({
    resolver: zodResolver(schema),
    defaultValues: EMPTY_FORM,
  });

  const profileOptions = useMemo(
    () => profiles.map((item) => ({ id: item.id, label: item.name })),
    [profiles]
  );
  const profilesById = useMemo(
    () => new Map(profiles.map((item) => [item.id, item])),
    [profiles]
  );
  const sortedItems = useMemo(
    () =>
      sortTableRows(items, sort.direction, (item) => {
        switch (sort.key) {
          case "description":
            return item.description?.trim() || null;
          case "profile":
            return profilesById.get(item.profileId)?.name ?? item.profileId;
          default:
            return item[sort.key];
        }
      }),
    [items, profilesById, sort]
  );
  const configNamesById = useMemo(
    () => new Map(templates.map((item) => [item.id, item.name])),
    [templates]
  );

  async function refresh() {
    try {
      setLoading(true);
      setError("");
      const [aliases, allProfiles, allTemplates] = await Promise.all([
        listAliases(),
        listProfiles(),
        listTemplates(),
      ]);
      setItems(aliases);
      setProfiles(allProfiles);
      setTemplates(allTemplates);
    } catch (err) {
      setError(formatApiError(err));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    void refresh();
  }, []);

  function openCreate() {
    form.reset({
      ...EMPTY_FORM,
      profileId: profiles[0]?.id ?? "",
    });
    setEditingAlias(null);
    setOpen(true);
    setError("");
  }

  function openEdit(item: AliasMapping) {
    form.reset({
      alias: item.alias,
      profileId: item.profileId,
      description: item.description ?? "",
    });
    setEditingAlias(item.alias);
    setOpen(true);
    setError("");
  }

  async function copyAliasLink(alias: string) {
    const url = new URL(`/${encodeURIComponent(alias)}`, window.location.origin);
    try {
      await navigator.clipboard.writeText(url.href);
      toast.success("Alias link copied");
    } catch {
      toast.error("Failed to copy alias link");
    }
  }

  async function onSubmit(value: FormValue) {
    try {
      setError("");
      if (editingAlias) {
        await updateAlias(editingAlias, {
          profileId: value.profileId.trim(),
          description: value.description.trim(),
        });
      } else {
        await createAlias({
          alias: value.alias.trim(),
          profileId: value.profileId.trim(),
          description: value.description.trim(),
        });
      }
      setOpen(false);
      toast.success(editingAlias ? "Alias saved" : "Alias created");
      await refresh();
    } catch (err) {
      toast.error("Failed to save alias", {
        description: formatApiError(err),
        duration: Infinity,
      });
    }
  }

  async function onDelete(alias: string) {
    if (!window.confirm(`Delete alias ${alias}?`)) {
      return;
    }
    try {
      setDeletingAlias(alias);
      setError("");
      await removeAlias(alias);
      toast.success("Alias deleted");
      await refresh();
    } catch (err) {
      toast.error("Failed to delete alias", {
        description: formatApiError(err),
        duration: Infinity,
      });
    } finally {
      setDeletingAlias("");
    }
  }

  return (
    <div className="space-y-4">
      <PageTitle title="Aliases" />
      <InlineError message={error} />

      <Card>
        <CardHeader className="flex flex-row items-center justify-between">
          <CardTitle>Alias List</CardTitle>
          <div className="flex gap-2">
            <Button
              type="button"
              onClick={openCreate}
              disabled={profiles.length === 0}
            >
              New Alias
            </Button>
            <RowActions label="More alias actions">
              <RowActionItem destructive onSelect={() => setConfirmClearAll(true)}>
                Clear all caches
              </RowActionItem>
            </RowActions>
          </div>
        </CardHeader>
        <CardContent>
          {profiles.length === 0 ? (
            <p className="mb-3 text-sm text-[var(--muted-foreground)]">
              Create at least one profile before creating aliases.
            </p>
          ) : null}
          {loading ? <p className="text-sm">Loading...</p> : null}
          <div className="overflow-x-auto">
            <Table>
              <THead>
                <TR>
                  <SortableTH direction={sort.key === "alias" ? sort.direction : null} onSort={() => setSort((current) => nextTableSort(current, "alias"))}>Alias</SortableTH>
                  <SortableTH direction={sort.key === "description" ? sort.direction : null} onSort={() => setSort((current) => nextTableSort(current, "description"))}>Description</SortableTH>
                  <SortableTH direction={sort.key === "profile" ? sort.direction : null} onSort={() => setSort((current) => nextTableSort(current, "profile"))}>Profile</SortableTH>
                  <SortableTH direction={sort.key === "updatedAt" ? sort.direction : null} onSort={() => setSort((current) => nextTableSort(current, "updatedAt"))}>Updated At</SortableTH>
                  <TH>Actions</TH>
                </TR>
              </THead>
              <TBody>
                {sortedItems.map((item) => {
                  const profile = profilesById.get(item.profileId);

                  return (
                    <TR key={item.alias}>
                      <TD className="max-w-xs [overflow-wrap:anywhere]">{item.alias}</TD>
                      <TD className="max-w-xs [overflow-wrap:anywhere]">{item.description || "—"}</TD>
                      <TD>
                        {profile ? (
                          <LinkButton href={`/admin/profiles/${encodeURIComponent(profile.id)}/edit`} variant="ghost" className="h-auto px-0 py-0 font-medium">{profile.name}</LinkButton>
                        ) : <div className="font-medium">{item.profileId}</div>}
                        {profile ? (
                          <div className="text-xs text-[var(--muted-foreground)]">
                            {configNamesById.get(profile.templateId) ?? profile.templateId}
                            {" · "}
                            {profile.target === "auto" ? "Auto" : profile.target}
                          </div>
                        ) : null}
                      </TD>
                      <TD>{new Date(item.updatedAt).toLocaleString()}</TD>
                      <TD>
                        <div className="flex justify-end gap-2 whitespace-nowrap">
                          <Button
                            variant="outline"
                            className="w-9 px-0"
                            aria-label="Copy alias link"
                            title="Copy alias link"
                            onClick={() => void copyAliasLink(item.alias)}
                          >
                            <svg
                              aria-hidden="true"
                              className="size-4"
                              viewBox="0 0 24 24"
                              fill="none"
                              stroke="currentColor"
                              strokeWidth="2"
                              strokeLinecap="round"
                              strokeLinejoin="round"
                            >
                              <path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71" />
                              <path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71" />
                            </svg>
                          </Button>
                          <Button variant="outline" onClick={() => openEdit(item)}>
                            Edit
                          </Button>
                          <RowActions>
                            <CacheAction scope="alias" id={item.alias} label="Clear cache" menuItem />
                            <RowActionItem href={`/admin/aliases/${encodeURIComponent(item.alias)}/advanced`}>Advanced</RowActionItem>
                            <RowActionItem
                              destructive
                              onSelect={() => void onDelete(item.alias)}
                              disabled={deletingAlias === item.alias}
                            >
                              Delete
                            </RowActionItem>
                          </RowActions>
                        </div>
                      </TD>
                    </TR>
                  );
                })}
              </TBody>
            </Table>
          </div>
        </CardContent>
      </Card>

      <Modal open={confirmClearAll} title="Clear all caches?" onClose={() => setConfirmClearAll(false)}>
        <div className="space-y-4">
          <p className="text-sm">This invalidates cached sources and subscription outputs for all aliases. They will be refreshed on subsequent requests.</p>
          <div className="flex justify-end gap-2">
            <Button variant="outline" onClick={() => setConfirmClearAll(false)}>Cancel</Button>
            <CacheAction scope="global" label="Clear all caches" destructive onComplete={() => setConfirmClearAll(false)} />
          </div>
        </div>
      </Modal>

      <Modal
        open={open}
        title={editingAlias ? `Edit Alias: ${editingAlias}` : "Create Alias"}
        onClose={() => setOpen(false)}
      >
        <form onSubmit={form.handleSubmit(onSubmit)} className="grid gap-3">
          <div>
            <Label htmlFor="alias">Alias</Label>
            <Input
              id="alias"
              {...form.register("alias")}
              disabled={Boolean(editingAlias)}
            />
          </div>
          <div>
            <Label htmlFor="profileId">Profile</Label>
            <Select id="profileId" {...form.register("profileId")}>
              {profileOptions.map((profile) => (
                <option key={profile.id} value={profile.id}>
                  {profile.label}
                </option>
              ))}
            </Select>
          </div>
          <div>
            <Label htmlFor="description">Description</Label>
            <Input id="description" {...form.register("description")} />
          </div>
          <div className="flex justify-end gap-2">
            <Button type="button" variant="outline" onClick={() => setOpen(false)}>
              Cancel
            </Button>
            <Button type="submit">{editingAlias ? "Update" : "Create"}</Button>
          </div>
        </form>
      </Modal>
    </div>
  );
}
