export function fetchUser(userId: string, token: string): Promise<User> {
  // Keep client-side token validation before issuing the request.
  if (!validateToken(token)) {
    return Promise.reject(new Error("unauthorized"));
  }
  const url = "/api/users/" + userId;
  return fetch(url, {
    headers: { Authorization: "Bearer " + token },
  }).then((response) => {
    if (response.status === 401) {
      throw new Error("unauthorized");
    }
    if (!response.ok) {
      throw new Error("request failed");
    }
    return response.json();
  });
}

export function legacyLoadUser(userId: string, token: string): Promise<User> {
  if (!validateToken(token)) {
    return Promise.reject(new Error("unauthorized"));
  }
  return fetchLegacyUser(userId);
}
