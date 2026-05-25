"use client";

import { useEffect, useState, use } from "react";
import { useRouter } from "next/navigation";
import {
  ArrowLeft,
  Bot,
  ExternalLink,
  Search,
  Shield,
  Users,
} from "lucide-react";
import {
  getServers,
  getRedditSubreddits,
  activateSubreddit,
  deactivateSubreddit,
  selectServer,
  disconnectServer,
  getClientConfig,
  type Server,
  type Subreddit,
} from "@/lib/api";
import { cn, formatNumber, getPlatformGradient } from "@/lib/utils";

interface Community {
  id: string;
  name: string;
  icon: string | null;
  botActive: boolean;
  subscribers?: number;
}

export default function CommunityListPage({
  params,
}: {
  params: Promise<{ platform: string }>;
}) {
  const { platform } = use(params);
  const router = useRouter();
  const [communities, setCommunities] = useState<Community[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState("");
  const [activating, setActivating] = useState<string | null>(null);

  useEffect(() => {
    async function fetchCommunities() {
      try {
        if (platform === "discord") {
          const data = await getServers();
          setCommunities(
            data.servers.map((s: Server) => ({
              id: s.id,
              name: s.name,
              icon: s.icon
                ? `https://cdn.discordapp.com/icons/${s.id}/${s.icon}.png?size=128`
                : null,
              botActive: s.bot_present,
            }))
          );
        } else if (platform === "reddit") {
          const data = await getRedditSubreddits();
          setCommunities(
            data.subreddits.map((s: Subreddit) => ({
              id: s.display_name,
              name: s.name,
              icon: s.icon,
              botActive: s.bot_active,
              subscribers: s.subscribers,
            }))
          );
        }
      } catch (err) {
        const message = err instanceof Error ? err.message : "Failed to load communities";
        setError(message);
      } finally {
        setLoading(false);
      }
    }

    fetchCommunities();
  }, [platform]);

  const handleManage = async (community: Community) => {
    if (platform === "discord") {
      await selectServer(community.id);
    }
    router.push(`/dashboard/${platform}/${community.id}`);
  };

  const handleActivate = async (community: Community) => {
    setActivating(community.id);
    try {
      if (platform === "reddit") {
        await activateSubreddit(community.id);
        setCommunities((prev) =>
          prev.map((c) =>
            c.id === community.id ? { ...c, botActive: true } : c
          )
        );
      } else if (platform === "discord") {
        // For Discord, redirect to bot invite
        const config = await getClientConfig();
        const clientId = config.client_id;
        window.open(
          `https://discord.com/api/oauth2/authorize?client_id=${clientId}&permissions=8&scope=bot%20applications.commands&guild_id=${community.id}`,
          "_blank"
        );
      }
    } catch (err) {
      console.error("Activation failed:", err);
    } finally {
      setActivating(null);
    }
  };

  const handleDisconnect = async (community: Community) => {
    const confirmation = confirm(
      `Are you sure you want to disconnect Murdoch from ${community.name}? This will clear dashboard configuration settings for this community.`
    );
    if (!confirmation) return;

    setActivating(community.id);
    try {
      if (platform === "discord") {
        await disconnectServer(community.id);
      } else if (platform === "reddit") {
        await deactivateSubreddit(community.id);
      }
      setCommunities((prev) =>
        prev.map((c) =>
          c.id === community.id ? { ...c, botActive: false } : c
        )
      );
    } catch (err) {
      console.error("Disconnection failed:", err);
    } finally {
      setActivating(null);
    }
  };

  const filtered = communities.filter((c) =>
    c.name.toLowerCase().includes(searchQuery.toLowerCase())
  );

  const platformLabel = platform === "discord" ? "Discord Servers" : platform === "reddit" ? "Subreddits" : "Communities";

  if (loading) {
    return (
      <div className="flex items-center justify-center min-h-[60vh]">
        <div className="flex flex-col items-center gap-4">
          <div className="w-10 h-10 border-2 border-primary border-t-transparent rounded-full animate-spin" />
          <p className="text-sm text-muted">Loading {platformLabel.toLowerCase()}...</p>
        </div>
      </div>
    );
  }

  if (error) {
    return (
      <div className="flex items-center justify-center min-h-[60vh]">
        <div className="glass rounded-2xl p-8 max-w-md text-center">
          <p className="text-danger mb-2">Failed to load {platformLabel.toLowerCase()}</p>
          <p className="text-sm text-muted">{error}</p>
          <button
            onClick={() => router.push("/dashboard")}
            className="mt-4 px-4 py-2 rounded-xl bg-card-hover text-sm hover:bg-border transition-colors"
          >
            Back to platforms
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="max-w-4xl mx-auto px-4 md:px-6 py-8">
      {/* Header */}
      <div className="flex items-center gap-4 mb-8 animate-fade-in">
        <button
          onClick={() => router.push("/dashboard")}
          className="p-2 rounded-lg text-muted hover:text-foreground hover:bg-card transition-all"
        >
          <ArrowLeft className="w-5 h-5" />
        </button>
        <div>
          <h1 className="text-2xl font-bold">{platformLabel}</h1>
          <p className="text-sm text-muted">
            {communities.length} {communities.length === 1 ? "community" : "communities"} found
          </p>
        </div>
      </div>

      {/* Search */}
      <div className="relative mb-6 animate-fade-in" style={{ animationDelay: "0.1s" }}>
        <Search className="absolute left-3 top-1/2 -translate-y-1/2 w-4 h-4 text-muted" />
        <input
          type="text"
          placeholder={`Search ${platformLabel.toLowerCase()}...`}
          value={searchQuery}
          onChange={(e) => setSearchQuery(e.target.value)}
          className="w-full pl-10 pr-4 py-3 rounded-xl bg-card border border-border text-sm placeholder-muted focus:outline-none focus:border-primary/50 focus:ring-1 focus:ring-primary/25 transition-all"
        />
      </div>

      {/* Community list */}
      <div className="space-y-3">
        {filtered.map((community, index) => (
          <div
            key={community.id}
            className="group flex items-center gap-4 p-4 rounded-xl border border-border bg-card hover:border-border-hover hover:bg-card-hover transition-all duration-200 animate-slide-up"
            style={{ animationDelay: `${0.05 * index}s` }}
          >
            {/* Icon */}
            <div className="shrink-0">
              {community.icon ? (
                <img
                  src={community.icon}
                  alt={community.name}
                  className="w-12 h-12 rounded-xl object-cover"
                />
              ) : (
                <div
                  className={cn(
                    "w-12 h-12 rounded-xl flex items-center justify-center text-lg font-bold text-white bg-gradient-to-br",
                    getPlatformGradient(platform)
                  )}
                >
                  {community.name.replace(/^r\//, "")[0]?.toUpperCase()}
                </div>
              )}
            </div>

            {/* Info */}
            <div className="flex-1 min-w-0">
              <h3 className="font-semibold truncate">{community.name}</h3>
              <div className="flex items-center gap-3 text-xs text-muted">
                {community.subscribers !== undefined && (
                  <span className="flex items-center gap-1">
                    <Users className="w-3 h-3" />
                    {formatNumber(community.subscribers)} members
                  </span>
                )}
                {community.botActive ? (
                  <span className="flex items-center gap-1 text-success">
                    <Shield className="w-3 h-3" />
                    Protected
                  </span>
                ) : (
                  <span className="flex items-center gap-1 text-muted-foreground">
                    <Bot className="w-3 h-3" />
                    Not active
                  </span>
                )}
              </div>
            </div>

            {/* Action */}
            <div className="flex items-center gap-2 shrink-0">
              {community.botActive ? (
                <>
                  <button
                    onClick={() => handleManage(community)}
                    className={cn(
                      "px-5 py-2 rounded-xl text-sm font-semibold text-white transition-all duration-200 cursor-pointer",
                      "bg-gradient-to-r hover:opacity-90 hover:shadow-lg",
                      getPlatformGradient(platform)
                    )}
                  >
                    Manage
                  </button>
                  <button
                    onClick={() => handleDisconnect(community)}
                    disabled={activating === community.id}
                    className="px-4 py-2 rounded-xl text-xs font-semibold border border-red-500/20 text-red-400 hover:bg-red-500/10 hover:border-red-500/30 transition-all duration-200 cursor-pointer disabled:opacity-50"
                  >
                    Disconnect
                  </button>
                </>
              ) : (
                <>
                  <button
                    onClick={() => handleActivate(community)}
                    disabled={activating === community.id}
                    className="px-5 py-2 rounded-xl text-sm font-semibold border border-border text-muted hover:text-foreground hover:border-border-hover hover:bg-card-hover transition-all duration-200 cursor-pointer disabled:opacity-50"
                  >
                    {activating === community.id ? (
                      <span className="flex items-center gap-2">
                        <div className="w-3 h-3 border border-muted border-t-transparent rounded-full animate-spin" />
                        Activating...
                      </span>
                    ) : (
                      <span className="flex items-center gap-1.5">
                        <ExternalLink className="w-3.5 h-3.5" />
                        Activate
                      </span>
                    )}
                  </button>
                  {platform === "discord" && (
                    <button
                      onClick={() => handleDisconnect(community)}
                      disabled={activating === community.id}
                      className="px-4 py-2 rounded-xl text-xs font-semibold text-muted hover:text-red-400 hover:bg-red-500/5 transition-all duration-200 cursor-pointer disabled:opacity-50"
                      title="Clear database config & trace for this server"
                    >
                      Clear Config
                    </button>
                  )}
                </>
              )}
            </div>
          </div>
        ))}

        {filtered.length === 0 && (
          <div className="text-center py-16">
            <p className="text-muted">
              {searchQuery
                ? `No ${platformLabel.toLowerCase()} matching "${searchQuery}"`
                : `No ${platformLabel.toLowerCase()} found`}
            </p>
          </div>
        )}
      </div>
    </div>
  );
}
