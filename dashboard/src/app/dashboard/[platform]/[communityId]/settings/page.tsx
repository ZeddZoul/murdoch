"use client";

import { useEffect, useState, use } from "react";
import { useRouter } from "next/navigation";
import {
  ArrowLeft,
  Settings as SettingsIcon,
  Save,
  Check,
  Shield,
  Clock,
  Gauge,
  Users,
} from "lucide-react";
import { getConfig, updateConfig, type ServerConfig } from "@/lib/api";
import { cn } from "@/lib/utils";

const tierLabels = {
  "1": "Free",
  "2": "Standard",
  "3": "Pro",
};

export default function SettingsPage({
  params,
}: {
  params: Promise<{ platform: string; communityId: string }>;
}) {
  const { platform, communityId } = use(params);
  const router = useRouter();
  const [config, setConfig] = useState<ServerConfig | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);

  // Form state
  const [severityThreshold, setSeverityThreshold] = useState(0.5);
  const [bufferTimeout, setBufferTimeout] = useState(30);
  const [bufferThreshold, setBufferThreshold] = useState(10);
  const [modRoleId, setModRoleId] = useState("");
  const [moderationTier, setModerationTier] = useState("2");

  useEffect(() => {
    getConfig(communityId)
      .then((data) => {
        setConfig(data);
        setSeverityThreshold(data.severity_threshold);
        setBufferTimeout(data.buffer_timeout_secs);
        setBufferThreshold(data.buffer_threshold);
        setModRoleId(data.mod_role_id?.toString() || "");
        setModerationTier(
          data.moderation_tier === "Free" ? "1" : data.moderation_tier === "Pro" ? "3" : "2"
        );
      })
      .catch(() => {
        // Use defaults
      })
      .finally(() => setLoading(false));
  }, [communityId, platform]);

  const handleTierChange = (tier: string) => {
    setModerationTier(tier);
    if (tier === "1") {
      setBufferTimeout(20);
      setBufferThreshold(15);
    } else if (tier === "3") {
      setBufferTimeout(3);
      setBufferThreshold(5);
    } else {
      setBufferTimeout(10);
      setBufferThreshold(10);
    }
  };

  const handleSave = async () => {
    setSaving(true);
    try {
      await updateConfig(communityId, {
        severity_threshold: severityThreshold,
        buffer_timeout_secs: bufferTimeout,
        buffer_threshold: bufferThreshold,
        mod_role_id: modRoleId ? parseInt(modRoleId) : null,
        moderation_tier: moderationTier === "1" ? "Free" : moderationTier === "3" ? "Pro" : "Standard",
      });
      setSaved(true);
      setTimeout(() => setSaved(false), 3000);
    } catch (err) {
      console.error("Failed to save config:", err);
    } finally {
      setSaving(false);
    }
  };

  if (loading) {
    return (
      <div className="flex items-center justify-center min-h-[60vh]">
        <div className="w-8 h-8 border-2 border-primary border-t-transparent rounded-full animate-spin" />
      </div>
    );
  }

  const timeoutLabel = platform === "reddit" ? "Scan Delay (minutes)" : "Scan Delay (seconds)";

  return (
    <div className="max-w-3xl mx-auto px-4 md:px-6 py-8">
      {/* Header */}
      <div className="flex items-center justify-between mb-8 animate-fade-in">
        <div className="flex items-center gap-4">
          <button
            onClick={() => router.push(`/dashboard/${platform}/${communityId}`)}
            className="p-2 rounded-lg text-muted hover:text-foreground hover:bg-card transition-all"
          >
            <ArrowLeft className="w-5 h-5" />
          </button>
          <div>
            <h1 className="text-2xl font-bold flex items-center gap-2">
              <SettingsIcon className="w-5 h-5 text-primary" />
              Configuration
            </h1>
            <p className="text-sm text-muted">Fine-tune moderation behavior</p>
          </div>
        </div>
        <button
          onClick={handleSave}
          disabled={saving}
          className="flex items-center gap-1.5 px-5 py-2 rounded-xl text-sm font-semibold text-white bg-gradient-to-r from-primary to-purple-500 hover:opacity-90 transition-all disabled:opacity-50"
        >
          {saving ? (
            <div className="w-3.5 h-3.5 border-2 border-white border-t-transparent rounded-full animate-spin" />
          ) : saved ? (
            <Check className="w-3.5 h-3.5" />
          ) : (
            <Save className="w-3.5 h-3.5" />
          )}
          {saving ? "Saving..." : saved ? "Saved!" : "Save"}
        </button>
      </div>

      {/* Settings sections */}
      <div className="space-y-6">
        {/* Moderation Tier */}
        <div className="rounded-xl border border-border bg-card p-6 animate-slide-up">
          <div className="flex items-center gap-2 mb-4">
            <Shield className="w-4 h-4 text-primary" />
            <h2 className="font-semibold">Moderation Tier</h2>
          </div>
          <div className="grid grid-cols-3 gap-3">
            {[
              { value: "1", label: "Free", desc: "Basic protection (20s delay / 15 msgs)" },
              { value: "2", label: "Standard", desc: "Balanced protection (10s delay / 10 msgs)" },
              { value: "3", label: "Pro", desc: "Maximum protection (3s delay / 5 msgs)" },
            ].map((tier) => (
              <button
                key={tier.value}
                onClick={() => handleTierChange(tier.value)}
                className={cn(
                  "p-4 rounded-xl border text-left transition-all duration-200 cursor-pointer",
                  moderationTier === tier.value
                    ? "border-primary bg-primary/10"
                    : "border-border hover:border-border-hover hover:bg-card-hover"
                )}
              >
                <p className="font-semibold text-sm">{tier.label}</p>
                <p className="text-xs text-muted mt-1">{tier.desc}</p>
              </button>
            ))}
          </div>
        </div>

        {/* Scan Settings */}
        <div className="rounded-xl border border-border bg-card p-6 animate-slide-up" style={{ animationDelay: "0.05s" }}>
          <div className="flex items-center gap-2 mb-4">
            <Clock className="w-4 h-4 text-primary" />
            <h2 className="font-semibold">Scan Settings</h2>
          </div>
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
            <div>
              <label className="block text-sm text-muted mb-1.5">{timeoutLabel}</label>
              <input
                type="text"
                disabled
                value={
                  platform === "reddit"
                    ? `${bufferTimeout} seconds (${(bufferTimeout / 60).toFixed(2)} min)`
                    : `${bufferTimeout} seconds`
                }
                className="w-full px-4 py-2.5 rounded-xl bg-muted/10 border border-border text-sm text-muted cursor-not-allowed opacity-75 focus:outline-none"
              />
              <p className="text-xs text-muted mt-1">Automatically determined by the moderation tier</p>
            </div>
            <div>
              <label className="block text-sm text-muted mb-1.5">Message Threshold</label>
              <input
                type="text"
                disabled
                value={`${bufferThreshold} messages`}
                className="w-full px-4 py-2.5 rounded-xl bg-muted/10 border border-border text-sm text-muted cursor-not-allowed opacity-75 focus:outline-none"
              />
              <p className="text-xs text-muted mt-1">Maximum batch size before AI analysis</p>
            </div>
          </div>
        </div>

        {/* Detection Sensitivity */}
        <div className="rounded-xl border border-border bg-card p-6 animate-slide-up" style={{ animationDelay: "0.1s" }}>
          <div className="flex items-center gap-2 mb-4">
            <Gauge className="w-4 h-4 text-primary" />
            <h2 className="font-semibold">Detection Sensitivity</h2>
          </div>
          <div>
            <div className="flex items-center justify-between mb-2">
              <label className="text-sm text-muted">Severity Threshold</label>
              <span className="text-sm font-mono font-semibold">{severityThreshold.toFixed(2)}</span>
            </div>
            <input
              type="range"
              min="0"
              max="1"
              step="0.05"
              value={severityThreshold}
              onChange={(e) => setSeverityThreshold(parseFloat(e.target.value))}
              className="w-full accent-primary cursor-pointer"
            />
            <div className="flex justify-between text-xs text-muted mt-1">
              <span>Aggressive (catches more)</span>
              <span>Lenient (fewer false positives)</span>
            </div>
          </div>
        </div>

        {/* Platform-specific */}
        <div className="rounded-xl border border-border bg-card p-6 animate-slide-up" style={{ animationDelay: "0.15s" }}>
          <div className="flex items-center gap-2 mb-4">
            <Users className="w-4 h-4 text-primary" />
            <h2 className="font-semibold">
              {platform === "reddit" ? "Modmail Settings" : "Moderator Role"}
            </h2>
          </div>
          <div>
            <label className="block text-sm text-muted mb-1.5">
              {platform === "reddit" ? "Alert Modmail Mailbox" : "Moderator Role ID"}
            </label>
            <input
              type="text"
              value={modRoleId}
              onChange={(e) => setModRoleId(e.target.value)}
              placeholder={
                platform === "reddit"
                  ? "e.g., modmail_inbox"
                  : "e.g., 123456789"
              }
              className="w-full px-4 py-2.5 rounded-xl bg-background border border-border text-sm placeholder-muted focus:outline-none focus:border-primary/50 focus:ring-1 focus:ring-primary/25 transition-all"
            />
            <div className="mt-2.5 text-xs text-muted leading-relaxed p-3.5 bg-muted/5 border border-border/50 rounded-xl">
              {platform === "reddit" ? (
                <>
                  <span className="font-semibold text-foreground">Alert Modmail Mailbox:</span> Specifies the name of the designated subreddit modmail mailbox where Murdoch sends automated security alerts and warning summaries. This helps keep your staff informed about flagged activity.
                </>
              ) : (
                <>
                  <span className="font-semibold text-foreground">Moderator Role ID:</span> The unique numeric ID of the Discord role assigned to your server staff. This is essential because:
                  <ul className="list-disc pl-4 mt-1.5 space-y-1">
                    <li><strong className="text-foreground">Access Control:</strong> Grants access to this administration dashboard to users holding this role.</li>
                    <li><strong className="text-foreground">Moderator Immunity:</strong> Automatically bypasses message scanning and warning thresholds for members with this role so they can discuss or test patterns freely.</li>
                  </ul>
                </>
              )}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
