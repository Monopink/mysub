import { NextResponse } from "next/server";
import { getSubscriptionService } from "@/modules/subscription/interface/container";
import { requireAdminAccess } from "@/modules/subscription/interface/adminAuth";
import {
  getCacheGeneration,
  getSourceLastSuccessAt,
  invalidateCacheGeneration,
  loadSourceSnapshot,
  readSourceSnapshot,
} from "@/modules/subscription/infrastructure/sourceCache";
import { validateFetchedSubscription } from "@/modules/subscription/interface/subscriptionRender";
import { listSourceHeaderVariants } from "@/modules/subscription/infrastructure/converterTargets";

type CacheScope = "source" | "alias" | "global";

type CacheAction = {
  scope: CacheScope;
  id?: string;
};

function json(body: unknown, status = 200): NextResponse {
  const response = NextResponse.json(body, { status });
  response.headers.set("cache-control", "no-store");
  return response;
}

async function readAction(request: Request): Promise<CacheAction | null> {
  let value: unknown;
  try {
    value = await request.json();
  } catch {
    return null;
  }
  if (!value || typeof value !== "object" || Array.isArray(value)) return null;
  const body = value as Record<string, unknown>;
  if (Object.keys(body).some((key) => key !== "scope" && key !== "id")) return null;
  if (body.scope !== "source" && body.scope !== "alias" && body.scope !== "global") return null;
  if (body.scope === "global") {
    return body.id === undefined ? { scope: "global" } : null;
  }
  if (typeof body.id !== "string" || !body.id.trim()) return null;
  return { scope: body.scope, id: body.id.trim() };
}

export async function GET(request: Request) {
  const auth = await requireAdminAccess(request);
  if (!auth.ok) return auth.response;

  const url = new URL(request.url);
  const scope = url.searchParams.get("scope");
  const id = url.searchParams.get("id");
  if (scope !== "source" || !id?.trim() || url.searchParams.getAll("id").length !== 1) {
    return json({ error: "invalid cache status request" }, 400);
  }
  try {
    const source = await getSubscriptionService().getSource(id.trim());
    if (!source) return json({ error: "source not found" }, 404);
    return json({ lastSuccessAt: await getSourceLastSuccessAt(source.id) });
  } catch {
    return json({ error: "failed to read source cache status" }, 500);
  }
}

export async function POST(request: Request) {
  const auth = await requireAdminAccess(request);
  if (!auth.ok) return auth.response;

  const action = await readAction(request);
  if (!action) return json({ error: "invalid cache action" }, 400);

  const service = getSubscriptionService();
  if (action.scope === "global") {
    try {
      await invalidateCacheGeneration("global");
      return json({ scope: action.scope, outcome: "invalidated" });
    } catch {
      return json({ error: "cache invalidation failed" }, 503);
    }
  }

  if (action.scope === "alias") {
    let alias: Awaited<ReturnType<typeof service.getAlias>>;
    try {
      alias = await service.getAlias(action.id!);
    } catch {
      return json({ error: "failed to read alias" }, 500);
    }
    if (!alias) return json({ error: "alias not found" }, 404);
    try {
      await invalidateCacheGeneration("alias", alias.alias);
      return json({ scope: action.scope, outcome: "invalidated" });
    } catch {
      return json({ error: "cache invalidation failed" }, 503);
    }
  }

  let source: Awaited<ReturnType<typeof service.getSource>>;
  try {
    source = await service.getSource(action.id!);
  } catch {
    return json({ error: "failed to read source" }, 500);
  }
  if (!source) return json({ error: "source not found" }, 404);
  if (source.kind === "node") {
    try {
      await invalidateCacheGeneration("source", source.id);
    } catch {
      return json({ error: "cache invalidation failed" }, 503);
    }
    return json({
      scope: action.scope,
      id: source.id,
      outcome: "invalidated",
      lastSuccessAt: await getSourceLastSuccessAt(source.id),
    });
  }

  try {
    const [globalGeneration, sourceGeneration, variants] = await Promise.all([
      getCacheGeneration("global"),
      getCacheGeneration("source", source.id),
      listSourceHeaderVariants(),
    ]);
    const outcomes = await Promise.all(variants.map(async (headers) => {
      const context = await readSourceSnapshot(source, headers, globalGeneration, sourceGeneration);
      if (!context) return "missing";
      const result = await loadSourceSnapshot(context, validateFetchedSubscription, {
        force: true, requireWrite: true,
      });
      return result.outcome;
    }));
    const refreshedVariants = outcomes.filter((outcome) => outcome === "new").length;
    if (outcomes.includes("auth")) {
      return json({ error: "source refresh failed", outcome: "auth", refreshedVariants: 0 }, 502);
    }
    const failure = outcomes.find((outcome) => outcome !== "new");
    if (failure) {
      return json(
        {
          error: "source refresh failed",
          outcome: failure,
          refreshedVariants,
        },
        502
      );
    }
    return json({
      scope: action.scope,
      id: source.id,
      outcome: "refreshed",
      refreshedVariants,
      lastSuccessAt: await getSourceLastSuccessAt(source.id),
    });
  } catch {
    return json({ error: "source refresh unavailable" }, 503);
  }
}
