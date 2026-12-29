export type WebhookPayload = Record<string, unknown>;

export function handleWebhook(payload: string): WebhookPayload {
  return JSON.parse(payload) as WebhookPayload;
}
