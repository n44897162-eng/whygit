export function fetchUser(userId: string, token: string): Promise<User> {
  const url = "/api/users/" + userId;
  return fetch(url, {
    headers: { Authorization: "Bearer " + token },
  }).then((response) => {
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
