"use client";

import { useEffect, useState, use } from "react";
import { useRouter } from "next/navigation";
import {
  ArrowLeft,
  Shield,
  AlertTriangle,
  MessageSquare,
  Clock,
  TrendingUp,
  Zap,
  FileText,
  Settings,
  ChevronRight,
} from "lucide-react";
import {
  getMetrics,
  getViolations,
  getHealth,
  getServers,
  getRedditSubreddits,
  type MetricsSnapshot,
  type Violation,
} from "@/lib/api";
import { cn, formatNumber, timeAgo } from "@/lib/utils";

export default function CommunityDashboardPage({
  params,
}: {
  params: Promise<{ platform: string; communityId: string }>;
}) {
  const { platform, communityId } = use(params);
  const router = useRouter();
  const [metrics, setMetrics] = useState<MetricsSnapshot | null>(null);
  const [violations, setViolations] = useState<Violation[]>([]);
  const [health, setHealth] = useState<{ status: string } | null>(null);
  const [communityName, setCommunityName] = useState<string>("");
  const [loading, setLoading] = useState(true);
  const [period, setPeriod] = useState("day");

  useEffect(() => {
    async function loadData() {
      try {
        const [m, v, h] = await Promise.all([
          getMetrics(communityId, period).catch(() => null),
          getViolations(communityId, { limit: "5" }).catch(() => ({ violations: [], total: 0 })),
          getHealth(communityId).catch(() => null),
        ]);
        setMetrics(m);
        setViolations(v.violations);
        setHealth(h);
      } catch {
        // Silently handle — partial data is OK
      } finally {
        setLoading(false);
      }
    }
    loadData();
  }, [communityId, period]);

  // Fetch community name once
  useEffect(() => {
    async function loadName() {
      try {
        if (platform === "discord") {
          const { servers } = await getServers();
          const match = servers.find((s) => s.id === communityId);
          if (match) setCommunityName(match.name);
        } else if (platform === "reddit") {
          const { subreddits } = await getRedditSubreddits().catch(() => ({ subreddits: [] }));
          const match = subreddits.find((s) => s.name === communityId || s.display_name === communityId);
          setCommunityName(match?.display_name || communityId);
        }
      } catch {
        // Fall back to ID
      }
    }
    loadName();
  }, [platform, communityId]);

  const basePath = `/dashboard/${platform}/${communityId}`;

  const highSeverity = metrics?.violations_by_severity?.High ?? metrics?.violations_by_severity?.high ?? 0;

  const statCards = [
    {
      label: "Messages Scanned",
      value: metrics?.messages_processed ?? 0,
      icon: MessageSquare,
      color: "text-primary",
      bg: "bg-primary/10",
    },
    {
      label: "Violations Caught",
      value: metrics?.violations_total ?? 0,
      icon: AlertTriangle,
      color: "text-danger",
      bg: "bg-danger/10",
    },
    {
      label: "High Severity",
      value: highSeverity,
      icon: Shield,
      color: "text-warning",
      bg: "bg-warning/10",
    },
    {
      label: "Avg Response",
      value: `${metrics?.avg_response_time_ms ?? 0}ms`,
      icon: Clock,
      color: "text-success",
      bg: "bg-success/10",
    },
  ];

  const navItems = [
    { label: "Violations", icon: AlertTriangle, href: `${basePath}/violations` },
    { label: "Rules", icon: FileText, href: `${basePath}/rules` },
    { label: "Settings", icon: Settings, href: `${basePath}/settings` },
  ];

  if (loading) {
    return (
      <div className="flex items-center justify-center min-h-[60vh]">
        <div className="w-10 h-10 border-2 border-primary border-t-transparent rounded-full animate-spin" />
      </div>
    );
  }

  return (
    <div className="max-w-6xl mx-auto px-4 md:px-6 py-8">
      {/* Header */}
      <div className="flex items-center justify-between mb-8 animate-fade-in">
        <div className="flex items-center gap-4">
          <button
            onClick={() => router.push(`/dashboard/${platform}`)}
            className="p-2 rounded-lg text-muted hover:text-foreground hover:bg-card transition-all"
          >
            <ArrowLeft className="w-5 h-5" />
          </button>
          <div>
            <h1 className="text-2xl font-bold">
              {platform === "reddit"
                ? `r/${communityName || communityId}`
                : communityName || communityId}
            </h1>
            <div className="flex items-center gap-2 mt-1">
              {health?.status === "ok" ? (
                <span className="flex items-center gap-1 text-xs text-success">
                  <div className="w-1.5 h-1.5 rounded-full bg-success animate-pulse-subtle" />
                  Healthy
                </span>
              ) : (
                <span className="flex items-center gap-1 text-xs text-muted">
                  <div className="w-1.5 h-1.5 rounded-full bg-muted" />
                  Offline
                </span>
              )}
            </div>
          </div>
        </div>

        {/* Period selector */}
        <div className="flex items-center gap-1 p-1 rounded-lg bg-card border border-border">
          {["day", "week", "month"].map((p) => (
            <button
              key={p}
              onClick={() => setPeriod(p)}
              className={cn(
                "px-3 py-1.5 rounded-md text-xs font-medium transition-all",
                period === p
                  ? "bg-primary text-white shadow-sm"
                  : "text-muted hover:text-foreground"
              )}
            >
              {p.charAt(0).toUpperCase() + p.slice(1)}
            </button>
          ))}
        </div>
      </div>

      {/* Stats grid */}
      <div className="grid grid-cols-2 md:grid-cols-4 gap-4 mb-8">
        {statCards.map((card, i) => (
          <div
            key={card.label}
            className="p-4 rounded-xl border border-border bg-card hover:bg-card-hover transition-all animate-slide-up"
            style={{ animationDelay: `${i * 0.05}s` }}
          >
            <div className="flex items-center gap-2 mb-3">
              <div className={cn("w-8 h-8 rounded-lg flex items-center justify-center", card.bg)}>
                <card.icon className={cn("w-4 h-4", card.color)} />
              </div>
            </div>
            <p className="text-2xl font-bold">
              {typeof card.value === "number" ? formatNumber(card.value) : card.value}
            </p>
            <p className="text-xs text-muted mt-1">{card.label}</p>
          </div>
        ))}
      </div>

      {/* Quick navigation */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4 mb-8">
        {navItems.map((item, i) => (
          <button
            key={item.label}
            onClick={() => router.push(item.href)}
            className="group flex items-center justify-between p-4 rounded-xl border border-border bg-card hover:border-border-hover hover:bg-card-hover transition-all duration-200 animate-slide-up"
            style={{ animationDelay: `${0.2 + i * 0.05}s` }}
          >
            <div className="flex items-center gap-3">
              <div className="w-10 h-10 rounded-xl bg-primary/10 flex items-center justify-center group-hover:bg-primary/20 transition-colors">
                <item.icon className="w-5 h-5 text-primary" />
              </div>
              <span className="font-medium">{item.label}</span>
            </div>
            <ChevronRight className="w-4 h-4 text-muted group-hover:text-foreground group-hover:translate-x-1 transition-all" />
          </button>
        ))}
      </div>

      {/* Recent violations */}
      <div className="rounded-xl border border-border bg-card animate-slide-up" style={{ animationDelay: "0.35s" }}>
        <div className="flex items-center justify-between p-4 border-b border-border">
          <h2 className="font-semibold flex items-center gap-2">
            <AlertTriangle className="w-4 h-4 text-danger" />
            Recent Violations
          </h2>
          <button
            onClick={() => router.push(`${basePath}/violations`)}
            className="text-xs text-primary hover:text-primary-hover transition-colors"
          >
            View all →
          </button>
        </div>

        {violations.length === 0 ? (
          <div className="p-8 text-center">
            <Shield className="w-8 h-8 text-success mx-auto mb-2" />
            <p className="text-sm text-muted">No recent violations — all clear!</p>
          </div>
        ) : (
          <div className="divide-y divide-border">
            {violations.slice(0, 5).map((v) => {
              const sev = v.severity.toLowerCase();
              return (
                <div key={v.id} className="flex items-center gap-4 p-4 hover:bg-card-hover transition-colors">
                  <div
                    className={cn(
                      "w-2 h-2 rounded-full shrink-0",
                      sev === "high" ? "bg-danger" : sev === "medium" ? "bg-warning" : "bg-primary"
                    )}
                  />
                  <div className="flex-1 min-w-0">
                    <p className="text-sm truncate">{v.reason}</p>
                    <p className="text-xs text-muted">
                      {v.detection_type} · {timeAgo(v.timestamp)}
                    </p>
                  </div>
                  <span
                    className={cn(
                      "shrink-0 text-xs px-2 py-0.5 rounded-full font-medium",
                      sev === "high"
                        ? "bg-danger/10 text-danger"
                        : sev === "medium"
                          ? "bg-warning/10 text-warning"
                          : "bg-primary/10 text-primary"
                    )}
                  >
                    {v.severity}
                  </span>
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* Activity chart */}
      <div
        className="mt-8 rounded-xl border border-border bg-card p-6 animate-slide-up"
        style={{ animationDelay: "0.4s" }}
      >
        <h2 className="font-semibold flex items-center gap-2 mb-4">
          <TrendingUp className="w-4 h-4 text-primary" />
          Activity Overview
        </h2>
        {metrics?.time_series && metrics.time_series.length > 0 ? (
          <div className="flex items-end gap-1 h-32">
            {metrics.time_series.map((d, i) => {
              const maxVal = Math.max(
                ...metrics.time_series.map((h) => h.messages + h.violations),
                1
              );
              const total = d.messages + d.violations;
              const height = Math.max((total / maxVal) * 100, 4);
              const hasViolation = d.violations > 0;
              return (
                <div key={i} className="flex-1 flex flex-col items-center gap-1 group relative">
                  <div
                    className={cn(
                      "w-full rounded-t-sm transition-all duration-200 group-hover:opacity-80",
                      hasViolation
                        ? "bg-gradient-to-t from-danger/40 to-danger/20"
                        : "bg-gradient-to-t from-primary/40 to-primary/20"
                    )}
                    style={{ height: `${height}%` }}
                  />
                  {/* Tooltip */}
                  <div className="absolute -top-10 left-1/2 -translate-x-1/2 hidden group-hover:block z-10">
                    <div className="glass rounded-lg px-2 py-1 text-[10px] whitespace-nowrap">
                      {d.messages} msgs · {d.violations} violations
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        ) : (
          <div className="h-32 flex items-center justify-center text-sm text-muted">
            <Zap className="w-4 h-4 mr-2" />
            No activity data yet
          </div>
        )}
      </div>
    </div>
  );
}
