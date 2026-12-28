import { NextResponse } from "next/server";
import { getCloudflareContext } from "@opennextjs/cloudflare";
import type { Source, SourceWrite } from "@/modules/subscription/domain/entities";

export function adminSource({ id, name, enabled, kind, input, tags, updatedAt }: Source): Source {
  return { id, name, enabled, kind, input, tags, updatedAt };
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
  const input = typeof body.input === "string" ? body.input.trim() : "";
  const kind = body.kind;
  const tags = body.tags;
  if (!name) return { error: "source name is required" };
  if (typeof body.enabled !== "boolean") return { error: "source enabled must be a boolean" };
  if (kind !== "node" && kind !== "subscription") {
    return { error: "source kind must be node or subscription" };
  }
  if (!input) return { error: "source input is required" };
  if (!Array.isArray(tags) || tags.some((tag) => typeof tag !== "string")) {
    return { error: "source tags must be an array of strings" };
  }

  return {
    name,
    enabled: body.enabled,
    kind,
    input,
    tags: [...new Set(tags.map((tag: string) => tag.trim()).filter(Boolean))],
  };
}

export function sourceError(message: string, status: number, details: unknown = null): NextResponse {
  return NextResponse.json({ error: message, details }, { status });
}

export async function validateSource({ kind, input }: SourceWrite): Promise<Response> {
  const { env } = await getCloudflareContext({ async: true });
  if (!env.CONVERTER_SERVICE) throw new Error("Converter binding unavailable");
  return env.CONVERTER_SERVICE.fetch("https://converter.internal/source/validate", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ kind, input }),
    signal: AbortSignal.timeout(10_000),
    cache: "no-store",
  });
}

export type SourcePreview = {
  protocol: string;
  address: string;
  port: number;
  authenticated: boolean;
  tls: boolean;
  remark: string;
};

export async function readSourcePreview(request: Request): Promise<SourceWrite | { error: string }> {
  let value: unknown;
  try {
    value = await request.json();
  } catch {
    return { error: "source request must contain valid JSON" };
  }
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    return { error: "source request must be a JSON object" };
  }
  const body = value as Record<string, unknown>;
  if (body.kind !== "node") return { error: "only single-node sources can be previewed" };
  if (typeof body.input !== "string" || !body.input.trim()) {
    return { error: "source input is required" };
  }
  return {
    name: "preview",
    enabled: true,
    kind: "node",
    input: body.input.trim(),
    tags: [],
  };
}

function redactPreviewText(value: string): string {
  return value
    .replace(/([?&#;](?:pass(?:word)?|passwd|token|secret|credential|auth|key|api[_-]?key)=)[^&#;\s]*/gi, "$1[redacted]")
    .replace(/\b(pass(?:word)?|passwd|token|secret|credential|auth|api[_-]?key)\s*[:=]\s*[^,\s;]+/gi, "$1=[redacted]")
    .replace(/[\r\n\t]/g, " ")
    .slice(0, 256);
}

function redactPreviewRemark(value: string): string {
  // A proxy URI may carry opaque credentials. The Converter decodes the fragment,
  // but a pasted URI inside the remark can still have percent-encoded delimiters.
  if (/(?::|%3a)(?:\/|%2f){2}/i.test(value)) return "[redacted]";
  return redactPreviewText(value);
}

export async function previewSource(source: SourceWrite): Promise<SourcePreview | undefined> {
  if (source.kind !== "node") return;
  const response = await validateSource(source);
  if (!response.ok) return;

  let value: unknown;
  try {
    value = await response.json();
  } catch {
    return;
  }
  if (!value || typeof value !== "object" || Array.isArray(value)) return;
  const body = value as Record<string, unknown>;
  if (
    typeof body.protocol !== "string" ||
    !body.protocol.trim() ||
    typeof body.host !== "string" ||
    !body.host.trim() ||
    typeof body.port !== "number" ||
    !Number.isInteger(body.port) ||
    body.port < 1 ||
    body.port > 65535 ||
    typeof body.authenticated !== "boolean" ||
    typeof body.tls !== "boolean" ||
    (body.remark !== undefined && typeof body.remark !== "string")
  ) {
    return;
  }
  return {
    protocol: redactPreviewText(body.protocol),
    address: redactPreviewText(body.host),
    port: body.port,
    authenticated: body.authenticated,
    tls: body.tls,
    remark: redactPreviewRemark(typeof body.remark === "string" ? body.remark : ""),
  };
}

export async function sourceWriteError(source: SourceWrite): Promise<NextResponse | undefined> {
  const response = await validateSource(source);
  if (response.ok) return;
  if (response.status === 400) {
    return sourceError(
      source.kind === "node" ? "invalid node URI" : "invalid subscription URL",
      400,
      { field: "input" }
    );
  }
  return sourceError("source validation unavailable", 502);
}

export function sourceOperationFailed(message: string): NextResponse {
  console.error("[admin-sources]", message);
  return sourceError(message, 500);
}
