"use client";

import { useEffect, useState } from "react";
import { toast } from "sonner";
import { useParams, useRouter } from "next/navigation";
import type { Template } from "@/modules/subscription/domain/entities";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  formatApiError,
  getTemplate,
  updateTemplate,
} from "@/app/admin/_lib/api";
import {
  InlineError,
  LinkButton,
  PageTitle,
} from "@/app/admin/_components/common";
import {
  TemplateForm,
  type TemplateFormValue,
} from "@/app/admin/configs/_components/template-form";

export default function EditTemplatePage() {
  const router = useRouter();
  const params = useParams<{ templateId: string }>();
  const templateId = params.templateId ?? "";
  const [template, setTemplate] = useState<Template | null>(null);
  const [error, setError] = useState("");
  const [submitting, setSubmitting] = useState(false);

  useEffect(() => {
    if (!templateId) {
      return;
    }
    getTemplate(templateId)
      .then((value) => setTemplate(value))
      .catch((err) => setError(formatApiError(err)));
  }, [templateId]);

  async function handleSubmit(value: TemplateFormValue) {
    if (!templateId) {
      return;
    }
    try {
      setSubmitting(true);
      setError("");
      const updated = await updateTemplate(templateId, {
        name: value.name.trim(),
        ref: value.ref.trim(),
        enabled: value.enabled,
      });
      setTemplate(updated);
      toast.success("Config saved");
      router.replace(`/admin/configs/${encodeURIComponent(updated.id)}/edit`);
    } catch (err) {
      toast.error("Failed to save config", {
        description: formatApiError(err),
        duration: Infinity,
      });
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <div className="space-y-4">
      <PageTitle title="Edit Config" />
      <InlineError message={error} />
      <Card>
        <CardHeader className="flex flex-row items-center justify-between">
          <CardTitle>
            {template ? (
              <>
                {template.name}
                <span className="ml-2 text-xs text-[var(--muted-foreground)]">{template.id}</span>
              </>
            ) : (
              "Loading..."
            )}
          </CardTitle>
          <LinkButton href="/admin/configs" variant="outline">
            Back
          </LinkButton>
        </CardHeader>
        <CardContent>
          {template ? (
            <TemplateForm
              mode="edit"
              initial={template}
              submitting={submitting}
              onSubmit={handleSubmit}
            />
          ) : (
            <p className="text-sm">Loading...</p>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
