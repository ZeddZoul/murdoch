const API_BASE = "";

export class ApiError extends Error {
  status: number;
  data: unknown;

  constructor(message: string, status: number, data?: unknown) {
    super(message);
    this.name = "ApiError";
    this.status = status;
    this.data = data;
  }
}

async function request<T>(endpoint: string, options: RequestInit = {}): Promise<T> {
  const url = `${API_BASE}${endpoint}`;
  const config: RequestInit = {
    credentials: "include",
    headers: {
      "Content-Type": "application/json",
      ...options.headers,
    },
    ...options,
  };

  const response = await fetch(url, config);

  if (response.status === 401) {
    if (typeof window !== "undefined") {
      window.location.href = "/auth/login";
    }
    throw new ApiError("Unauthorized", 401);
  }

  if (!response.ok) {
    let errorData;
    try {
      errorData = await response.json();
    } catch {
      errorData = { error: response.statusText };
    }
    throw new ApiError(
      (errorData as { error?: string })?.error || "Request failed",
      response.status,
      errorData
    );
  }

  if (response.status === 204) return null as T;

  const contentType = response.headers.get("content-type");
  if (contentType?.includes("application/json")) {
    return response.json();
  }

  return (await response.text()) as T;
}

export async function getClientConfig(): Promise<{ client_id: string }> {
  return request("/api/config");
}

// ─── Platform Endpoints ──────────────────────────────────────────────

export interface Platform {
  id: string;
  name: string;
  icon: string;
  connected: boolean;
  auth_url: string;
  features: string[];
  tier_timeouts: { free: number; standard: number; pro: number };
  timeout_unit: string;
}

export async function getPlatforms(): Promise<{ platforms: Platform[] }> {
  return request("/api/platforms");
}

export async function disconnectPlatform(platformId: string): Promise<{ success: boolean }> {
  return request(`/api/platforms/${platformId}/disconnect`, { method: "POST" });
}

// ─── Auth Endpoints ──────────────────────────────────────────────────

export interface User {
  id: string;
  username: string;
  avatar: string | null;
  selected_guild_id?: string;
}

export async function getCurrentUser(): Promise<User> {
  return request("/api/auth/me");
}

export async function logout(): Promise<void> {
  return request("/api/auth/logout", { method: "POST" });
}

// ─── Server / Community Endpoints ────────────────────────────────────

export interface Server {
  id: string;
  name: string;
  icon: string | null;
  bot_present: boolean;
}

export async function getServers(): Promise<{ servers: Server[] }> {
  return request("/api/servers");
}

export async function selectServer(guildId: string): Promise<void> {
  return request("/api/servers/select", {
    method: "POST",
    body: JSON.stringify({ guild_id: guildId }),
  });
}

export async function disconnectServer(guildId: string): Promise<{ success: boolean }> {
  return request(`/api/servers/${guildId}/disconnect`, { method: "POST" });
}

// ─── Reddit Endpoints ────────────────────────────────────────────────

export interface Subreddit {
  id: string;
  name: string;
  display_name: string;
  icon: string | null;
  subscribers: number;
  bot_active: boolean;
}

export async function getRedditSubreddits(): Promise<{ subreddits: Subreddit[] }> {
  return request("/api/reddit/subreddits");
}

export async function activateSubreddit(name: string): Promise<{ success: boolean }> {
  return request(`/api/reddit/subreddits/${name}/activate`, { method: "POST" });
}

export async function deactivateSubreddit(name: string): Promise<{ success: boolean }> {
  return request(`/api/reddit/subreddits/${name}/deactivate`, { method: "POST" });
}

// ─── Metrics Endpoints ──────────────────────────────────────────────

export interface MetricsSnapshot {
  period: string;
  messages_processed: number;
  violations_total: number;
  violations_by_type: Record<string, number>;
  violations_by_severity: Record<string, number>;
  avg_response_time_ms: number;
  time_series: Array<{
    timestamp: string;
    messages: number;
    violations: number;
  }>;
}

export async function getMetrics(
  guildId: string,
  period = "day"
): Promise<MetricsSnapshot> {
  return request(`/api/servers/${guildId}/metrics?period=${period}`);
}

// ─── Violations Endpoints ───────────────────────────────────────────

export interface Violation {
  id: string;
  user_id: string;
  username?: string;
  avatar?: string;
  message_id: string;
  reason: string;
  severity: string;
  detection_type: string;
  action_taken: string;
  timestamp: string;
}

export async function getViolations(
  guildId: string,
  params: Record<string, string> = {}
): Promise<{ violations: Violation[]; total: number }> {
  const qs = new URLSearchParams(params).toString();
  return request(`/api/servers/${guildId}/violations${qs ? `?${qs}` : ""}`);
}

// ─── Rules Endpoints ────────────────────────────────────────────────

export async function getRules(guildId: string): Promise<{ rules: string }> {
  return request(`/api/servers/${guildId}/rules`);
}

export async function updateRules(guildId: string, rules: string): Promise<void> {
  return request(`/api/servers/${guildId}/rules`, {
    method: "PUT",
    body: JSON.stringify({ rules }),
  });
}

// ─── Config Endpoints ───────────────────────────────────────────────

export interface ServerConfig {
  guild_id: number;
  severity_threshold: number;
  buffer_timeout_secs: number;
  buffer_threshold: number;
  mod_role_id: number | null;
  moderation_tier: string;
}

export async function getConfig(guildId: string): Promise<ServerConfig> {
  return request(`/api/servers/${guildId}/config`);
}

export async function updateConfig(
  guildId: string,
  config: Partial<ServerConfig>
): Promise<void> {
  return request(`/api/servers/${guildId}/config`, {
    method: "PUT",
    body: JSON.stringify(config),
  });
}

// ─── Warnings Endpoints ─────────────────────────────────────────────

export interface Warning {
  user_id: number;
  username: string;
  level: number;
  last_violation: string | null;
  created_at: string;
}

export async function getWarnings(
  guildId: string
): Promise<{ warnings: Warning[] }> {
  return request(`/api/servers/${guildId}/warnings`);
}

// ─── Health Endpoint ────────────────────────────────────────────────

export async function getHealth(guildId: string): Promise<{
  status: string;
  uptime_secs: number;
  components: Record<string, string>;
}> {
  return request(`/api/servers/${guildId}/health`);
}
