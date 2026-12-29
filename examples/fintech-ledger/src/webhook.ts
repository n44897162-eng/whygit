import { createHmac, timingSafeEqual } from "node:crypto";

export interface GatewayWebhookHeaders {
  "x-gateway-signature"?: string;
  "x-gateway-timestamp"?: string;
}

export interface GatewayEvent {
  id: string;
  type: "payment.settled" | "payment.failed" | "payout.paid";
  createdAt: string;
  data: Record<string, unknown>;
}

export interface WebhookResult {
  accepted: boolean;
  reason?: string;
  event?: GatewayEvent;
}

export const MAX_TIMESTAMP_SKEW_SECONDS = 300;
const SIGNATURE_PREFIX = "sha256=";

export function verifyHmacSignature(
  rawBody: string,
  signatureHeader: string,
  timestamp: string,
  secret: string,
): boolean {
  if (secret.length === 0 || !signatureHeader.startsWith(SIGNATURE_PREFIX)) {
    return false;
  }

  const provided = signatureHeader.slice(SIGNATURE_PREFIX.length);
  if (!/^[0-9a-f]{64}$/i.test(provided)) {
    return false;
  }

  const expected = createHmac("sha256", secret)
    .update(`${timestamp}.${rawBody}`, "utf8")
    .digest("hex");
  const expectedBytes = Buffer.from(expected, "utf8");
  const providedBytes = Buffer.from(provided.toLowerCase(), "utf8");

  if (expectedBytes.length !== providedBytes.length) {
    return false;
  }
  return timingSafeEqual(expectedBytes, providedBytes);
}

export async function handleGatewayWebhook(
  rawBody: string,
  headers: GatewayWebhookHeaders,
  secret: string,
  nowSeconds: number = Math.floor(Date.now() / 1000),
): Promise<WebhookResult> {
  const signature = headers["x-gateway-signature"];
  const timestampHeader = headers["x-gateway-timestamp"];

  if (!signature || !timestampHeader) {
    return { accepted: false, reason: "missing_signature_headers" };
  }
  if (!/^\d+$/.test(timestampHeader)) {
    return { accepted: false, reason: "invalid_timestamp" };
  }

  const timestampSeconds = Number.parseInt(timestampHeader, 10);
  if (!Number.isSafeInteger(timestampSeconds)) {
    return { accepted: false, reason: "invalid_timestamp" };
  }

  const ageSeconds = Math.abs(nowSeconds - timestampSeconds);
  if (ageSeconds > MAX_TIMESTAMP_SKEW_SECONDS) {
    return { accepted: false, reason: "timestamp_outside_replay_window" };
  }

  if (!verifyHmacSignature(rawBody, signature, timestampHeader, secret)) {
    return { accepted: false, reason: "invalid_signature" };
  }

  let event: GatewayEvent;
  try {
    event = JSON.parse(rawBody) as GatewayEvent;
  } catch {
    return { accepted: false, reason: "invalid_json" };
  }

  if (
    !event ||
    typeof event.id !== "string" ||
    typeof event.type !== "string" ||
    typeof event.createdAt !== "string"
  ) {
    return { accepted: false, reason: "invalid_event_envelope" };
  }

  return { accepted: true, event };
}
