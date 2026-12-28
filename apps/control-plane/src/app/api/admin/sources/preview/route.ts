import { NextResponse } from "next/server";
import { requireAdminAccess } from "@/modules/subscription/interface/adminAuth";
import {
  previewSource,
  readSourcePreview,
  sourceError,
  sourceOperationFailed,
} from "@/modules/subscription/interface/adminSources";

export async function POST(request: Request) {
  try {
    const auth = await requireAdminAccess(request);
    if (!auth.ok) return auth.response;

    const source = await readSourcePreview(request);
    if ("error" in source) return sourceError(source.error, 400);
    const preview = await previewSource(source);
    if (!preview) return sourceError("source preview unavailable", 422);

    const response = NextResponse.json(preview);
    response.headers.set("cache-control", "no-store");
    return response;
  } catch {
    return sourceOperationFailed("failed to preview source");
  }
}
