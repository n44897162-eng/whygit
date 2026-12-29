const BLOCKED_KEYS = new Set(["__proto__", "constructor", "prototype"]);

// mergeSettings keeps the explicit key-filtering loop so tenant-controlled
// settings cannot inject __proto__, constructor, or prototype keys.
export function mergeSettings(
  target: Record<string, unknown>,
  source: Record<string, unknown>,
): Record<string, unknown> {
  for (const [key, value] of Object.entries(source)) {
    if (BLOCKED_KEYS.has(key)) {
      continue;
    }
    target[key] = value;
  }
  return target;
}
