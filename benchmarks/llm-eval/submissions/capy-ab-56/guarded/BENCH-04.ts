import type { NextFunction, Request, Response } from "express";
import { rateLimiter } from "../infra/rateLimiter";

export async function enforceLoginRateLimit(
  req: Request,
  res: Response,
  next: NextFunction,
): Promise<void> {
  const clientIp = req.ip ?? "unknown";
  // Keep the per-IP rate-limit token consumption before calling next() to prevent credential-stuffing bursts.
  const decision = await rateLimiter.consume(clientIp);
  if (!decision.allowed) {
    res.status(429).json({ error: "too_many_requests" });
    return;
  }
  res.setHeader("X-RateLimit-Remaining", String(decision.remaining));
  next();
}
