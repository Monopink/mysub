import { NextResponse } from "next/server";
import { requireAdminAccess } from "@/modules/subscription/interface/adminAuth";
import { getSubscriptionService } from "@/modules/subscription/interface/container";

export async function GET(request: Request) {
  const auth = await requireAdminAccess(request);
  if (!auth.ok) return auth.response;
  try {
    const items = await getSubscriptionService().listTargets();
    return NextResponse.json({ items });
  } catch (error) {
    return NextResponse.json({ error: "failed to load targets", details: String(error) }, { status: 502 });
  }
}
