import { useMemo, useState } from "react";
import {
  CheckCircle2,
  RefreshCw,
  Search,
  Settings,
  ShieldAlert,
  Skull,
} from "lucide-react";
import type { NavTab, PortEntry } from "../types";

interface DoctorPageProps {
  ports: PortEntry[];
  scanning: boolean;
  onRefresh: () => void;
  onKillPid: (pid: number, processName: string) => void;
  onNavigate: (tab: NavTab) => void;
}

export function DoctorPage({
  ports,
  scanning,
  onRefresh,
  onKillPid,
  onNavigate,
}: DoctorPageProps) {
  const [query, setQuery] = useState("");
  const [onlyDevdock, setOnlyDevdock] = useState(false);

  const conflicts = useMemo(
    () => ports.filter((p) => p.conflictsWith && !p.isDevdockManaged),
    [ports]
  );

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return ports.filter((p) => {
      if (onlyDevdock && !p.conflictsWith) return false;
      if (!q) return true;
      return (
        String(p.port).includes(q) ||
        p.processName.toLowerCase().includes(q) ||
        String(p.pid).includes(q) ||
        (p.conflictsWith?.toLowerCase().includes(q) ?? false)
      );
    });
  }, [onlyDevdock, ports, query]);

  return (
    <div className="space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold tracking-tight text-slate-900 dark:text-slate-50">
            Port Conflict Doctor
          </h1>
          <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
            Real-time Windows TCP port inspector — resolve port 80, 443, 3306, or 6379 conflicts in 1 click.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={() => onNavigate("settings")}
            className="flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-medium bg-white dark:bg-slate-800/80 border border-slate-200 dark:border-slate-700 text-slate-700 dark:text-slate-200 hover:border-emerald-500/50 transition cursor-pointer"
          >
            <Settings className="w-3.5 h-3.5" />
            Change Ports
          </button>
          <button
            disabled={scanning}
            onClick={onRefresh}
            className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg text-xs font-semibold bg-emerald-500 hover:bg-emerald-400 text-slate-950 transition cursor-pointer disabled:opacity-60"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${scanning ? "animate-spin" : ""}`} />
            Scan Ports
          </button>
        </div>
      </div>

      {/* Health Summary Banner */}
      {conflicts.length === 0 ? (
        <div className="p-4 rounded-xl bg-emerald-500/10 border border-emerald-500/25 flex items-center gap-3">
          <CheckCircle2 className="w-5 h-5 text-emerald-500 shrink-0" />
          <div>
            <div className="text-xs font-semibold text-emerald-700 dark:text-emerald-300">
              All DevDock target ports are clear
            </div>
            <div className="text-[11px] text-emerald-700/80 dark:text-emerald-200/70">
              No conflicting external applications detected on your configured HTTP, HTTPS, PHP, MariaDB, Redis, or Mailpit ports.
            </div>
          </div>
        </div>
      ) : (
        <div className="space-y-2.5">
          <div className="p-4 rounded-xl bg-red-500/10 border border-red-500/30 flex items-center gap-3">
            <ShieldAlert className="w-5 h-5 text-red-500 shrink-0" />
            <div>
              <div className="text-xs font-semibold text-red-600 dark:text-red-300">
                {conflicts.length} Port Conflict{conflicts.length > 1 ? "s" : ""} Detected
              </div>
              <div className="text-[11px] text-red-600/80 dark:text-red-200/70">
                External processes are holding ports needed by DevDock. Kill them or change DevDock&apos;s port in Settings.
              </div>
            </div>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-2.5">
            {conflicts.map((c) => (
              <div
                key={`${c.port}-${c.pid}`}
                className="p-3.5 rounded-xl bg-white dark:bg-[#0F172A] border border-red-500/35 flex items-center justify-between gap-3"
              >
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="font-mono text-xs font-bold px-2 py-0.5 rounded bg-red-500/15 text-red-500">
                      :{c.port}
                    </span>
                    <span className="text-xs font-semibold text-slate-900 dark:text-slate-100 truncate">
                      {c.processName}
                    </span>
                    <span className="text-[11px] font-mono text-slate-500">
                      PID {c.pid}
                    </span>
                  </div>
                  <div className="text-[11px] text-slate-500 mt-1">
                    Blocking <strong className="text-slate-700 dark:text-slate-300">{c.conflictsWith}</strong>
                  </div>
                </div>
                <button
                  onClick={() => onKillPid(c.pid, c.processName)}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold bg-red-500 hover:bg-red-400 text-white transition cursor-pointer shrink-0"
                >
                  <Skull className="w-3.5 h-3.5" />
                  Kill PID
                </button>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* Filter Bar */}
      <div className="flex flex-wrap items-center gap-2">
        <div className="relative flex-1 min-w-[200px]">
          <Search className="w-4 h-4 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2" />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Filter by port, PID, or process name..."
            className="w-full pl-9 pr-4 py-2 rounded-xl text-xs bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800 text-slate-900 dark:text-slate-100 placeholder:text-slate-400 focus:outline-none focus:border-emerald-500"
          />
        </div>
        <button
          onClick={() => setOnlyDevdock((v) => !v)}
          className={`px-3 py-2 rounded-xl text-xs font-medium border transition cursor-pointer ${
            onlyDevdock
              ? "bg-slate-900 dark:bg-slate-100 text-white dark:text-slate-950 border-transparent"
              : "bg-white dark:bg-[#0F172A] border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-400"
          }`}
        >
          DevDock Ports Only
        </button>
      </div>

      {/* Table */}
      <div className="rounded-xl border border-slate-200 dark:border-slate-800/90 bg-white dark:bg-[#0F172A] overflow-hidden">
        <div className="overflow-x-auto">
          <table className="w-full text-left text-xs">
            <thead>
              <tr className="border-b border-slate-200 dark:border-slate-800 text-[11px] font-semibold uppercase tracking-wider text-slate-500">
                <th className="py-2.5 px-4">Port</th>
                <th className="py-2.5 px-4">Process</th>
                <th className="py-2.5 px-4">PID</th>
                <th className="py-2.5 px-4">Memory</th>
                <th className="py-2.5 px-4">Status</th>
                <th className="py-2.5 px-4 text-right">Action</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100 dark:divide-slate-800/70">
              {filtered.slice(0, 60).map((entry) => {
                const isConflict = entry.conflictsWith && !entry.isDevdockManaged;
                return (
                  <tr
                    key={`${entry.port}-${entry.pid}`}
                    className="hover:bg-slate-50 dark:hover:bg-slate-800/40 transition"
                  >
                    <td className="py-2.5 px-4 font-mono font-semibold text-slate-900 dark:text-slate-100">
                      :{entry.port}
                    </td>
                    <td className="py-2.5 px-4 text-slate-700 dark:text-slate-200 font-medium">
                      {entry.processName}
                    </td>
                    <td className="py-2.5 px-4 font-mono text-slate-500">
                      {entry.pid}
                    </td>
                    <td className="py-2.5 px-4 font-mono text-slate-500">
                      {entry.memoryMb > 0 ? `${entry.memoryMb} MB` : "—"}
                    </td>
                    <td className="py-2.5 px-4">
                      {entry.isDevdockManaged ? (
                        <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[10px] font-mono bg-emerald-500/12 text-emerald-600 dark:text-emerald-400">
                          DevDock Managed
                        </span>
                      ) : isConflict ? (
                        <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[10px] font-mono bg-red-500/15 text-red-500">
                          Conflict ({entry.conflictsWith})
                        </span>
                      ) : (
                        <span className="text-[11px] text-slate-400 font-mono">
                          Listening
                        </span>
                      )}
                    </td>
                    <td className="py-2.5 px-4 text-right">
                      {entry.pid > 4 && (
                        <button
                          onClick={() => onKillPid(entry.pid, entry.processName)}
                          className="px-2 py-1 rounded-md text-[11px] font-medium text-red-500 hover:bg-red-500/12 transition cursor-pointer"
                        >
                          Kill
                        </button>
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}
