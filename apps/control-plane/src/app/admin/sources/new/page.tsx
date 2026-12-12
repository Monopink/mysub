"use client";

import { useState } from "react";
import { toast } from "sonner";
import { useRouter } from "next/navigation";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { createSource, formatApiError } from "@/app/admin/_lib/api";
import { LinkButton, PageTitle } from "@/app/admin/_components/common";
import {
  SourceForm,
  type SourceFormValue,
} from "@/app/admin/sources/_components/source-form";

export default function NewSourcePage() {
  const router = useRouter();
  const [submitting, setSubmitting] = useState(false);

  async function handleSubmit(value: SourceFormValue) {
    try {
      setSubmitting(true);
      await createSource({
        name: value.name.trim(),
        url: value.url.trim(),
        enabled: value.enabled,
        tags: value.tagsCsv
          .split(",")
          .map((item) => item.trim())
          .filter(Boolean),
      });
      toast.success("Source created");
      router.replace("/admin/sources");
    } catch (err) {
      toast.error("Failed to create source", {
        description: formatApiError(err),
        duration: Infinity,
      });
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <div className="space-y-4">
      <PageTitle title="New Source" />
      <Card>
        <CardHeader className="flex flex-row items-center justify-between">
          <CardTitle>Create Source</CardTitle>
          <LinkButton href="/admin/sources" variant="outline">
            Back
          </LinkButton>
        </CardHeader>
        <CardContent>
          <SourceForm mode="create" submitting={submitting} onSubmit={handleSubmit} />
        </CardContent>
      </Card>
    </div>
  );
}
