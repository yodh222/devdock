import { useEffect, useMemo, useRef, useState } from "react";
import {
  FolderPlus,
  Globe,
  Layers,
  Play,
  RefreshCw,
  Search,
  Settings,
  ShieldAlert,
  ShieldCheck,
  SlidersHorizontal,
  Square,
  Terminal,
} from "lucide-react";
import type { NavTab } from "../types";

export interface CommandAction {
  id: string;
  label: string;
  group: string;
  hint?: string;
  icon: typeof Play;
  run: () => void;
}

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  onNavigate: (tab: NavTab) => void;
  onStartAll: () => void;
  onStopAll: () => void;
  onCheckUpdates: () => void;
  onOpenTerminal: () => void;
  onSyncHosts: () => void;
  onTrustCa: () => void;
  onOpenQuickCreate: () => void;
}

export function CommandPalette({
  open,
  onClose,
  onNavigate,
  onStartAll,
  onStopAll,
  onCheckUpdates,
  onOpenTerminal,
  onSyncHosts,
  onTrustCa,
  onOpenQuickCreate,
}: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!open) return;
    setQuery("");
    const timer = setTimeout(() => inputRef.current?.focus(), 20);
    return () => clearTimeout(timer);
  }, [open]);

  const actions = useMemo<CommandAction[]>(
    () => [
      {
        id: "start-all",
        label: "Start All Services",
        group: "Services",
        hint: "Nginx, PHP, MariaDB, Redis, Mailpit",
        icon: Play,
        run: onStartAll,
      },
      {
        id: "stop-all",
        label: "Stop All Services",
        group: "Services",
        icon: Square,
        run: onStopAll,
      },
      {
        id: "terminal",
        label: "Open Isolated Dev Terminal",
        group: "Tools",
        hint: "Active PHP, Node, Composer in PATH",
        icon: Terminal,
        run: onOpenTerminal,
      },
      {
        id: "quick-create",
        label: "Quick Create New Project",
        group: "Projects",
        hint: "Laravel, WordPress, Vite, Next.js, PHP",
        icon: FolderPlus,
        run: onOpenQuickCreate,
      },
      {
        id: "check-updates",
        label: "Check Upstream Runtime Updates",
        group: "Runtimes",
        hint: "Query PHP, Node, Mailpit, Composer",
        icon: RefreshCw,
        run: onCheckUpdates,
      },
      {
        id: "sync-hosts",
        label: "Sync Virtual Hosts & Windows Hosts File",
        group: "Sites & SSL",
        icon: Globe,
        run: onSyncHosts,
      },
      {
        id: "trust-ca",
        label: "Trust DevDock SSL Root CA in Windows",
        group: "Sites & SSL",
        icon: ShieldCheck,
        run: onTrustCa,
      },
      {
        id: "nav-runtimes",
        label: "Go to Runtimes & Updates",
        group: "Navigate",
        icon: Layers,
        run: () => onNavigate("runtimes"),
      },
      {
        id: "nav-env",
        label: "Go to Env & Auto-Shim PATH Manager",
        group: "Navigate",
        hint: "Manage shims, PATH priority & Windows env variables",
        icon: Terminal,
        run: () => onNavigate("env"),
      },
      {
        id: "nav-php",
        label: "Go to PHP & Extensions",
        group: "Navigate",
        icon: SlidersHorizontal,
        run: () => onNavigate("php"),
      },
      {
        id: "nav-doctor",
        label: "Go to Port Conflict Doctor",
        group: "Navigate",
        icon: ShieldAlert,
        run: () => onNavigate("doctor"),
      },
      {
        id: "nav-settings",
        label: "Go to Settings",
        group: "Navigate",
        icon: Settings,
        run: () => onNavigate("settings"),
      },
    ],
    [
      onCheckUpdates,
      onNavigate,
      onOpenQuickCreate,
      onOpenTerminal,
      onStartAll,
      onStopAll,
      onSyncHosts,
      onTrustCa,
    ]
  );

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return actions;
    return actions.filter(
      (a) =>
        a.label.toLowerCase().includes(q) ||
        a.group.toLowerCase().includes(q) ||
        (a.hint?.toLowerCase().includes(q) ?? false)
    );
  }, [actions, query]);

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 bg-slate-950/60 backdrop-blur-xs flex items-start justify-center pt-[14vh] px-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-lg rounded-xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-700/80 shadow-2xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-2.5 px-4 py-3 border-b border-slate-200 dark:border-slate-800">
          <Search className="w-4 h-4 text-slate-400" />
          <input
            ref={inputRef}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") onClose();
              if (e.key === "Enter" && filtered[0]) {
                filtered[0].run();
                onClose();
              }
            }}
            placeholder="Type a command or action..."
            className="flex-1 bg-transparent text-sm text-slate-900 dark:text-slate-100 placeholder:text-slate-400 focus:outline-none"
          />
          <kbd className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-slate-100 dark:bg-slate-800 text-slate-500">
            ESC
          </kbd>
        </div>
        <div className="max-h-80 overflow-y-auto p-1.5">
          {filtered.length === 0 ? (
            <div className="py-8 text-center text-xs text-slate-500">
              No matching command
            </div>
          ) : (
            filtered.map((item) => {
              const Icon = item.icon;
              return (
                <button
                  key={item.id}
                  onClick={() => {
                    item.run();
                    onClose();
                  }}
                  className="w-full flex items-center justify-between px-3 py-2.5 rounded-lg text-left hover:bg-slate-100 dark:hover:bg-slate-800/80 transition cursor-pointer"
                >
                  <div className="flex items-center gap-3 min-w-0">
                    <Icon className="w-4 h-4 text-emerald-500 shrink-0" />
                    <div className="truncate">
                      <div className="text-[13px] font-medium text-slate-800 dark:text-slate-100">
                        {item.label}
                      </div>
                      {item.hint && (
                        <div className="text-[11px] text-slate-500 dark:text-slate-400 truncate">
                          {item.hint}
                        </div>
                      )}
                    </div>
                  </div>
                  <span className="text-[10px] font-mono uppercase tracking-wider text-slate-400 ml-3 shrink-0">
                    {item.group}
                  </span>
                </button>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
}
