import {
  Activity,
  Database,
  FolderOpen,
  Globe,
  Layers,
  LayoutDashboard,
  Play,
  Search,
  Settings,
  ShieldAlert,
  SlidersHorizontal,
  Square,
  Terminal,
  TerminalSquare,
  FileText,
} from "lucide-react";
import type { NavTab } from "../types";

interface SidebarProps {
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  appVersion: string;
  appUpdateAvailable: boolean;
  runningCount: number;
  installedServiceCount: number;
  updatesCount: number;
  conflictsCount: number;
  busyAll: boolean;
  onStartAll: () => void;
  onStopAll: () => void;
  onOpenTerminal: () => void;
  onOpenDbManager: () => void;
  onOpenProjectsDir: () => void;
  onOpenCommandPalette: () => void;
}

export function Sidebar({
  activeTab,
  onSelectTab,
  appVersion,
  appUpdateAvailable,
  runningCount,
  installedServiceCount,
  updatesCount,
  conflictsCount,
  busyAll,
  onStartAll,
  onStopAll,
  onOpenTerminal,
  onOpenDbManager,
  onOpenProjectsDir,
  onOpenCommandPalette,
}: SidebarProps) {
  const anyRunning = runningCount > 0;

  const navItems: {
    id: NavTab;
    label: string;
    icon: typeof LayoutDashboard;
    badge?: string | number;
    badgeTone?: "emerald" | "amber" | "red";
  }[] = [
    {
      id: "overview",
      label: "Overview",
      icon: LayoutDashboard,
      badge:
        installedServiceCount > 0
          ? `${runningCount}/${installedServiceCount}`
          : undefined,
      badgeTone: runningCount > 0 ? "emerald" : undefined,
    },
    {
      id: "runtimes",
      label: "Runtimes",
      icon: Layers,
      badge: updatesCount > 0 ? updatesCount : undefined,
      badgeTone: "amber",
    },
    { id: "databases", label: "Databases", icon: Database },
    { id: "env", label: "Env & PATH", icon: TerminalSquare },
    { id: "sites", label: "Sites & SSL", icon: Globe },
    { id: "php", label: "PHP & Ext", icon: SlidersHorizontal },
    {
      id: "doctor",
      label: "Port Doctor",
      icon: ShieldAlert,
      badge: conflictsCount > 0 ? conflictsCount : undefined,
      badgeTone: "red",
    },
    { id: "logs", label: "Live Logs", icon: FileText },
    {
      id: "settings",
      label: "Settings",
      icon: Settings,
      badge: appUpdateAvailable ? "Update" : undefined,
      badgeTone: "emerald",
    },
  ];

  return (
    <aside className="w-[228px] shrink-0 h-full flex flex-col border-r border-slate-200 dark:border-slate-800/90 bg-slate-50/90 dark:bg-[#0B1120] select-none">
      {/* Brand Header */}
      <div className="px-4 pt-4 pb-3 flex items-center justify-between">
        <div className="flex items-center gap-2.5">
          <div className="w-8 h-8 rounded-lg bg-slate-900 dark:bg-slate-800/90 border border-slate-700/70 flex items-center justify-center shadow-sm">
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none">
              <rect x="3" y="4" width="18" height="4" rx="1.5" fill="#22C55E" />
              <rect x="3" y="10" width="12" height="4" rx="1.5" fill="#34D399" />
              <circle cx="19" cy="12" r="2.2" fill="#38BDF8" />
              <rect x="3" y="16" width="18" height="4" rx="1.5" fill="#CBD5E1" />
            </svg>
          </div>
          <div>
            <div className="text-[14px] font-semibold tracking-tight text-slate-900 dark:text-slate-100 leading-tight">
              DevDock
            </div>
            <div className="text-[11px] font-mono text-slate-500 dark:text-slate-400">
              v{appVersion || "1.3.0"} · Rust Core
            </div>
          </div>
        </div>
        <button
          onClick={onOpenCommandPalette}
          title="Command Palette (Ctrl+K)"
          className="p-1.5 rounded-md text-slate-500 hover:text-slate-800 dark:hover:text-slate-200 hover:bg-slate-200/70 dark:hover:bg-slate-800 transition cursor-pointer"
        >
          <Search className="w-4 h-4" />
        </button>
      </div>

      {/* Primary Hero Start/Stop All Button */}
      <div className="px-3 pb-3">
        <button
          disabled={busyAll}
          onClick={anyRunning ? onStopAll : onStartAll}
          className={`w-full flex items-center justify-center gap-2 py-2.5 px-3 rounded-lg text-[13px] font-semibold transition-all duration-200 cursor-pointer disabled:opacity-60 ${
            anyRunning
              ? "bg-red-500/12 text-red-600 dark:text-red-400 border border-red-500/30 hover:bg-red-500/20"
              : "bg-emerald-500 hover:bg-emerald-400 text-slate-950 shadow-sm shadow-emerald-500/20"
          }`}
        >
          {busyAll ? (
            <Activity className="w-4 h-4 animate-spin" />
          ) : anyRunning ? (
            <Square className="w-3.5 h-3.5 fill-current" />
          ) : (
            <Play className="w-3.5 h-3.5 fill-current" />
          )}
          <span>
            {busyAll
              ? "Working..."
              : anyRunning
              ? "Stop All Services"
              : "Start All Services"}
          </span>
        </button>
      </div>

      {/* Navigation */}
      <nav className="flex-1 px-2.5 space-y-0.5 overflow-y-auto">
        {navItems.map((item) => {
          const Icon = item.icon;
          const active = activeTab === item.id;
          return (
            <button
              key={item.id}
              onClick={() => onSelectTab(item.id)}
              className={`w-full flex items-center justify-between px-3 py-2 rounded-lg text-[13px] font-medium transition-colors cursor-pointer ${
                active
                  ? "bg-slate-200/80 dark:bg-slate-800/90 text-slate-900 dark:text-white"
                  : "text-slate-600 dark:text-slate-400 hover:bg-slate-200/50 dark:hover:bg-slate-800/50 hover:text-slate-900 dark:hover:text-slate-200"
              }`}
            >
              <span className="flex items-center gap-2.5">
                <Icon
                  className={`w-4 h-4 ${
                    active
                      ? "text-emerald-600 dark:text-emerald-400"
                      : "text-slate-400 dark:text-slate-500"
                  }`}
                />
                {item.label}
              </span>
              {item.badge !== undefined && (
                <span
                  className={`text-[10px] font-mono font-semibold px-1.5 py-0.5 rounded-full ${
                    item.badgeTone === "emerald"
                      ? "bg-emerald-500/15 text-emerald-600 dark:text-emerald-400"
                      : item.badgeTone === "amber"
                      ? "bg-amber-500/15 text-amber-600 dark:text-amber-400"
                      : item.badgeTone === "red"
                      ? "bg-red-500/15 text-red-600 dark:text-red-400"
                      : "bg-slate-200 dark:bg-slate-700/70 text-slate-600 dark:text-slate-300"
                  }`}
                >
                  {item.badge}
                </span>
              )}
            </button>
          );
        })}
      </nav>

      {/* Quick Utility Footer */}
      <div className="p-3 border-t border-slate-200 dark:border-slate-800/90 space-y-1.5">
        <div className="grid grid-cols-3 gap-1.5">
          <button
            onClick={onOpenTerminal}
            title="Open Isolated Dev Terminal"
            className="flex flex-col items-center justify-center gap-1 py-1.5 px-1 rounded-md text-[10px] font-medium bg-white dark:bg-slate-800/70 border border-slate-200 dark:border-slate-700/70 text-slate-700 dark:text-slate-200 hover:border-emerald-500/50 hover:text-emerald-600 dark:hover:text-emerald-400 transition cursor-pointer"
          >
            <Terminal className="w-3.5 h-3.5" />
            Term
          </button>
          <button
            onClick={onOpenDbManager}
            title="Open Database Manager (Adminer / phpMyAdmin / HeidiSQL)"
            className="flex flex-col items-center justify-center gap-1 py-1.5 px-1 rounded-md text-[10px] font-medium bg-white dark:bg-slate-800/70 border border-slate-200 dark:border-slate-700/70 text-slate-700 dark:text-slate-200 hover:border-purple-500/50 hover:text-purple-500 dark:hover:text-purple-400 transition cursor-pointer"
          >
            <Database className="w-3.5 h-3.5" />
            DBMS
          </button>
          <button
            onClick={onOpenProjectsDir}
            title="Open Projects Root Folder"
            className="flex flex-col items-center justify-center gap-1 py-1.5 px-1 rounded-md text-[10px] font-medium bg-white dark:bg-slate-800/70 border border-slate-200 dark:border-slate-700/70 text-slate-700 dark:text-slate-200 hover:border-sky-500/50 hover:text-sky-600 dark:hover:text-sky-400 transition cursor-pointer"
          >
            <FolderOpen className="w-3.5 h-3.5" />
            Root
          </button>
        </div>
        <button
          onClick={onOpenCommandPalette}
          className="w-full flex items-center justify-between px-2.5 py-1.5 rounded-md text-[11px] text-slate-500 dark:text-slate-400 bg-slate-100 dark:bg-slate-900/80 border border-slate-200/80 dark:border-slate-800 hover:border-slate-300 dark:hover:border-slate-700 transition cursor-pointer"
        >
          <span>Quick command...</span>
          <kbd className="font-mono text-[10px] px-1.5 py-0.5 rounded bg-white dark:bg-slate-800 border border-slate-200 dark:border-slate-700 text-slate-500 dark:text-slate-400">
            Ctrl K
          </kbd>
        </button>
      </div>
    </aside>
  );
}
