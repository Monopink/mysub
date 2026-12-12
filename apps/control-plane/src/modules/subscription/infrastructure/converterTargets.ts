import { getCloudflareContext } from "@opennextjs/cloudflare";

export async function listConverterTargets(): Promise<string[]> {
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
  const body = await response.json() as { items?: unknown };
  if (!Array.isArray(body.items) || !body.items.includes("auto") ||
      !body.items.every((item) => typeof item === "string" && /^[a-z][a-z0-9]*$/.test(item))) {
    throw new Error("Converter returned an invalid target list");
  }
  return [...new Set(body.items)] as string[];
}
