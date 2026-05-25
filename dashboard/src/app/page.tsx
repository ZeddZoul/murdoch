"use client";

import { Shield, Zap, Globe, ArrowRight, Bot } from "lucide-react";
import { useEffect, useState } from "react";
import { useRouter } from "next/navigation";

export default function LandingPage() {
  const router = useRouter();
  const [authed, setAuthed] = useState(false);
  const [checking, setChecking] = useState(true);

  useEffect(() => {
    // Direct fetch — bypasses the API client's auto-redirect on 401
    fetch("/api/auth/me", { credentials: "include" })
      .then((res) => { if (res.ok) setAuthed(true); })
      .catch(() => {})
      .finally(() => setChecking(false));
  }, []);

  if (checking) {
    return (
      <div className="min-h-screen flex items-center justify-center">
        <div className="w-8 h-8 border-2 border-primary border-t-transparent rounded-full animate-spin" />
      </div>
    );
  }

  return (
    <div className="min-h-screen relative overflow-hidden">
      {/* Ambient background */}
      <div className="absolute inset-0 -z-10">
        <div className="absolute top-[-20%] left-[-10%] w-[600px] h-[600px] bg-primary/10 rounded-full blur-[120px]" />
        <div className="absolute bottom-[-20%] right-[-10%] w-[500px] h-[500px] bg-purple-500/10 rounded-full blur-[120px]" />
        <div className="absolute top-[40%] right-[20%] w-[300px] h-[300px] bg-pink-500/5 rounded-full blur-[80px]" />
      </div>

      {/* Navbar */}
      <nav className="flex items-center justify-between px-6 py-4 lg:px-12">
        <div className="flex items-center gap-3">
          <div className="w-10 h-10 rounded-xl bg-gradient-to-br from-primary to-purple-500 flex items-center justify-center">
            <Bot className="w-5 h-5 text-white" />
          </div>
          <span className="text-xl font-bold tracking-tight">Murdoch</span>
        </div>
        {authed && (
          <button
            onClick={() => router.push("/dashboard")}
            className="px-4 py-2 rounded-xl text-sm font-medium border border-border text-muted hover:text-foreground hover:border-border-hover hover:bg-card/50 transition-all"
          >
            Go to Dashboard →
          </button>
        )}
      </nav>

      {/* Hero */}
      <main className="flex flex-col items-center justify-center text-center px-6 pt-24 pb-32 max-w-4xl mx-auto">
        <div className="inline-flex items-center gap-2 px-4 py-1.5 rounded-full border border-border bg-card/50 text-sm text-muted mb-8 animate-fade-in">
          <Zap className="w-3.5 h-3.5 text-warning" />
          AI-powered moderation across platforms
        </div>

        <h1 className="text-5xl md:text-7xl font-bold tracking-tight leading-[1.1] mb-6 animate-slide-up">
          Moderate
          <br />
          <span className="gradient-text">every platform.</span>
          <br />
          One dashboard.
        </h1>

        <p className="text-lg md:text-xl text-muted max-w-2xl mb-12 animate-slide-up" style={{ animationDelay: "0.1s" }}>
          Murdoch uses AI to catch toxicity, spam, and rule violations in
          real-time across Discord, Reddit, and more — so you don&apos;t have to.
        </p>

        {authed ? (
          <button
            onClick={() => router.push("/dashboard")}
            className="group inline-flex items-center gap-3 px-8 py-4 rounded-2xl bg-gradient-to-r from-primary to-purple-500 text-white font-semibold text-lg shadow-lg shadow-primary/25 hover:shadow-primary/40 transition-all duration-300 hover:scale-[1.02] animate-slide-up"
            style={{ animationDelay: "0.2s" }}
          >
            Open Dashboard
            <ArrowRight className="w-5 h-5 group-hover:translate-x-1 transition-transform" />
          </button>
        ) : (
          <a
            href="/auth/register"
            className="group inline-flex items-center gap-3 px-8 py-4 rounded-2xl bg-gradient-to-r from-primary to-purple-500 text-white font-semibold text-lg shadow-lg shadow-primary/25 hover:shadow-primary/40 transition-all duration-300 hover:scale-[1.02] animate-slide-up"
            style={{ animationDelay: "0.2s" }}
          >
            Get started
            <ArrowRight className="w-5 h-5 group-hover:translate-x-1 transition-transform" />
          </a>
        )}

        {/* Feature cards */}
        <div className="grid grid-cols-1 md:grid-cols-3 gap-6 mt-24 w-full">
          {[
            {
              icon: Shield,
              title: "3-Layer Detection",
              desc: "Regex filters, Gemini AI analysis, and context-aware moderation catch what others miss.",
              delay: "0.3s",
            },
            {
              icon: Globe,
              title: "Multi-Platform",
              desc: "Discord, Reddit, and more. One unified dashboard for all your communities.",
              delay: "0.4s",
            },
            {
              icon: Zap,
              title: "Tiered Speed",
              desc: "Free, Standard, and Pro tiers with configurable scan intervals per platform.",
              delay: "0.5s",
            },
          ].map((feature) => (
            <div
              key={feature.title}
              className="glass rounded-2xl p-6 text-left hover:border-border-hover transition-all duration-300 animate-slide-up group"
              style={{ animationDelay: feature.delay }}
            >
              <div className="w-10 h-10 rounded-xl bg-primary/10 flex items-center justify-center mb-4 group-hover:bg-primary/20 transition-colors">
                <feature.icon className="w-5 h-5 text-primary" />
              </div>
              <h3 className="font-semibold text-lg mb-2">{feature.title}</h3>
              <p className="text-sm text-muted leading-relaxed">{feature.desc}</p>
            </div>
          ))}
        </div>
      </main>
    </div>
  );
}
