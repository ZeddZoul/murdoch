import { clsx, type ClassValue } from "clsx";

export function cn(...inputs: ClassValue[]) {
  return clsx(inputs);
}

export function formatNumber(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return n.toString();
}

export function timeAgo(dateString: string): string {
  const date = new Date(dateString);
  const now = new Date();
  const seconds = Math.floor((now.getTime() - date.getTime()) / 1000);

  if (seconds < 60) return "just now";
  if (seconds < 3600) return `${Math.floor(seconds / 60)}m ago`;
  if (seconds < 86400) return `${Math.floor(seconds / 3600)}h ago`;
  if (seconds < 604800) return `${Math.floor(seconds / 86400)}d ago`;
  return date.toLocaleDateString();
}

export function getPlatformColor(platformId: string): string {
  switch (platformId) {
    case "discord":
      return "#5865F2";
    case "reddit":
      return "#FF4500";
    case "slack":
      return "#4A154B";
    case "telegram":
      return "#26A5E4";
    default:
      return "#818cf8";
  }
}

export function getPlatformGradient(platformId: string): string {
  switch (platformId) {
    case "discord":
      return "from-[#5865F2] to-[#7289DA]";
    case "reddit":
      return "from-[#FF4500] to-[#FF6B35]";
    case "slack":
      return "from-[#4A154B] to-[#611F69]";
    case "telegram":
      return "from-[#26A5E4] to-[#0088cc]";
    default:
      return "from-primary to-purple-500";
  }
}
