"use client";

import { useEffect, useState, use } from "react";
import { useRouter } from "next/navigation";
import {
  ArrowLeft,
  AlertTriangle,
  Search,
  Shield,
} from "lucide-react";
import { getViolations, type Violation } from "@/lib/api";
import { cn, timeAgo } from "@/lib/utils";

const SEVERITY_OPTIONS = [
  { value: "all", label: "All", activeClass: "bg-card-hover text-foreground" },
  { value: "high", label: "High", activeClass: "bg-danger/20 text-danger" },
  { value: "medium", label: "Medium", activeClass: "bg-warning/20 text-warning" },
  { value: "low", label: "Low", activeClass: "bg-primary/20 text-primary" },
];

function severityColor(severity: string) {
  const s = severity.toLowerCase();
  if (s === "high") return { dot: "bg-danger", badge: "bg-danger/10 text-danger" };
  if (s === "medium") return { dot: "bg-warning", badge: "bg-warning/10 text-warning" };
  return { dot: "bg-primary", badge: "bg-primary/10 text-primary" };
}

export default function ViolationsPage({
  params,
}: {
  params: Promise<{ platform: string; communityId: string }>;
}) {
  const { platform, communityId } = use(params);
  const router = useRouter();
  const [violations, setViolations] = useState<Violation[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(true);
  const [searchQuery, setSearchQuery] = useState("");
  const [severityFilter, setSeverityFilter] = useState("all");

  useEffect(() => {
    setLoading(true);
    async function loadViolations() {
      try {
        const queryParams: Record<string, string> = { limit: "50" };
        if (severityFilter !== "all") queryParams.severity = severityFilter;
        const data = await getViolations(communityId, queryParams);
        setViolations(data.violations);
        setTotal(data.total);
      } catch {
        // Handle error silently
      } finally {
        setLoading(false);
      }
    }
    loadViolations();
  }, [communityId, severityFilter]);

  const filtered = violations.filter(
    (v) =>
      v.reason.toLowerCase().includes(searchQuery.toLowerCase()) ||
      v.user_id.toString().includes(searchQuery) ||
      (v.username && v.username.toLowerCase().includes(searchQuery.toLowerCase()))
  );

  return (
    <div className="max-w-5xl mx-auto px-4 md:px-6 py-8">
      {/* Header */}
      <div className="flex items-center gap-4 mb-6 animate-fade-in">
        <button
          onClick={() => router.push(`/dashboard/${platform}/${communityId}`)}
          className="p-2 rounded-lg text-muted hover:text-foreground hover:bg-card transition-all"
        >
          <ArrowLeft className="w-5 h-5" />
        </button>
        <div>
          <h1 className="text-2xl font-bold">Mod Queue</h1>
          <p className="text-sm text-muted">{total} total violations</p>
        </div>
      </div>

      {/* Filters */}
      <div className="flex flex-col sm:flex-row gap-3 mb-6 animate-fade-in" style={{ animationDelay: "0.1s" }}>
        <div className="relative flex-1">
          <Search className="absolute left-3 top-1/2 -translate-y-1/2 w-4 h-4 text-muted" />
          <input
            type="text"
            placeholder="Search violations..."
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            className="w-full pl-10 pr-4 py-2.5 rounded-xl bg-card border border-border text-sm placeholder-muted focus:outline-none focus:border-primary/50 focus:ring-1 focus:ring-primary/25 transition-all"
          />
        </div>
        <div className="flex items-center gap-1 p-1 rounded-xl bg-card border border-border">
          {SEVERITY_OPTIONS.map((s) => (
            <button
              key={s.value}
              onClick={() => setSeverityFilter(s.value)}
              className={cn(
                "px-3 py-1.5 rounded-lg text-xs font-medium transition-all",
                severityFilter === s.value ? s.activeClass : "text-muted hover:text-foreground"
              )}
            >
              {s.label}
            </button>
          ))}
        </div>
      </div>

      {/* Violations list */}
      {loading ? (
        <div className="flex items-center justify-center py-20">
          <div className="w-8 h-8 border-2 border-primary border-t-transparent rounded-full animate-spin" />
        </div>
      ) : filtered.length === 0 ? (
        <div className="text-center py-20 animate-fade-in">
          <Shield className="w-12 h-12 text-success mx-auto mb-3" />
          <h3 className="font-semibold text-lg mb-1">All clear!</h3>
          <p className="text-sm text-muted">No violations match your criteria</p>
        </div>
      ) : (
        <div className="space-y-3">
          {filtered.map((v, i) => {
            const colors = severityColor(v.severity);
            return (
              <div
                key={v.id}
                className="group rounded-xl border border-border bg-card hover:border-border-hover hover:bg-card-hover transition-all duration-200 animate-slide-up"
                style={{ animationDelay: `${i * 0.03}s` }}
              >
                <div className="p-4">
                  <div className="flex items-start justify-between gap-4">
                    <div className="flex items-start gap-3 flex-1 min-w-0">
                      <div className={cn("mt-1 w-3 h-3 rounded-full shrink-0", colors.dot)} />
                      <div className="min-w-0">
                        <p className="font-medium text-sm">{v.reason}</p>
                        <div className="flex flex-wrap items-center gap-x-4 gap-y-1 mt-2 text-xs text-muted">
                          <span>User: {v.username || v.user_id}</span>
                          <span>Detection: {v.detection_type}</span>
                          <span>Action: {v.action_taken}</span>
                          <span>{timeAgo(v.timestamp)}</span>
                        </div>
                      </div>
                    </div>
                    <span className={cn("shrink-0 text-xs px-2.5 py-1 rounded-full font-semibold", colors.badge)}>
                      {v.severity}
                    </span>
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
