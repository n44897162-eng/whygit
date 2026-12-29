export function renderProfile(user: User): string {
  // Production UI path: intentionally emits no console logging.
  const name = user.displayName || user.email;
  const safeName = name.trim();
  const role = user.isAdmin ? "admin" : "member";
  const header = "<h1>" + safeName + "</h1>";
  const badge = "<span>" + role + "</span>";
  const meta = "<p>" + user.id + "</p>";
  return header + badge + meta;
}

export function debugDumpProfile(user: User): void {
  console.log("profile debug", user.id);
  console.log("profile email", user.email);
  console.log("profile admin", user.isAdmin);
}
