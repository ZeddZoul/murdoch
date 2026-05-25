// ─── Auth API ────────────────────────────────────────────────────────

function setSessionCookie(sessionId: string) {
  // Set cookie on the frontend since Next.js rewrites may not forward Set-Cookie
  document.cookie = `murdoch_session=${sessionId}; path=/; max-age=604800; samesite=lax`;
}

export async function registerUser(data: {
  name: string;
  email: string;
  password: string;
}): Promise<{ id: string; name: string; email: string }> {
  const res = await fetch("/api/auth/register", {
    method: "POST",
    credentials: "include",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(data),
  });

  if (!res.ok) {
    const err = await res.json().catch(() => ({ error: "Registration failed" }));
    throw new Error(err.error || "Registration failed");
  }

  const body = await res.json();
  if (body.session_id) setSessionCookie(body.session_id);
  return body;
}

export async function loginWithEmail(data: {
  email: string;
  password: string;
}): Promise<{ id: string; name: string }> {
  const res = await fetch("/api/auth/login/email", {
    method: "POST",
    credentials: "include",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(data),
  });

  if (!res.ok) {
    const err = await res.json().catch(() => ({ error: "Login failed" }));
    throw new Error(err.error || "Login failed");
  }

  const body = await res.json();
  if (body.session_id) setSessionCookie(body.session_id);
  return body;
}

export function getGoogleAuthUrl(): string {
  return "/api/auth/google/login";
}

export function getConnectDiscordUrl(): string {
  return "/api/auth/connect/discord";
}

export function getConnectRedditUrl(): string {
  return "/api/auth/reddit/login";
}
