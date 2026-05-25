"use client";

import { useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import {
  Bot,
  LogOut,
  LayoutDashboard,
  Menu,
  X,
} from "lucide-react";
import { getCurrentUser, logout, type User } from "@/lib/api";
import { useToast } from "@/components/toast";

export default function DashboardLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  const router = useRouter();
  const [user, setUser] = useState<User | null>(null);
  const [loading, setLoading] = useState(true);
  const [mobileMenuOpen, setMobileMenuOpen] = useState(false);

  useEffect(() => {
    getCurrentUser()
      .then((u) => setUser(u))
      .catch(() => router.push("/auth/login"))
      .finally(() => setLoading(false));
  }, [router]);

  const { info } = useToast();

  const handleLogout = async () => {
    try {
      await logout();
    } catch {
      // Ignore
    }
    info("Signed out", "You have been logged out successfully");
    setTimeout(() => router.push("/auth/login"), 500);
  };

  if (loading) {
    return (
      <div className="min-h-screen flex items-center justify-center">
        <div className="w-8 h-8 border-2 border-primary border-t-transparent rounded-full animate-spin" />
      </div>
    );
  }

  if (!user) return null;

  // Avatar can be a Discord CDN URL, Google profile URL, or null
  const avatarUrl = user.avatar
    ? user.avatar.startsWith("http")
      ? user.avatar
      : `https://cdn.discordapp.com/avatars/${user.id}/${user.avatar}.png?size=64`
    : null;

  return (
    <div className="min-h-screen flex flex-col">
      {/* Top navbar */}
      <header className="sticky top-0 z-50 glass border-b border-border">
        <div className="flex items-center justify-between px-4 md:px-6 h-16">
          {/* Left: logo + nav */}
          <div className="flex items-center gap-4">
            <button
              onClick={() => router.push("/dashboard")}
              className="flex items-center gap-2.5 hover:opacity-80 transition-opacity"
            >
              <div className="w-8 h-8 rounded-lg bg-gradient-to-br from-primary to-purple-500 flex items-center justify-center">
                <Bot className="w-4 h-4 text-white" />
              </div>
              <span className="font-bold text-lg hidden sm:block">Murdoch</span>
            </button>

            <div className="hidden md:flex items-center gap-1 ml-4">
              <button
                onClick={() => router.push("/dashboard")}
                className="flex items-center gap-2 px-3 py-1.5 rounded-lg text-sm text-muted hover:text-foreground hover:bg-card transition-all"
              >
                <LayoutDashboard className="w-4 h-4" />
                Platforms
              </button>
            </div>
          </div>

          {/* Right: user */}
          <div className="flex items-center gap-3">
            <div className="hidden sm:flex items-center gap-2">
              {avatarUrl ? (
                <img
                  src={avatarUrl}
                  alt={user.username}
                  className="w-7 h-7 rounded-full ring-2 ring-border"
                />
              ) : (
                <div className="w-7 h-7 rounded-full bg-primary/20 flex items-center justify-center text-xs font-bold text-primary">
                  {user.username[0]?.toUpperCase()}
                </div>
              )}
              <span className="text-sm font-medium">{user.username}</span>
            </div>

            <button
              onClick={handleLogout}
              className="p-2 rounded-lg text-muted hover:text-danger hover:bg-danger/10 transition-all"
              title="Logout"
            >
              <LogOut className="w-4 h-4" />
            </button>

            {/* Mobile menu */}
            <button
              onClick={() => setMobileMenuOpen(!mobileMenuOpen)}
              className="md:hidden p-2 rounded-lg text-muted hover:text-foreground hover:bg-card transition-all"
            >
              {mobileMenuOpen ? <X className="w-5 h-5" /> : <Menu className="w-5 h-5" />}
            </button>
          </div>
        </div>

        {/* Mobile dropdown */}
        {mobileMenuOpen && (
          <div className="md:hidden border-t border-border px-4 py-3 space-y-1">
            <button
              onClick={() => { router.push("/dashboard"); setMobileMenuOpen(false); }}
              className="flex items-center gap-2 w-full px-3 py-2 rounded-lg text-sm text-muted hover:text-foreground hover:bg-card transition-all"
            >
              <LayoutDashboard className="w-4 h-4" />
              Platforms
            </button>
          </div>
        )}
      </header>

      {/* Main content */}
      <main className="flex-1">
        {children}
      </main>
    </div>
  );
}
