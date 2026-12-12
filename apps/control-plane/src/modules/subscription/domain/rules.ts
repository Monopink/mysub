const ALIAS_REGEX = /^[a-z0-9-_]+$/;

export function assertAlias(alias: string): void {
  if (!alias) {
    throw new Error("alias is required");
  }
  if (!ALIAS_REGEX.test(alias)) {
    throw new Error("alias must match [a-z0-9-_]");
  }
}

export function assertId(id: string, fieldName: string): void {
  if (!id || !id.trim()) {
    throw new Error(`${fieldName} is required`);
  }
}

export function assertTarget(target: string): void {
  if (typeof target !== "string" || !/^[a-z][a-z0-9]*$/.test(target)) {
    throw new Error("target must be a converter target identifier");
  }
}

export function nowIso(): string {
  return new Date().toISOString();
}

export function dateOnlyIso(): string {
  return new Date().toISOString().slice(0, 10);
}
