import { NextResponse } from "next/server";
import type { Source, SourceWrite } from "@/modules/subscription/domain/entities";

export function adminSource({ id, name, enabled, url, updatedAt }: Source): Source {
  return { id, name, enabled, url, updatedAt };
}

export async function readSourceWrite(request: Request): Promise<SourceWrite | { error: string }> {
  let value: unknown;
  try {
    value = await request.json();
  } catch (error) {
    if (error instanceof SyntaxError) return { error: "source request must contain valid JSON" };
    throw error;
  }

  if (!value || typeof value !== "object" || Array.isArray(value)) {
    return { error: "source request must be a JSON object" };
  }

  const body = value as Record<string, unknown>;
  const name = typeof body.name === "string" ? body.name.trim() : "";
  const url = typeof body.url === "string" ? body.url.trim() : "";
  if (!name) return { error: "source name is required" };
  if (typeof body.enabled !== "boolean") return { error: "source enabled must be a boolean" };
  if (!url) return { error: "source URL is required" };

  try {
    new URL(url);
  } catch {
    return { error: "source URL is invalid" };
  }

  return { name, url, enabled: body.enabled };
}

export function sourceError(message: string, status: number, details: unknown = null): NextResponse {
  return NextResponse.json({ error: message, details }, { status });
}

export function sourceOperationFailed(message: string): NextResponse {
  console.error("[admin-sources]", message);
  return sourceError(message, 500);
}
