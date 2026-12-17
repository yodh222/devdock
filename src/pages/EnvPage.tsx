import { useEffect, useMemo, useState } from "react";
import {
  ArrowDown,
  ArrowUp,
  CheckCircle2,
  FolderOpen,
  FolderPlus,
  Plus,
  RefreshCw,
  Search,
  TerminalSquare,
  Trash2,
  Zap,
} from "lucide-react";
import { api } from "../lib/api";
import type { EnvOverview, RuntimeToolView } from "../types";

interface EnvPageProps {
  runtimes: RuntimeToolView[];
  onSwitchVersion: (toolId: string, version: string) => Promise<void>;
  onSyncPath: (enable: boolean) => Promise<void>;
  onOpenExternal: (path: string) => void;
  onNotify: (type: "success" | "error" | "info", title: string, detail?: string) => void;
}

export function EnvPage({
  runtimes,
  onSwitchVersion,
  onSyncPath,
  onOpenExternal,
  onNotify,
}: EnvPageProps) {
  const [overview, setOverview] = useState<EnvOverview | null>(null);
  const [subTab, setSubTab] = useState<"shims" | "path" | "vars">("shims");
  const [loading, setLoading] = useState(false);
  const [query, setQuery] = useState("");

  // Add/Edit Env Var form
  const [newVarName, setNewVarName] = useState("");
  const [newVarValue, setNewVarValue] = useState("");
  const [newPathInput, setNewPathInput] = useState("");

  const loadEnv = async () => {
    setLoading(true);
    try {
      const data = await api.getEnvOverview();
      setOverview(data);
    } catch (e) {
      onNotify("error", "Failed to read Windows Environment", String(e));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void loadEnv();
  }, [runtimes]);

  const handleToggleShims = async () => {
    if (!overview) return;
    await onSyncPath(!overview.shimsInPath);
    await loadEnv();
  };

  const handlePinShimsFirst = async () => {
    await onSyncPath(true);
    await loadEnv();
  };

  const handleRegenerateShims = async () => {
    try {
      const list = await api.regenerateShims();
      await loadEnv();
      onNotify("success", "Shims regenerated", `${list.length} active CLI shims refreshed.`);
    } catch (e) {
      onNotify("error", "Failed to regenerate shims", String(e));
    }
  };

  const handleSwitchHere = async (toolId: string, version: string) => {
    await onSwitchVersion(toolId, version);
    await loadEnv();
  };

  const handleSaveVar = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newVarName.trim()) return;
    try {
      await api.setUserEnvVar(newVarName.trim(), newVarValue);
      setNewVarName("");
      setNewVarValue("");
      await loadEnv();
      onNotify(
        "success",
        `Saved ${newVarName.trim()}`,
        "Written to HKCU\\Environment & broadcast to Windows."
      );
    } catch (e) {
      onNotify("error", "Could not save variable", String(e));
    }
  };

  const handleDeleteVar = async (name: string) => {
    try {
      await api.deleteUserEnvVar(name);
      await loadEnv();
      onNotify("info", `Deleted ${name}`);
    } catch (e) {
      onNotify("error", `Could not delete ${name}`, String(e));
    }
  };

  const handleAddPath = async (dirToAdd?: string) => {
    if (!overview) return;
    const raw = (dirToAdd ?? newPathInput).trim();
    if (!raw) return;
    const next = [...overview.pathEntries.map((p) => p.path), raw];
    try {
      await api.updateUserPathEntries(next);
      setNewPathInput("");
      await loadEnv();
      onNotify("success", "Added to Windows User PATH", raw);
    } catch (e) {
      onNotify("error", "Failed updating PATH", String(e));
    }
  };

  const handleBrowsePath = async () => {
    const picked = await api.pickFolder();
    if (picked) {
      await handleAddPath(picked);
    }
  };

  const handleMovePath = async (index: number, delta: -1 | 1) => {
    if (!overview) return;
    const list = overview.pathEntries.map((p) => p.path);
    const target = index + delta;
    if (target < 0 || target >= list.length) return;
    [list[index], list[target]] = [list[target], list[index]];
    try {
      await api.updateUserPathEntries(list);
      await loadEnv();
    } catch (e) {
      onNotify("error", "Failed reordering PATH", String(e));
    }
  };

  const handleRemovePath = async (index: number) => {
    if (!overview) return;
    const list = overview.pathEntries.map((p) => p.path);
    const removed = list.splice(index, 1)[0];
    try {
      await api.updateUserPathEntries(list);
      await loadEnv();
      onNotify("info", "Removed from User PATH", removed);
    } catch (e) {
      onNotify("error", "Failed updating PATH", String(e));
    }
  };

  const runtimeMap = useMemo(() => {
    const m: Record<string, RuntimeToolView> = {};
    for (const r of runtimes) m[r.id] = r;
    return m;
  }, [runtimes]);

  const filteredShims = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = overview?.shims ?? [];
    if (!q) return list;
    return list.filter(
      (s) =>
        s.command.toLowerCase().includes(q) ||
        s.toolId.toLowerCase().includes(q) ||
        s.version.toLowerCase().includes(q)
    );
  }, [overview?.shims, query]);

  const filteredVars = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = overview?.userVars ?? [];
    if (!q) return list;
    return list.filter(
      (v) =>
        v.name.toLowerCase().includes(q) || v.value.toLowerCase().includes(q)
    );
  }, [overview?.userVars, query]);

  return (
    <div className="space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold tracking-tight text-slate-900 dark:text-slate-50">
            Env & Auto-Shim PATH
          </h1>
          <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
            Centralized Windows PATH & environment manager — switch Python, PHP, or Node in DevDock and every terminal updates immediately.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={handleRegenerateShims}
            className="flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-medium bg-white dark:bg-slate-800/80 border border-slate-200 dark:border-slate-700 text-slate-700 dark:text-slate-200 hover:border-emerald-500/50 transition cursor-pointer"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
            Rebuild Shims
          </button>
          {overview && (
            <button
              onClick={() => onOpenExternal(overview.shimsDir)}
              className="flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-medium bg-white dark:bg-slate-800/80 border border-slate-200 dark:border-slate-700 text-slate-700 dark:text-slate-200 hover:border-sky-500/50 transition cursor-pointer"
            >
              <FolderOpen className="w-3.5 h-3.5" />
              Shims Dir
            </button>
          )}
        </div>
      </div>

      {/* Auto-Shim PATH Hero Status Card */}
      {overview && (
        <div
          className={`p-4 rounded-2xl border flex flex-wrap items-center justify-between gap-4 ${
            overview.shimsInPath
              ? "bg-emerald-500/8 border-emerald-500/30"
              : "bg-amber-500/8 border-amber-500/30"
          }`}
        >
          <div className="flex items-start gap-3 max-w-2xl">
            <div
              className={`p-2 rounded-xl mt-0.5 ${
                overview.shimsInPath
                  ? "bg-emerald-500/15 text-emerald-500"
                  : "bg-amber-500/15 text-amber-500"
              }`}
            >
              {overview.shimsInPath ? (
                <Zap className="w-5 h-5" />
              ) : (
                <TerminalSquare className="w-5 h-5" />
              )}
            </div>
            <div>
              <div className="flex flex-wrap items-center gap-2">
                <span className="text-sm font-semibold text-slate-900 dark:text-slate-100">
                  {overview.shimsInPath
                    ? "Auto-Shim PATH Active"
                    : "Auto-Shim PATH Not Yet Enabled"}
                </span>
                {overview.shimsInPath && (
                  <span className="text-[10px] font-mono px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-600 dark:text-emerald-400">
                    {overview.shimsIsFirst ? "Priority #1" : "In User PATH"}
                  </span>
                )}
              </div>
              <p className="text-xs text-slate-600 dark:text-slate-400 mt-1 leading-relaxed">
                {overview.shimsInPath ? (
                  <>
                    Every open PowerShell, CMD, VS Code, or Git Bash terminal resolves{" "}
                    <code className="font-mono text-emerald-600 dark:text-emerald-400">
                      python
                    </code>
                    ,{" "}
                    <code className="font-mono text-emerald-600 dark:text-emerald-400">
                      php
                    </code>
                    ,{" "}
                    <code className="font-mono text-emerald-600 dark:text-emerald-400">
                      node
                    </code>
                    , and{" "}
                    <code className="font-mono text-emerald-600 dark:text-emerald-400">
                      composer
                    </code>{" "}
                    through <span className="font-mono">{overview.shimsDir}</span>.
                    Switch a version in DevDock and it applies instantly without restarting terminals.
                  </>
                ) : (
                  <>
                    Click once to pin{" "}
                    <span className="font-mono">{overview.shimsDir}</span> at position
                    #1 of your Windows User PATH. After opening a terminal once, future
                    version switches in DevDock take effect live with zero terminal restart.
                  </>
                )}
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2 shrink-0">
            {overview.shimsInPath && !overview.shimsIsFirst && (
              <button
                onClick={handlePinShimsFirst}
                className="px-3 py-2 rounded-lg text-xs font-semibold bg-amber-500 hover:bg-amber-400 text-slate-950 transition cursor-pointer"
              >
                Move to #1
              </button>
            )}
            <button
              onClick={handleToggleShims}
              className={`px-4 py-2 rounded-lg text-xs font-semibold transition cursor-pointer ${
                overview.shimsInPath
                  ? "bg-white dark:bg-slate-900 border border-red-500/30 text-red-500 hover:bg-red-500/10"
                  : "bg-emerald-500 hover:bg-emerald-400 text-slate-950 shadow-sm shadow-emerald-500/20"
              }`}
            >
              {overview.shimsInPath
                ? "Disable Auto-Shim PATH"
                : "1-Click Enable Auto-Shim PATH"}
            </button>
          </div>
        </div>
      )}

      {/* Sub-Tabs */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-1.5">
          {[
            {
              id: "shims" as const,
              label: `Active Shims (${overview?.shims.length ?? 0})`,
            },
            {
              id: "path" as const,
              label: `Windows User PATH (${overview?.pathEntries.length ?? 0})`,
            },
            {
              id: "vars" as const,
              label: `Env Variables (${overview?.userVars.length ?? 0})`,
            },
          ].map((t) => (
            <button
              key={t.id}
              onClick={() => {
                setSubTab(t.id);
                setQuery("");
              }}
              className={`px-3 py-1.5 rounded-lg text-xs font-medium transition cursor-pointer ${
                subTab === t.id
                  ? "bg-slate-900 dark:bg-slate-100 text-white dark:text-slate-950"
                  : "bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-400 hover:border-slate-300 dark:hover:border-slate-700"
              }`}
            >
              {t.label}
            </button>
          ))}
        </div>

        {subTab !== "path" && (
          <div className="relative w-64">
            <Search className="w-3.5 h-3.5 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2" />
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={
                subTab === "shims" ? "Filter commands..." : "Filter variables..."
              }
              className="w-full pl-8 pr-3 py-1.5 rounded-lg text-xs bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800 text-slate-900 dark:text-slate-100 focus:outline-none focus:border-emerald-500"
            />
          </div>
        )}
      </div>

      {/* TAB 1: Active Shims */}
      {subTab === "shims" && (
        <div className="rounded-xl border border-slate-200 dark:border-slate-800/90 bg-white dark:bg-[#0F172A] overflow-hidden">
          {filteredShims.length === 0 ? (
            <div className="p-10 text-center text-xs text-slate-500">
              No active CLI shims yet. Install Python, PHP, Node.js, or Composer in{" "}
              <strong>Runtimes</strong> and DevDock automatically generates shims here.
            </div>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs">
                <thead>
                  <tr className="border-b border-slate-200 dark:border-slate-800 text-[11px] font-semibold uppercase tracking-wider text-slate-500">
                    <th className="py-2.5 px-4">Command</th>
                    <th className="py-2.5 px-4">Runtime</th>
                    <th className="py-2.5 px-4">Active Version (Live Switch)</th>
                    <th className="py-2.5 px-4">Resolved Target Binary</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100 dark:divide-slate-800/70">
                  {filteredShims.map((shim) => {
                    const rt = runtimeMap[shim.toolId];
                    const hasMultiple = (rt?.installedVersions.length ?? 0) > 1;
                    return (
                      <tr
                        key={shim.command}
                        className="hover:bg-slate-50 dark:hover:bg-slate-800/40 transition"
                      >
                        <td className="py-2.5 px-4 font-mono font-semibold text-emerald-600 dark:text-emerald-400">
                          {shim.command}
                        </td>
                        <td className="py-2.5 px-4 text-slate-700 dark:text-slate-300 capitalize">
                          {rt?.name ?? shim.toolId}
                        </td>
                        <td className="py-2.5 px-4">
                          {hasMultiple && rt ? (
                            <select
                              value={shim.version}
                              onChange={(e) =>
                                void handleSwitchHere(shim.toolId, e.target.value)
                              }
                              className="bg-slate-50 dark:bg-slate-900 border border-emerald-500/40 rounded-md px-2 py-1 text-[11px] font-mono text-slate-900 dark:text-slate-100 cursor-pointer focus:outline-none"
                            >
                              {rt.installedVersions.map((v) => (
                                <option key={v} value={v}>
                                  v{v}
                                </option>
                              ))}
                            </select>
                          ) : (
                            <span className="font-mono text-[11px] px-2 py-0.5 rounded bg-slate-100 dark:bg-slate-800 text-slate-700 dark:text-slate-300">
                              v{shim.version}
                            </span>
                          )}
                        </td>
                        <td className="py-2.5 px-4 font-mono text-[11px] text-slate-500 truncate max-w-md">
                          {shim.targetPath}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </div>
      )}

      {/* TAB 2: Windows User PATH Priority List */}
      {subTab === "path" && overview && (
        <div className="space-y-3">
          <div className="flex gap-2">
            <input
              value={newPathInput}
              onChange={(e) => setNewPathInput(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && void handleAddPath()}
              placeholder="Add a custom directory to Windows User PATH..."
              className="flex-1 px-3 py-2 rounded-xl text-xs font-mono bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800 text-slate-900 dark:text-slate-100 focus:outline-none focus:border-emerald-500"
            />
            <button
              onClick={handleBrowsePath}
              className="flex items-center gap-1.5 px-3 py-2 rounded-xl text-xs font-medium bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800 text-slate-700 dark:text-slate-200 hover:border-sky-500/50 transition cursor-pointer"
            >
              <FolderPlus className="w-3.5 h-3.5" />
              Browse
            </button>
            <button
              onClick={() => void handleAddPath()}
              className="flex items-center gap-1.5 px-3.5 py-2 rounded-xl text-xs font-semibold bg-emerald-500 hover:bg-emerald-400 text-slate-950 transition cursor-pointer"
            >
              <Plus className="w-3.5 h-3.5" />
              Add PATH
            </button>
          </div>

          <div className="rounded-xl border border-slate-200 dark:border-slate-800/90 bg-white dark:bg-[#0F172A] divide-y divide-slate-100 dark:divide-slate-800/70">
            {overview.pathEntries.map((entry, idx) => (
              <div
                key={`${entry.path}-${idx}`}
                className={`px-4 py-2.5 flex items-center justify-between gap-3 text-xs ${
                  entry.isDevdockShims ? "bg-emerald-500/5" : ""
                }`}
              >
                <div className="flex items-center gap-3 min-w-0">
                  <span className="font-mono text-[10px] w-6 text-slate-400 shrink-0">
                    #{idx + 1}
                  </span>
                  <span className="font-mono text-slate-800 dark:text-slate-200 truncate">
                    {entry.path}
                  </span>
                  {entry.isDevdockShims && (
                    <span className="inline-flex items-center gap-1 text-[10px] font-mono px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-600 dark:text-emerald-400 shrink-0">
                      <CheckCircle2 className="w-3 h-3" />
                      DevDock Shims
                    </span>
                  )}
                  {!entry.exists && (
                    <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-amber-500/15 text-amber-500 shrink-0">
                      missing
                    </span>
                  )}
                </div>

                <div className="flex items-center gap-1 shrink-0">
                  <button
                    disabled={idx === 0}
                    onClick={() => void handleMovePath(idx, -1)}
                    title="Increase Priority"
                    className="p-1.5 rounded-md text-slate-400 hover:text-slate-800 dark:hover:text-slate-100 hover:bg-slate-100 dark:hover:bg-slate-800 disabled:opacity-30 cursor-pointer"
                  >
                    <ArrowUp className="w-3.5 h-3.5" />
                  </button>
                  <button
                    disabled={idx === overview.pathEntries.length - 1}
                    onClick={() => void handleMovePath(idx, 1)}
                    title="Decrease Priority"
                    className="p-1.5 rounded-md text-slate-400 hover:text-slate-800 dark:hover:text-slate-100 hover:bg-slate-100 dark:hover:bg-slate-800 disabled:opacity-30 cursor-pointer"
                  >
                    <ArrowDown className="w-3.5 h-3.5" />
                  </button>
                  <button
                    onClick={() => void handleRemovePath(idx)}
                    title="Remove Entry"
                    className="p-1.5 rounded-md text-slate-400 hover:text-red-500 hover:bg-red-500/10 cursor-pointer"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* TAB 3: Custom User Environment Variables */}
      {subTab === "vars" && (
        <div className="space-y-3">
          <form
            onSubmit={handleSaveVar}
            className="grid grid-cols-1 sm:grid-cols-12 gap-2 p-3 rounded-xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800/90"
          >
            <input
              value={newVarName}
              onChange={(e) => setNewVarName(e.target.value)}
              placeholder="VARIABLE_NAME (e.g. JAVA_HOME)"
              className="sm:col-span-4 px-3 py-2 rounded-lg text-xs font-mono bg-slate-50 dark:bg-slate-900 border border-slate-200 dark:border-slate-700 text-slate-900 dark:text-slate-100 focus:outline-none focus:border-emerald-500"
            />
            <input
              value={newVarValue}
              onChange={(e) => setNewVarValue(e.target.value)}
              placeholder="Value"
              className="sm:col-span-6 px-3 py-2 rounded-lg text-xs font-mono bg-slate-50 dark:bg-slate-900 border border-slate-200 dark:border-slate-700 text-slate-900 dark:text-slate-100 focus:outline-none focus:border-emerald-500"
            />
            <button
              type="submit"
              disabled={!newVarName.trim()}
              className="sm:col-span-2 flex items-center justify-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold bg-emerald-500 hover:bg-emerald-400 text-slate-950 disabled:opacity-50 transition cursor-pointer"
            >
              <Plus className="w-3.5 h-3.5" />
              Save Var
            </button>
          </form>

          <div className="rounded-xl border border-slate-200 dark:border-slate-800/90 bg-white dark:bg-[#0F172A] overflow-hidden">
            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs">
                <thead>
                  <tr className="border-b border-slate-200 dark:border-slate-800 text-[11px] font-semibold uppercase tracking-wider text-slate-500">
                    <th className="py-2.5 px-4">Variable</th>
                    <th className="py-2.5 px-4">Value</th>
                    <th className="py-2.5 px-4 text-right">Actions</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100 dark:divide-slate-800/70">
                  {filteredVars.map((v) => (
                    <tr
                      key={v.name}
                      className="hover:bg-slate-50 dark:hover:bg-slate-800/40 transition"
                    >
                      <td className="py-2.5 px-4 font-mono font-semibold text-slate-900 dark:text-slate-100">
                        {v.name}
                      </td>
                      <td className="py-2.5 px-4 font-mono text-[11px] text-slate-500 dark:text-slate-400 max-w-md truncate">
                        {v.value}
                      </td>
                      <td className="py-2.5 px-4 text-right whitespace-nowrap">
                        <button
                          onClick={() => {
                            setNewVarName(v.name);
                            setNewVarValue(v.value);
                          }}
                          className="px-2 py-1 rounded text-[11px] text-sky-500 hover:bg-sky-500/10 mr-1 cursor-pointer"
                        >
                          Edit
                        </button>
                        <button
                          onClick={() => void handleDeleteVar(v.name)}
                          className="px-2 py-1 rounded text-[11px] text-red-500 hover:bg-red-500/10 cursor-pointer"
                        >
                          Delete
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
