"use client";

import { useState } from "react";
import { toast } from "sonner";
import { useRouter } from "next/navigation";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { createTemplate, formatApiError } from "@/app/admin/_lib/api";
import { LinkButton, PageTitle } from "@/app/admin/_components/common";
import {
  TemplateForm,
  type TemplateFormValue,
} from "@/app/admin/configs/_components/template-form";

export default function NewTemplatePage() {
  const router = useRouter();
  const [submitting, setSubmitting] = useState(false);

  async function handleSubmit(value: TemplateFormValue) {
    try {
      setSubmitting(true);
      await createTemplate({
        name: value.name.trim(),
        ref: value.ref.trim(),
        enabled: value.enabled,
      });
      toast.success("Config created");
      router.replace("/admin/configs");
    } catch (err) {
      toast.error("Failed to create config", {
        description: formatApiError(err),
        duration: Infinity,
      });
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <div className="space-y-4">
      <PageTitle title="New Config" />
      <Card>
        <CardHeader className="flex flex-row items-center justify-between">
          <CardTitle>Create Config</CardTitle>
          <LinkButton href="/admin/configs" variant="outline">
            Back
          </LinkButton>
        </CardHeader>
        <CardContent>
          <TemplateForm mode="create" submitting={submitting} onSubmit={handleSubmit} />
        </CardContent>
      </Card>
    </div>
  );
}
