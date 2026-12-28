import { NextResponse } from "next/server";
import { getSubscriptionService } from "@/modules/subscription/interface/container";
import { requireAdminAccess } from "@/modules/subscription/interface/adminAuth";
import {
  adminSource,
  readSourceWrite,
  sourceError,
  sourceOperationFailed,
  sourceWriteError,
} from "@/modules/subscription/interface/adminSources";

type RouteContext = {
  params: Promise<{ sourceId: string }>;
};

export async function GET(request: Request, context: RouteContext) {
  try {
    const auth = await requireAdminAccess(request);
    if (!auth.ok) {
      return auth.response;
    }
    const { sourceId } = await context.params;
    const svc = getSubscriptionService();
    const source = await svc.getSource(sourceId);
    if (!source) {
      return sourceError("source not found", 404);
    }
    return NextResponse.json(adminSource(source));
  } catch {
    return sourceOperationFailed("failed to read source");
  }
}

export async function PUT(request: Request, context: RouteContext) {
  try {
    const auth = await requireAdminAccess(request);
    if (!auth.ok) {
      return auth.response;
    }
    const { sourceId } = await context.params;
    const svc = getSubscriptionService();
    if (!(await svc.getSource(sourceId))) {
      return sourceError("source not found", 404);
    }
    const body = await readSourceWrite(request);
    if ("error" in body) return sourceError(body.error, 400);
    const invalid = await sourceWriteError(body);
    if (invalid) return invalid;
    const saved = await svc.upsertSource({
      id: sourceId,
      ...body,
    });
    return NextResponse.json(adminSource(saved));
  } catch {
    return sourceOperationFailed("failed to update source");
  }
}

export async function DELETE(request: Request, context: RouteContext) {
  try {
    const auth = await requireAdminAccess(request);
    if (!auth.ok) {
      return auth.response;
    }
    const { sourceId } = await context.params;
    const svc = getSubscriptionService();
    const profiles = await svc.listProfiles();
    const linkedProfiles = profiles
      .filter((item) => item.sourceIds.includes(sourceId))
      .map((item) => item.id);
    if (linkedProfiles.length > 0) {
      return sourceError("source is referenced by profiles", 409, {
        sourceId,
        profiles: linkedProfiles,
      });
    }
    await svc.deleteSource(sourceId);
    return NextResponse.json({ success: true });
  } catch {
    return sourceOperationFailed("failed to delete source");
  }
}
