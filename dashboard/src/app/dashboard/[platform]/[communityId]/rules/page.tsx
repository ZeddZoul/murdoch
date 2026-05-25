"use client";

import { useEffect, useState, use } from "react";
import { useRouter } from "next/navigation";
import { ArrowLeft, FileText, Save, Check, Undo2 } from "lucide-react";
import { getRules, updateRules } from "@/lib/api";
import { cn } from "@/lib/utils";

export default function RulesPage({
  params,
}: {
  params: Promise<{ platform: string; communityId: string }>;
}) {
  const { platform, communityId } = use(params);
  const router = useRouter();
  const [rules, setRules] = useState("");
  const [originalRules, setOriginalRules] = useState("");
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);
  const [editing, setEditing] = useState(false);

  useEffect(() => {
    getRules(communityId)
      .then((data) => {
        setRules(data.rules || "");
        setOriginalRules(data.rules || "");
      })
      .catch(() => {
        // No rules yet
        const defaultRules =
          platform === "reddit"
            ? "1. No harassment, hate speech, or personal attacks\n2. No spam or self-promotion exceeding 10% ratio\n3. Posts must have descriptive titles\n4. No low-effort content or memes outside designated threads\n5. Be civil and respectful in all discussions"
            : "1. Be respectful to all members\n2. No spam or self-promotion\n3. No NSFW content\n4. No harassment or hate speech\n5. Follow Discord's Terms of Service";
        setRules(defaultRules);
        setOriginalRules(defaultRules);
      })
      .finally(() => setLoading(false));
  }, [communityId, platform]);

  const handleSave = async () => {
    setSaving(true);
    try {
      await updateRules(communityId, rules);
      setOriginalRules(rules);
      setSaved(true);
      setEditing(false);
      setTimeout(() => setSaved(false), 3000);
    } catch (err) {
      console.error("Failed to save rules:", err);
    } finally {
      setSaving(false);
    }
  };

  const hasChanges = rules !== originalRules;

  if (loading) {
    return (
      <div className="flex items-center justify-center min-h-[60vh]">
        <div className="w-8 h-8 border-2 border-primary border-t-transparent rounded-full animate-spin" />
      </div>
    );
  }

  return (
    <div className="max-w-4xl mx-auto px-4 md:px-6 py-8">
      {/* Header */}
      <div className="flex items-center justify-between mb-6 animate-fade-in">
        <div className="flex items-center gap-4">
          <button
            onClick={() => router.push(`/dashboard/${platform}/${communityId}`)}
            className="p-2 rounded-lg text-muted hover:text-foreground hover:bg-card transition-all"
          >
            <ArrowLeft className="w-5 h-5" />
          </button>
          <div>
            <h1 className="text-2xl font-bold flex items-center gap-2">
              <FileText className="w-5 h-5 text-primary" />
              {platform === "reddit" ? "Subreddit Rules" : "Server Rules"}
            </h1>
            <p className="text-sm text-muted">
              Rules are injected into the AI moderation prompt for context-aware enforcement
            </p>
          </div>
        </div>

        <div className="flex items-center gap-2">
          {editing && hasChanges && (
            <button
              onClick={() => {
                setRules(originalRules);
                setEditing(false);
              }}
              className="flex items-center gap-1.5 px-4 py-2 rounded-xl text-sm text-muted hover:text-foreground border border-border hover:border-border-hover transition-all"
            >
              <Undo2 className="w-3.5 h-3.5" />
              Discard
            </button>
          )}
          {editing ? (
            <button
              onClick={handleSave}
              disabled={saving || !hasChanges}
              className={cn(
                "flex items-center gap-1.5 px-5 py-2 rounded-xl text-sm font-semibold text-white transition-all",
                hasChanges
                  ? "bg-gradient-to-r from-primary to-purple-500 hover:opacity-90"
                  : "bg-card-hover text-muted cursor-not-allowed"
              )}
            >
              {saving ? (
                <div className="w-3.5 h-3.5 border-2 border-white border-t-transparent rounded-full animate-spin" />
              ) : saved ? (
                <Check className="w-3.5 h-3.5" />
              ) : (
                <Save className="w-3.5 h-3.5" />
              )}
              {saving ? "Saving..." : saved ? "Saved!" : "Save Rules"}
            </button>
          ) : (
            <button
              onClick={() => setEditing(true)}
              className="flex items-center gap-1.5 px-5 py-2 rounded-xl text-sm font-semibold bg-gradient-to-r from-primary to-purple-500 text-white hover:opacity-90 transition-all"
            >
              Edit Rules
            </button>
          )}
        </div>
      </div>

      {/* Rules editor */}
      <div className="rounded-xl border border-border bg-card overflow-hidden animate-slide-up">
        {editing ? (
          <textarea
            value={rules}
            onChange={(e) => setRules(e.target.value)}
            className="w-full min-h-[400px] p-6 bg-transparent text-sm leading-relaxed resize-y focus:outline-none font-mono"
            placeholder="Enter your community rules..."
            autoFocus
          />
        ) : (
          <div className="p-6">
            {rules.split("\n").map((line, i) => (
              <p key={i} className={cn("text-sm leading-relaxed", !line.trim() && "h-4")}>
                {line || "\u00A0"}
              </p>
            ))}
          </div>
        )}
      </div>

      {/* Info card */}
      <div className="mt-6 p-4 rounded-xl border border-primary/20 bg-primary/5 animate-slide-up" style={{ animationDelay: "0.1s" }}>
        <p className="text-sm text-primary/80">
          <strong className="text-primary">How rules work:</strong> These rules are included in every
          AI moderation prompt. Murdoch uses them to understand your community&apos;s specific standards
          and enforce violations contextually — not just keyword matching.
        </p>
      </div>
    </div>
  );
}
