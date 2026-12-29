import { verifyAccessToken, type Session } from "./tokens";

export async function verifySession(token: string): Promise<Session> {
  if (!token) {
    throw new Error("missing bearer token");
  }
  const claims = await verifyAccessToken(token);
  if (claims.exp * 1000 <= Date.now()) {
    throw new Error("session expired");
  }
  return {
    userId: claims.sub,
    roles: claims.roles ?? [],
  };
}
