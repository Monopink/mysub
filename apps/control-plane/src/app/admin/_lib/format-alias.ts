export function formatAlias(alias: string, description?: string | null): string {
  const label = description?.trim();
  return label ? `${alias} (${label})` : alias;
}
