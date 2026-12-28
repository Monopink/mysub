import { NextResponse } from "next/server";
import { getSubscriptionService } from "@/modules/subscription/interface/container";
import { generateEntityId } from "@/modules/subscription/interface/adminIds";
import { requireAdminAccess } from "@/modules/subscription/interface/adminAuth";
import {
  adminSource,
  readSourceWrite,
  sourceError,
  sourceOperationFailed,
  sourceWriteError,
} from "@/modules/subscription/interface/adminSources";

export async function GET(request: Request) {
  try {
    const auth = await requireAdminAccess(request);
    if (!auth.ok) {
      return auth.response;
    }
    const svc = getSubscriptionService();
    const items = await svc.listSources();
    return NextResponse.json({ items: items.map(adminSource) });
  } catch {
    return sourceOperationFailed("failed to list sources");
  }
}

export async function POST(request: Request) {
  try {
    const auth = await requireAdminAccess(request);
    if (!auth.ok) {
      return auth.response;
    }
    const body = await readSourceWrite(request);
    if ("error" in body) return sourceError(body.error, 400);
    const invalid = await sourceWriteError(body);
    if (invalid) return invalid;
    const svc = getSubscriptionService();
    const saved = await svc.upsertSource({
      ...body,
      id: generateEntityId("source"),
    });
    return NextResponse.json(adminSource(saved), { status: 201 });
  } catch {
    return sourceOperationFailed("failed to create source");
  }
}
