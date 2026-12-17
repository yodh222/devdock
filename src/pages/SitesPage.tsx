import { useMemo, useState } from "react";
import {
  Code2,
  ExternalLink,
  FolderOpen,
  FolderPlus,
  Globe,
  Lock,
  LockOpen,
  RefreshCw,
  Search,
  ShieldAlert,
  ShieldCheck,
  Terminal,
} from "lucide-react";
import type { SiteInfo, SslStatus } from "../types";

interface SitesPageProps {
  sites: SiteInfo[];
  sslStatus: SslStatus | null;
  projectsDir: string;
  domainSuffix: string;
  syncingHosts: boolean;
  onSyncHosts: () => void;
  onTrustCa: () => void;
  onToggleSiteSsl: (siteName: string, enable: boolean) => void;
  onOpenQuickCreate: () => void;
  onOpenExternal: (target: string) => void;
  onOpenVscode: (path: string) => void;
  onOpenTerminal: (dir: string) => void;
}

export function SitesPage({
  sites,
  sslStatus,
  projectsDir,
  domainSuffix,
  syncingHosts,
  onSyncHosts,
  onTrustCa,
  onToggleSiteSsl,
  onOpenQuickCreate,
  onOpenExternal,
  onOpenVscode,
  onOpenTerminal,
}: SitesPageProps) {
  const [query, setQuery] = useState("");

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return sites;
    return sites.filter(
      (s) =>
        s.name.toLowerCase().includes(q) ||
        s.domain.toLowerCase().includes(q) ||
        s.framework.toLowerCase().includes(q)
    );
  }, [query, sites]);

  const unsyncedCount = sites.filter((s) => !s.hostsSynced).length;

  return (
    <div className="space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold tracking-tight text-slate-900 dark:text-slate-50">
            Sites & Auto Virtual Hosts
          </h1>
          <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5 font-mono">
            Watching {projectsDir} → *.{domainSuffix.replace(/^\./, "")}
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            disabled={syncingHosts}
            onClick={onSyncHosts}
            className={`flex items-center gap-1.5 px-3.5 py-2 rounded-lg text-xs font-semibold transition cursor-pointer disabled:opacity-60 ${
              unsyncedCount > 0
                ? "bg-amber-500 hover:bg-amber-400 text-slate-950"
                : "bg-white dark:bg-slate-800/80 border border-slate-200 dark:border-slate-700 text-slate-700 dark:text-slate-200 hover:border-emerald-500/50"
            }`}
          >
            <RefreshCw
              className={`w-3.5 h-3.5 ${syncingHosts ? "animate-spin" : ""}`}
            />
            {unsyncedCount > 0
              ? `Sync ${unsyncedCount} Domain${unsyncedCount > 1 ? "s" : ""} to Hosts`
              : "Sync Hosts & VHosts"}
          </button>
          <button
            onClick={onOpenQuickCreate}
            className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg text-xs font-semibold bg-emerald-500 hover:bg-emerald-400 text-slate-950 transition cursor-pointer"
          >
            <FolderPlus className="w-3.5 h-3.5" />
            Quick Create App
          </button>
        </div>
      </div>

      {/* SSL Root CA Banner */}
      {sslStatus && !sslStatus.caTrusted && (
        <div className="p-4 rounded-xl bg-amber-500/10 border border-amber-500/25 flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            <ShieldAlert className="w-5 h-5 text-amber-500 shrink-0" />
            <div>
              <div className="text-xs font-semibold text-amber-700 dark:text-amber-300">
                Local SSL Root CA not yet trusted by Windows
              </div>
              <div className="text-[11px] text-amber-700/80 dark:text-amber-200/70">
                Click once to install DevDock&apos;s Root CA into your Windows User
                Trusted Store for green padlock HTTPS in Chrome & Edge (no admin
                required).
              </div>
            </div>
          </div>
          <button
            onClick={onTrustCa}
            className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg text-xs font-semibold bg-amber-500 hover:bg-amber-400 text-slate-950 transition cursor-pointer shrink-0"
          >
            <ShieldCheck className="w-3.5 h-3.5" />
            1-Click Trust Root CA
          </button>
        </div>
      )}

      {/* Search */}
      <div className="relative">
        <Search className="w-4 h-4 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2" />
        <input
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="Filter sites by name, domain, or framework..."
          className="w-full pl-9 pr-4 py-2 rounded-xl text-xs bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800 text-slate-900 dark:text-slate-100 placeholder:text-slate-400 focus:outline-none focus:border-emerald-500"
        />
      </div>

      {/* Sites List */}
      {filtered.length === 0 ? (
        <div className="p-12 rounded-2xl border border-dashed border-slate-300 dark:border-slate-800 text-center">
          <Globe className="w-8 h-8 text-slate-400 mx-auto mb-2" />
          <div className="text-sm font-medium text-slate-700 dark:text-slate-300">
            No projects found
          </div>
          <p className="text-xs text-slate-500 mt-1">
            Drop any folder into <span className="font-mono">{projectsDir}</span>{" "}
            or click Quick Create App.
          </p>
        </div>
      ) : (
        <div className="space-y-2.5">
          {filtered.map((site) => (
            <div
              key={site.name}
              className="p-4 rounded-xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800/90 flex flex-wrap items-center justify-between gap-4 hover:border-slate-300 dark:hover:border-slate-700 transition"
            >
              <div className="min-w-0 flex-1">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="text-sm font-semibold text-slate-900 dark:text-slate-100">
                    {site.name}
                  </span>
                  <span className="text-[10px] font-mono font-medium px-2 py-0.5 rounded-full bg-sky-500/12 text-sky-600 dark:text-sky-400 border border-sky-500/20">
                    {site.framework}
                  </span>
                  <span
                    className={`text-[10px] font-mono px-2 py-0.5 rounded-full ${
                      site.hostsSynced
                        ? "bg-emerald-500/12 text-emerald-600 dark:text-emerald-400"
                        : "bg-amber-500/12 text-amber-600 dark:text-amber-400"
                    }`}
                  >
                    {site.hostsSynced ? "hosts synced" : "needs hosts sync"}
                  </span>
                </div>

                <div className="flex flex-wrap items-center gap-3 mt-1.5 text-xs">
                  <button
                    onClick={() => onOpenExternal(site.url)}
                    className="font-mono text-emerald-600 dark:text-emerald-400 hover:underline flex items-center gap-1 cursor-pointer"
                  >
                    {site.sslEnabled ? (
                      <Lock className="w-3 h-3" />
                    ) : (
                      <LockOpen className="w-3 h-3 text-slate-400" />
                    )}
                    {site.url}
                  </button>
                  <span className="text-[11px] font-mono text-slate-400 truncate max-w-md">
                    {site.docRoot}
                  </span>
                </div>
              </div>

              <div className="flex items-center gap-1.5">
                <button
                  onClick={() => onToggleSiteSsl(site.name, !site.sslEnabled)}
                  title={site.sslEnabled ? "Disable HTTPS" : "Enable HTTPS"}
                  className={`px-2.5 py-1.5 rounded-lg text-[11px] font-medium border transition cursor-pointer flex items-center gap-1 ${
                    site.sslEnabled
                      ? "border-emerald-500/35 bg-emerald-500/10 text-emerald-600 dark:text-emerald-400"
                      : "border-slate-200 dark:border-slate-700 text-slate-500 hover:text-slate-700 dark:hover:text-slate-200"
                  }`}
                >
                  {site.sslEnabled ? (
                    <Lock className="w-3 h-3" />
                  ) : (
                    <LockOpen className="w-3 h-3" />
                  )}
                  SSL
                </button>

                <button
                  onClick={() => onOpenExternal(site.url)}
                  title="Open in Browser"
                  className="p-2 rounded-lg text-slate-500 hover:text-emerald-500 hover:bg-slate-100 dark:hover:bg-slate-800 transition cursor-pointer"
                >
                  <ExternalLink className="w-3.5 h-3.5" />
                </button>
                <button
                  onClick={() => onOpenVscode(site.path)}
                  title="Open in VS Code"
                  className="p-2 rounded-lg text-slate-500 hover:text-sky-500 hover:bg-slate-100 dark:hover:bg-slate-800 transition cursor-pointer"
                >
                  <Code2 className="w-3.5 h-3.5" />
                </button>
                <button
                  onClick={() => onOpenTerminal(site.path)}
                  title="Open Terminal Here"
                  className="p-2 rounded-lg text-slate-500 hover:text-purple-400 hover:bg-slate-100 dark:hover:bg-slate-800 transition cursor-pointer"
                >
                  <Terminal className="w-3.5 h-3.5" />
                </button>
                <button
                  onClick={() => onOpenExternal(site.path)}
                  title="Open Folder"
                  className="p-2 rounded-lg text-slate-500 hover:text-amber-500 hover:bg-slate-100 dark:hover:bg-slate-800 transition cursor-pointer"
                >
                  <FolderOpen className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
