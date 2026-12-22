import { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  ArrowRightLeft,
  CheckCircle2,
  Loader2,
  RefreshCw,
  Search,
  Settings,
  ShieldAlert,
  Skull,
  Sparkles,
  Wrench,
} from "lucide-react";
import { api } from "../lib/api";
import type { DiagnosticIssue, NavTab, PortEntry } from "../types";

interface DoctorPageProps {
  ports: PortEntry[];
  scanning: boolean;
  onRefresh: () => void;
  onRefreshAll: () => Promise<void>;
  onKillPid: (pid: number, processName: string) => void;
  onNavigate: (tab: NavTab) => void;
  onNotify: (type: "success" | "error" | "info", title: string, detail?: string) => void;
}

export function DoctorPage({
  ports,
  scanning,
  onRefresh,
  onRefreshAll,
  onKillPid,
  onNavigate,
  onNotify,
}: DoctorPageProps) {
  const [query, setQuery] = useState("");
  const [onlyDevdock, setOnlyDevdock] = useState(false);
  const [diagnostics, setDiagnostics] = useState<DiagnosticIssue[]>([]);
  const [diagLoading, setDiagLoading] = useState(false);
  const [resolving, setResolving] = useState<string | null>(null);
  const [fixingId, setFixingId] = useState<string | null>(null);

  const loadDiagnostics = useCallback(async () => {
    setDiagLoading(true);
    try {
      const list = await api.runDiagnostics();
      setDiagnostics(list);
    } catch (e) {
      onNotify("error", "Diagnostics failed", String(e));
    } finally {
      setDiagLoading(false);
    }
  }, [onNotify]);

  useEffect(() => {
    void loadDiagnostics();
  }, [loadDiagnostics, ports.length]);

  const conflicts = useMemo(
    () => ports.filter((p) => p.conflictsWith && !p.isDevdockManaged),
    [ports]
  );

  const fixableIssues = useMemo(
    () => diagnostics.filter((d) => d.autoFixable && d.severity !== "ok"),
    [diagnostics]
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

  const handleScanAll = async () => {
    onRefresh();
    await loadDiagnostics();
  };

  const handleAutoResolve = async (strategy: "smart" | "shift_only") => {
    setResolving(strategy);
    try {
      const report = await api.autoResolvePorts(strategy);
      await onRefreshAll();
      await loadDiagnostics();
      const details = [
        ...report.adopted.map((x) => `Adopted: ${x}`),
        ...report.killed.map((x) => `Stopped: ${x}`),
        ...report.shifted.map((x) => `Shifted: ${x}`),
      ].join(" · ");
      onNotify("success", report.summary, details || undefined);
    } catch (e) {
      onNotify("error", "Auto-resolve failed", String(e));
    } finally {
      setResolving(null);
    }
  };

  const handleFixIssue = async (issue: DiagnosticIssue) => {
    setFixingId(issue.id);
    try {
      const msg = await api.fixDiagnosticIssue(issue.id);
      await onRefreshAll();
      await loadDiagnostics();
      onNotify("success", `Fixed: ${issue.title}`, msg);
    } catch (e) {
      onNotify("error", `Failed fixing ${issue.title}`, String(e));
    } finally {
      setFixingId(null);
    }
  };

  const handleAutoFixAll = async () => {
    setFixingId("all");
    try {
      const results = await api.autoFixAllIssues();
      await onRefreshAll();
      await loadDiagnostics();
      if (results.length === 0) {
        onNotify("info", "Everything is healthy", "No issues needed repair.");
      } else {
        onNotify(
          "success",
          `Auto-Healed ${results.length} issue(s)`,
          results.join(" · ")
        );
      }
    } catch (e) {
      onNotify("error", "Auto-Fix All failed", String(e));
    } finally {
      setFixingId(null);
    }
  };

  return (
    <div className="space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold tracking-tight text-slate-900 dark:text-slate-50">
            Stack & Port Doctor
          </h1>
          <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
            Auto-resolve port conflicts, repair MariaDB/PostgreSQL crash locks, and fix classic XAMPP issues in 1 click.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {fixableIssues.length > 0 && (
            <button
              disabled={Boolean(fixingId) || Boolean(resolving)}
              onClick={() => void handleAutoFixAll()}
              className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg text-xs font-semibold bg-amber-500 hover:bg-amber-400 text-slate-950 transition cursor-pointer disabled:opacity-60 shadow-sm shadow-amber-500/20"
            >
              {fixingId === "all" ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
              ) : (
                <Sparkles className="w-3.5 h-3.5" />
              )}
              Auto-Fix All ({fixableIssues.length})
            </button>
          )}
          <button
            onClick={() => onNavigate("settings")}
            className="flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-medium bg-white dark:bg-slate-800/80 border border-slate-200 dark:border-slate-700 text-slate-700 dark:text-slate-200 hover:border-emerald-500/50 transition cursor-pointer"
          >
            <Settings className="w-3.5 h-3.5" />
            Change Ports
          </button>
          <button
            disabled={scanning || diagLoading}
            onClick={() => void handleScanAll()}
            className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg text-xs font-semibold bg-emerald-500 hover:bg-emerald-400 text-slate-950 transition cursor-pointer disabled:opacity-60"
          >
            <RefreshCw
              className={`w-3.5 h-3.5 ${scanning || diagLoading ? "animate-spin" : ""}`}
            />
            Scan All
          </button>
        </div>
      </div>

      {/* XAMPP / Stack Health Auto-Healer Grid */}
      <section className="space-y-2.5">
        <div className="flex items-center justify-between">
          <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-500">
            Stack Health &amp; XAMPP Problem Solver
          </h2>
          <span className="text-[11px] font-mono text-slate-500">
            {fixableIssues.length === 0
              ? "All checks healthy"
              : `${fixableIssues.length} issue(s) auto-fixable`}
          </span>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-2.5">
          {diagnostics.map((item) => {
            const isOk = item.severity === "ok";
            const isErr = item.severity === "error";
            const isBusy = fixingId === item.id || fixingId === "all";
            return (
              <div
                key={item.id}
                className={`p-3.5 rounded-xl border flex items-start justify-between gap-3 ${
                  isOk
                    ? "bg-white dark:bg-[#0F172A] border-slate-200 dark:border-slate-800/90"
                    : isErr
                    ? "bg-red-500/8 border-red-500/35"
                    : "bg-amber-500/8 border-amber-500/35"
                }`}
              >
                <div className="flex items-start gap-2.5 min-w-0">
                  {isOk ? (
                    <CheckCircle2 className="w-4 h-4 text-emerald-500 shrink-0 mt-0.5" />
                  ) : isErr ? (
                    <ShieldAlert className="w-4 h-4 text-red-500 shrink-0 mt-0.5" />
                  ) : (
                    <AlertTriangle className="w-4 h-4 text-amber-500 shrink-0 mt-0.5" />
                  )}
                  <div className="min-w-0">
                    <div className="text-xs font-semibold text-slate-900 dark:text-slate-100">
                      {item.title}
                    </div>
                    <p className="text-[11px] text-slate-500 dark:text-slate-400 mt-0.5 leading-snug">
                      {item.summary}
                    </p>
                  </div>
                </div>

                {!isOk && item.autoFixable && item.fixLabel && (
                  <button
                    disabled={Boolean(fixingId) || Boolean(resolving)}
                    onClick={() => void handleFixIssue(item)}
                    className={`flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-[11px] font-semibold transition cursor-pointer shrink-0 disabled:opacity-50 ${
                      isErr
                        ? "bg-red-500 hover:bg-red-400 text-white"
                        : "bg-amber-500 hover:bg-amber-400 text-slate-950"
                    }`}
                  >
                    {isBusy ? (
                      <Loader2 className="w-3 h-3 animate-spin" />
                    ) : (
                      <Wrench className="w-3 h-3" />
                    )}
                    {item.fixLabel}
                  </button>
                )}
              </div>
            );
          })}
        </div>
      </section>

      {/* Port Conflicts Banner & 1-Click Auto-Resolve */}
      {conflicts.length === 0 ? (
        <div className="p-4 rounded-xl bg-emerald-500/10 border border-emerald-500/25 flex items-center gap-3">
          <CheckCircle2 className="w-5 h-5 text-emerald-500 shrink-0" />
          <div>
            <div className="text-xs font-semibold text-emerald-700 dark:text-emerald-300">
              All DevDock target ports are clear
            </div>
            <div className="text-[11px] text-emerald-700/80 dark:text-emerald-200/70">
              No conflicting external applications detected on your configured HTTP, HTTPS, PHP, MariaDB, PostgreSQL, Redis, or Mailpit ports.
            </div>
          </div>
        </div>
      ) : (
        <div className="space-y-2.5">
          <div className="p-4 rounded-xl bg-red-500/10 border border-red-500/30 flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-3">
              <ShieldAlert className="w-5 h-5 text-red-500 shrink-0" />
              <div>
                <div className="text-xs font-semibold text-red-600 dark:text-red-300">
                  {conflicts.length} Port Conflict{conflicts.length > 1 ? "s" : ""} Detected
                </div>
                <div className="text-[11px] text-red-600/80 dark:text-red-200/70">
                  Use Auto-Resolve to stop blockers (or auto-shift ports blocked by Windows System/IIS PID 4).
                </div>
              </div>
            </div>

            <div className="flex items-center gap-2 shrink-0">
              <button
                disabled={Boolean(resolving)}
                onClick={() => void handleAutoResolve("shift_only")}
                className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium bg-white dark:bg-slate-900 border border-slate-300 dark:border-slate-700 text-slate-700 dark:text-slate-200 hover:border-sky-500/50 transition cursor-pointer disabled:opacity-50"
              >
                {resolving === "shift_only" ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : (
                  <ArrowRightLeft className="w-3.5 h-3.5" />
                )}
                Shift Ports Only
              </button>
              <button
                disabled={Boolean(resolving)}
                onClick={() => void handleAutoResolve("smart")}
                className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg text-xs font-semibold bg-red-500 hover:bg-red-400 text-white transition cursor-pointer disabled:opacity-50"
              >
                {resolving === "smart" ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : (
                  <Sparkles className="w-3.5 h-3.5" />
                )}
                Auto-Resolve All
              </button>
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
                {c.pid > 4 ? (
                  <button
                    onClick={() => onKillPid(c.pid, c.processName)}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold bg-red-500 hover:bg-red-400 text-white transition cursor-pointer shrink-0"
                  >
                    <Skull className="w-3.5 h-3.5" />
                    Kill PID
                  </button>
                ) : (
                  <button
                    disabled={Boolean(resolving)}
                    onClick={() => void handleAutoResolve("shift_only")}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold bg-amber-500 hover:bg-amber-400 text-slate-950 transition cursor-pointer shrink-0"
                  >
                    <ArrowRightLeft className="w-3.5 h-3.5" />
                    Auto-Shift
                  </button>
                )}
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
              : "bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-400"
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
                      {entry.pid > 4 && !entry.isDevdockManaged && (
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
