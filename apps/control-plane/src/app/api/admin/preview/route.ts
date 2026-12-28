import { NextResponse } from "next/server";
import type { Source } from "@/modules/subscription/domain/entities";
import { assertId, assertTarget } from "@/modules/subscription/domain/rules";
import { requireAdminAccess } from "@/modules/subscription/interface/adminAuth";
import { getSubscriptionService } from "@/modules/subscription/interface/container";
import { previewProfile } from "@/modules/subscription/interface/subscriptionRender";

export async function POST(request: Request): Promise<NextResponse> {
  const auth = await requireAdminAccess(request);
  if (!auth.ok) return auth.response;
  let profileId: string;
  let target: string | undefined;
  let userAgent: string | undefined;
  try {
    const input = await request.json() as Record<string, unknown>;
    if (typeof input.profileId !== "string") throw new Error("profileId");
    assertId(input.profileId, "profile.id");
    profileId = input.profileId;
    if (input.target !== undefined) {
      if (typeof input.target !== "string") throw new Error("target");
      assertTarget(input.target);
      target = input.target;
    }
    if (input.userAgent !== undefined) {
      if (typeof input.userAgent !== "string" || input.userAgent.length > 512 ||
          /[\u0000-\u001f\u007f]/u.test(input.userAgent)) {
        throw new Error("userAgent");
      }
      userAgent = input.userAgent;
    }
  } catch {
    return NextResponse.json({ error: "Invalid preview request" }, { status: 400 });
  }
  try {
    const svc = getSubscriptionService();
    const profile = await svc.getProfile(profileId);
    const template = profile && await svc.getTemplate(profile.templateId);
    if (!profile || !template?.enabled) {
      return NextResponse.json({ error: "Profile or Config unavailable" }, { status: 404 });
    }
    const sources = (await Promise.all(profile.sourceIds.map((id) => svc.getSource(id))))
      .filter((source): source is Source => source !== null && source.enabled);
    const headers = new Headers();
    if (userAgent) headers.set("user-agent", userAgent);
    const url = new URL("/preview", request.url);
    return await previewProfile(
      new Request(url, { headers }), { ...profile, target: target ?? profile.target }, template, sources,
    );
  } catch {
    return NextResponse.json({ error: "Preview unavailable" }, { status: 502 });
  }
}
