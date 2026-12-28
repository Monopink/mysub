import { getCloudflareContext } from "@opennextjs/cloudflare";

async function loadConverterTargets() {
  const { env } = await getCloudflareContext({ async: true });
  if (!env.CONVERTER_SERVICE) {
    throw new Error("Cloudflare service binding `CONVERTER_SERVICE` is required");
  }
  const response = await env.CONVERTER_SERVICE.fetch("https://converter.internal/targets", {
    method: "GET",
    signal: AbortSignal.timeout(10_000),
    cache: "no-store",
  });
  if (!response.ok) {
    throw new Error(`Cannot load converter targets: ${response.status}`);
  }
  const body = await response.json() as { items?: unknown; sourceUserAgents?: unknown };
  if (!Array.isArray(body.items) || !body.items.includes("auto") ||
      !body.items.every((item) => typeof item === "string" && /^[a-z][a-z0-9]*$/.test(item))) {
    throw new Error("Converter returned an invalid target list");
  }
  return { items: [...new Set(body.items)] as string[], sourceUserAgents: body.sourceUserAgents };
}

export async function listConverterTargets(): Promise<string[]> {
  return (await loadConverterTargets()).items;
}

function safeUserAgent(value: unknown): string | undefined {
  if (typeof value !== "string" || /[^\x20-\x7e]/.test(value)) return undefined;
  return value.trim() || undefined;
}

export function resolveSourceUserAgent({ target, sourceUserAgent }: {
  target: string;
  sourceUserAgent: string;
}): string {
  const targetKey = `SUB_SOURCE_UA_TARGET_${target.toUpperCase().replace(/[^A-Z0-9]/g, "_")}`;
  return safeUserAgent(process.env[targetKey]) ??
    safeUserAgent(process.env.SUB_SOURCE_UA_DEFAULT) ?? sourceUserAgent;
}

export async function listSourceHeaderVariants(): Promise<Headers[]> {
  const { items, sourceUserAgents } = await loadConverterTargets();
  if (!sourceUserAgents || typeof sourceUserAgents !== "object" || Array.isArray(sourceUserAgents)) {
    throw new Error("Converter source User-Agents unavailable");
  }
  const defaults = sourceUserAgents as Record<string, unknown>;
  const variants = new Set<string>();
  for (const target of items) {
    if (target === "auto") continue;
    const sourceUserAgent = safeUserAgent(defaults[target]);
    if (!sourceUserAgent) throw new Error("Converter source User-Agent unavailable");
    variants.add(resolveSourceUserAgent({ target, sourceUserAgent }));
  }
  if (!variants.size) throw new Error("Converter source User-Agents unavailable");
  return Array.from(variants, (ua) => new Headers({ "user-agent": ua }));
}
