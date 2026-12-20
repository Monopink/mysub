import { NextResponse } from "next/server";
import type { QuanxMitm } from "@/modules/subscription/domain/entities";
import { assertAlias, nowIso } from "@/modules/subscription/domain/rules";
import { requireAdminAccess } from "@/modules/subscription/interface/adminAuth";
import { getSubscriptionService } from "@/modules/subscription/interface/container";

type Context = { params: Promise<{ alias: string }> };

function isSingleLineValue(value: unknown, maxLength: number): value is string {
  return typeof value === "string" && value.length > 0 && value.length <= maxLength &&
    !/[\p{Cc}\u2028\u2029]/u.test(value);
}

function parseQuanxMitm(input: unknown): QuanxMitm | null {
  if (typeof input !== "object" || input === null) return null;
  const { passphrase, p12 } = input as { passphrase?: unknown; p12?: unknown };
  if (!isSingleLineValue(passphrase, 4096) || !isSingleLineValue(p12, 128 * 1024)) return null;
  return { passphrase, p12 };
}

function json(body: object, status = 200) {
  return NextResponse.json(body, {
    status,
    headers: { "Cache-Control": "private, no-store", "Referrer-Policy": "no-referrer" },
  });
}

async function handle(request: Request, context: Context) {
  const auth = await requireAdminAccess(request);
  if (!auth.ok) return auth.response;
  const { alias } = await context.params;
  try {
    assertAlias(alias);
  } catch {
    return json({ error: "Alias not found" }, 404);
  }

  try {
    const service = getSubscriptionService();
    const record = await service.getAlias(alias);
    if (!record) return json({ error: "Alias not found" }, 404);
    const current = record.quanxMitm;
    if (request.method === "GET") return json({ updatedAt: current?.updatedAt ?? null });
    if (request.method === "DELETE") {
      if (current) await service.writeAliasMitm(record, undefined);
      return json({ updatedAt: null });
    }

    if (request.headers.get("content-type")?.split(";")[0] !== "application/json") {
      return json({ error: "Expected a JSON request" }, 415);
    }
    const body: unknown = await request.json().catch(() => null);
    const mitm = parseQuanxMitm(body);
    if (!mitm) {
      return json({ error: "Enter a single-line passphrase and p12 within the field limits." }, 400);
    }
    const updatedAt = nowIso();
    await service.writeAliasMitm(record, { ...mitm, updatedAt });
    return json({ updatedAt });
  } catch {
    console.error("[quanx-mitm] storage operation failed", request.method);
    return json({ error: "Quantumult X configuration storage is unavailable." }, 500);
  }
}

export { handle as GET, handle as PUT, handle as DELETE };
