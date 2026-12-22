import { useMemo, useState } from "react";
import {
  ArrowUpCircle,
  Check,
  Download,
  ExternalLink,
  RefreshCw,
  Search,
  Trash2,
} from "lucide-react";
import type { DownloadProgressEvent, RuntimeToolView } from "../types";

interface RuntimesPageProps {
  runtimes: RuntimeToolView[];
  downloads: Record<string, DownloadProgressEvent>;
  checkingUpdates: boolean;
  onCheckUpdates: () => void;
  onInstall: (toolId: string, version: string) => void;
  onSwitch: (toolId: string, version: string) => void;
  onUninstall: (toolId: string, version: string) => void;
  onOpenExternal: (url: string) => void;
}

const CATEGORIES = [
  { id: "all", label: "All" },
  { id: "web", label: "Web Servers" },
  { id: "language", label: "Languages" },
  { id: "database", label: "Database" },
  { id: "dbms", label: "DBMS" },
  { id: "cache", label: "Cache" },
  { id: "tools", label: "Dev Tools" },
];

export function RuntimesPage({
  runtimes,
  downloads,
  checkingUpdates,
  onCheckUpdates,
  onInstall,
  onSwitch,
  onUninstall,
  onOpenExternal,
}: RuntimesPageProps) {
  const [category, setCategory] = useState("all");
  const [query, setQuery] = useState("");
  const [selectedVersions, setSelectedVersions] = useState<
    Record<string, string>
  >({});

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return runtimes.filter((r) => {
      if (category !== "all" && r.category !== category) return false;
      if (!q) return true;
      return (
        r.name.toLowerCase().includes(q) ||
        r.description.toLowerCase().includes(q) ||
        r.id.toLowerCase().includes(q)
      );
    });
  }, [category, query, runtimes]);

  const updatable = runtimes.filter((r) => r.updateAvailable && r.latestVersion);
  const hasActiveDownloads = Object.values(downloads).some(
    (d) => d.stage !== "done" && d.stage !== "error"
  );

  const handleUpdateAll = () => {
    for (const r of updatable) {
      if (!r.latestVersion) continue;
      const key = `${r.id}:${r.latestVersion}`;
      const existing = downloads[key];
      if (existing && existing.stage !== "done" && existing.stage !== "error") {
        continue;
      }
      onInstall(r.id, r.latestVersion);
    }
  };

  return (
    <div className="space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold tracking-tight text-slate-900 dark:text-slate-50">
            Runtimes & Updates
          </h1>
          <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
            1-click install, switch versions, or update to the latest official release.
          </p>
        </div>

        <div className="flex items-center gap-2">
          {updatable.length > 0 && (
            <button
              disabled={hasActiveDownloads}
              onClick={handleUpdateAll}
              className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg text-xs font-semibold bg-emerald-500 hover:bg-emerald-400 text-slate-950 transition cursor-pointer disabled:opacity-50"
            >
              <ArrowUpCircle className="w-3.5 h-3.5" />
              {hasActiveDownloads ? "Updating..." : `Update All (${updatable.length})`}
            </button>
          )}
          <button
            disabled={checkingUpdates}
            onClick={onCheckUpdates}
            className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg text-xs font-medium bg-white dark:bg-slate-800/80 border border-slate-200 dark:border-slate-700 text-slate-700 dark:text-slate-200 hover:border-emerald-500/50 transition cursor-pointer disabled:opacity-60"
          >
            <RefreshCw
              className={`w-3.5 h-3.5 ${checkingUpdates ? "animate-spin" : ""}`}
            />
            {checkingUpdates ? "Checking..." : "Check Upstream Updates"}
          </button>
        </div>
      </div>

      {/* Category Pills + Search */}
      <div className="flex flex-wrap items-center justify-between gap-2.5">
        <div className="flex flex-wrap items-center gap-1.5">
          {CATEGORIES.map((c) => (
            <button
              key={c.id}
              onClick={() => setCategory(c.id)}
              className={`px-3 py-1.5 rounded-lg text-xs font-medium transition cursor-pointer ${
                category === c.id
                  ? "bg-slate-900 dark:bg-slate-100 text-white dark:text-slate-950"
                  : "bg-white dark:bg-[#0F172A] text-slate-600 dark:text-slate-400 border border-slate-200 dark:border-slate-800 hover:border-slate-300 dark:hover:border-slate-700"
              }`}
            >
              {c.label}
            </button>
          ))}
        </div>

        <div className="relative w-64">
          <Search className="w-3.5 h-3.5 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2" />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search 18+ tools (php, bun, go, pma...)"
            className="w-full pl-8 pr-3 py-1.5 rounded-lg text-xs bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800 text-slate-900 dark:text-slate-100 focus:outline-none focus:border-emerald-500"
          />
        </div>
      </div>

      {/* Runtime Cards */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-3.5">
        {filtered.map((tool) => {
          const chosenVersion =
            selectedVersions[tool.id] ?? tool.releases[0]?.version ?? "";
          const chosenRelease = tool.releases.find(
            (r) => r.version === chosenVersion
          );
          const alreadyInstalledChosen =
            tool.installedVersions.includes(chosenVersion);

          const activeDl = Object.values(downloads).find(
            (d) =>
              d.toolId === tool.id &&
              d.stage !== "done" &&
              d.stage !== "error"
          );

          return (
            <div
              key={tool.id}
              className="p-4 rounded-xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800/90 flex flex-col justify-between gap-4"
            >
              <div>
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <div className="flex items-center gap-2">
                      <h3 className="text-sm font-semibold text-slate-900 dark:text-slate-100">
                        {tool.name}
                      </h3>
                      {tool.activeVersion ? (
                        <span className="text-[11px] font-mono px-2 py-0.5 rounded-full bg-emerald-500/12 text-emerald-600 dark:text-emerald-400 border border-emerald-500/25">
                          v{tool.activeVersion}
                        </span>
                      ) : (
                        <span className="text-[11px] font-mono px-2 py-0.5 rounded-full bg-slate-100 dark:bg-slate-800 text-slate-500">
                          Not installed
                        </span>
                      )}
                    </div>
                    <p className="text-xs text-slate-500 dark:text-slate-400 mt-1 leading-relaxed">
                      {tool.description}
                    </p>
                  </div>
                  <button
                    onClick={() => onOpenExternal(tool.homepage)}
                    title={`Visit ${tool.homepage}`}
                    className="p-1.5 rounded-md text-slate-400 hover:text-slate-700 dark:hover:text-slate-200 cursor-pointer shrink-0"
                  >
                    <ExternalLink className="w-3.5 h-3.5" />
                  </button>
                </div>

                {/* One-click Update Banner inside Card */}
                {tool.updateAvailable && tool.latestVersion && !activeDl && (
                  <div className="mt-3 p-2.5 rounded-lg bg-amber-500/10 border border-amber-500/25 flex items-center justify-between gap-2">
                    <span className="text-xs text-amber-700 dark:text-amber-300 font-medium">
                      Newer release{" "}
                      <strong className="font-mono">v{tool.latestVersion}</strong>{" "}
                      available
                    </span>
                    <button
                      onClick={() => onInstall(tool.id, tool.latestVersion!)}
                      className="flex items-center gap-1 px-2.5 py-1 rounded-md text-[11px] font-semibold bg-amber-500 hover:bg-amber-400 text-slate-950 transition cursor-pointer"
                    >
                      <ArrowUpCircle className="w-3.5 h-3.5" />
                      1-Click Update
                    </button>
                  </div>
                )}

                {/* Live Download Progress */}
                {activeDl && (
                  <div className="mt-3 p-2.5 rounded-lg bg-sky-500/10 border border-sky-500/25">
                    <div className="flex items-center justify-between text-[11px] mb-1.5">
                      <span className="text-sky-600 dark:text-sky-300 font-medium">
                        {activeDl.message}
                      </span>
                      <span className="font-mono text-slate-500">
                        {activeDl.percent.toFixed(0)}%
                      </span>
                    </div>
                    <div className="h-1.5 rounded-full bg-slate-200 dark:bg-slate-800 overflow-hidden">
                      <div
                        className="h-full bg-emerald-500 transition-all duration-200"
                        style={{ width: `${Math.max(4, activeDl.percent)}%` }}
                      />
                    </div>
                  </div>
                )}

                {/* Installed Versions Switcher Chips */}
                {tool.installedVersions.length > 0 && (
                  <div className="mt-3">
                    <div className="text-[10px] font-semibold uppercase tracking-wider text-slate-400 mb-1.5">
                      Installed Versions (Click to Switch)
                    </div>
                    <div className="flex flex-wrap gap-1.5">
                      {tool.installedVersions.map((ver) => {
                        const isActive = tool.activeVersion === ver;
                        return (
                          <div
                            key={ver}
                            className={`inline-flex items-center rounded-lg border text-xs font-mono overflow-hidden ${
                              isActive
                                ? "border-emerald-500/40 bg-emerald-500/12 text-emerald-600 dark:text-emerald-300"
                                : "border-slate-200 dark:border-slate-700/80 bg-slate-50 dark:bg-slate-900 text-slate-700 dark:text-slate-300"
                            }`}
                          >
                            <button
                              onClick={() => !isActive && onSwitch(tool.id, ver)}
                              className="px-2.5 py-1 flex items-center gap-1 hover:opacity-80 cursor-pointer"
                            >
                              {isActive && <Check className="w-3 h-3" />}
                              v{ver}
                            </button>
                            <button
                              onClick={() => onUninstall(tool.id, ver)}
                              title={`Uninstall ${tool.name} ${ver}`}
                              className="px-1.5 py-1 border-l border-inherit text-slate-400 hover:text-red-500 hover:bg-red-500/10 transition cursor-pointer"
                            >
                              <Trash2 className="w-3 h-3" />
                            </button>
                          </div>
                        );
                      })}
                    </div>
                  </div>
                )}
              </div>

              {/* Install Release Bar */}
              <div className="pt-3 border-t border-slate-100 dark:border-slate-800/80 flex items-center gap-2">
                <select
                  value={chosenVersion}
                  onChange={(e) =>
                    setSelectedVersions((prev) => ({
                      ...prev,
                      [tool.id]: e.target.value,
                    }))
                  }
                  className="flex-1 bg-slate-50 dark:bg-slate-900 border border-slate-200 dark:border-slate-700/80 rounded-lg px-2.5 py-1.5 text-xs font-mono text-slate-800 dark:text-slate-200 focus:outline-none focus:border-emerald-500 cursor-pointer"
                >
                  {tool.releases.map((rel) => (
                    <option key={rel.version} value={rel.version}>
                      {rel.label} ({rel.sizeHint})
                    </option>
                  ))}
                </select>
                <button
                  disabled={Boolean(activeDl) || !chosenRelease}
                  onClick={() => onInstall(tool.id, chosenVersion)}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold bg-slate-900 dark:bg-slate-100 text-white dark:text-slate-950 hover:opacity-90 transition cursor-pointer disabled:opacity-50 shrink-0"
                >
                  <Download className="w-3.5 h-3.5" />
                  {alreadyInstalledChosen ? "Reinstall" : "Install"}
                </button>
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
