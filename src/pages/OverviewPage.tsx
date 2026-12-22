import {
  ArrowUpRight,
  Database,
  Download,
  ExternalLink,
  FolderOpen,
  FolderPlus,
  Globe,
  Link2,
  Mail,
  Play,
  RefreshCw,
  RotateCw,
  Server,
  Sparkles,
  Square,
  Terminal,
} from "lucide-react";
import { formatUptime } from "../lib/api";
import type {
  AppConfig,
  DownloadProgressEvent,
  NavTab,
  RuntimeToolView,
  ServiceStatus,
  SiteInfo,
} from "../types";

interface OverviewPageProps {
  config: AppConfig | null;
  services: ServiceStatus[];
  runtimes: RuntimeToolView[];
  sites: SiteInfo[];
  downloads: Record<string, DownloadProgressEvent>;
  busyService: string | null;
  onStartService: (id: string) => void;
  onStopService: (id: string) => void;
  onRestartService: (id: string) => void;
  onSwitchVersion: (toolId: string, version: string) => void;
  onInstallRecommended: (toolId: string) => void;
  onQuickInstallStarterStack: () => void;
  onOpenTerminal: () => void;
  onOpenDbManager: () => void;
  onOpenLinkProject: () => void;
  onOpenSiteUrl: (url: string) => void;
  onOpenExternal: (target: string) => void;
  onSyncHosts: () => void;
  onOpenQuickCreate: () => void;
  onNavigate: (tab: NavTab) => void;
}

export function OverviewPage({
  config,
  services,
  runtimes,
  sites,
  downloads,
  busyService,
  onStartService,
  onStopService,
  onRestartService,
  onSwitchVersion,
  onInstallRecommended,
  onQuickInstallStarterStack,
  onOpenTerminal,
  onOpenDbManager,
  onOpenLinkProject,
  onOpenSiteUrl,
  onOpenExternal,
  onSyncHosts,
  onOpenQuickCreate,
  onNavigate,
}: OverviewPageProps) {
  const runningServices = services.filter((s) => s.running);
  const installedServices = services.filter((s) => s.installed);
  const updatesAvailable = runtimes.filter((r) => r.updateAvailable);
  const needsStarterStack = installedServices.length === 0;
  const activeDownloads = Object.values(downloads).filter(
    (d) => d.stage !== "done" && d.stage !== "error"
  );

  const quickSwitchTools = ["python", "php", "node", "mariadb"]
    .map((id) => runtimes.find((r) => r.id === id))
    .filter((r): r is RuntimeToolView => Boolean(r));

  return (
    <div className="space-y-6">
      {/* Header Row */}
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight text-slate-900 dark:text-slate-50">
            Workspace Overview
          </h1>
          <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
            {runningServices.length > 0
              ? `${runningServices.length} service${
                  runningServices.length > 1 ? "s" : ""
                } running · ${sites.length} local site${
                  sites.length !== 1 ? "s" : ""
                } ready`
              : "Everything is quiet. Start services or install a runtime in one click."}
          </p>
        </div>

        <div className="flex items-center gap-2">
          {updatesAvailable.length > 0 && (
            <button
              onClick={() => onNavigate("runtimes")}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium bg-amber-500/12 text-amber-600 dark:text-amber-400 border border-amber-500/25 hover:bg-amber-500/20 transition cursor-pointer"
            >
              <RefreshCw className="w-3.5 h-3.5" />
              {updatesAvailable.length} Update
              {updatesAvailable.length > 1 ? "s" : ""} Available
            </button>
          )}
          <button
            onClick={onOpenLinkProject}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold bg-sky-500 hover:bg-sky-400 text-slate-950 transition cursor-pointer"
          >
            <Link2 className="w-3.5 h-3.5" />
            Open Project
          </button>
          <button
            onClick={onOpenQuickCreate}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold bg-slate-900 dark:bg-slate-100 text-white dark:text-slate-950 hover:opacity-90 transition cursor-pointer"
          >
            <FolderPlus className="w-3.5 h-3.5" />
            New App
          </button>
        </div>
      </div>

      {/* First-Run One-Click Starter Stack Banner */}
      {needsStarterStack && (
        <div className="rounded-2xl p-5 bg-gradient-to-br from-emerald-500/10 via-sky-500/5 to-transparent border border-emerald-500/25 flex flex-wrap items-center justify-between gap-4">
          <div className="space-y-1 max-w-xl">
            <div className="inline-flex items-center gap-1.5 text-[11px] font-semibold text-emerald-600 dark:text-emerald-400 uppercase tracking-wider">
              <Sparkles className="w-3.5 h-3.5" />
              One-Click First Setup
            </div>
            <h2 className="text-base font-semibold text-slate-900 dark:text-white">
              Ready to install your local web stack?
            </h2>
            <p className="text-xs text-slate-600 dark:text-slate-400 leading-relaxed">
              Automatically download and configure <strong>Nginx</strong>,{" "}
              <strong>PHP 8.4</strong>, <strong>Composer</strong>, and{" "}
              <strong>Mailpit</strong> into your isolated DevDock AppData folder.
              You can add MariaDB, Redis, or Node.js anytime.
            </p>
          </div>
          <button
            onClick={onQuickInstallStarterStack}
            disabled={activeDownloads.length > 0}
            className="flex items-center gap-2 px-4 py-2.5 rounded-xl text-xs font-semibold bg-emerald-500 hover:bg-emerald-400 text-slate-950 shadow-md shadow-emerald-500/20 transition cursor-pointer disabled:opacity-60"
          >
            <Download className="w-4 h-4" />
            {activeDownloads.length > 0
              ? "Installing Stack..."
              : "1-Click Install Starter Stack"}
          </button>
        </div>
      )}

      {/* Active Downloads Strip */}
      {activeDownloads.length > 0 && (
        <div className="space-y-2">
          {activeDownloads.map((dl) => (
            <div
              key={`${dl.toolId}-${dl.version}`}
              className="p-3 rounded-xl bg-white dark:bg-[#0F172A] border border-sky-500/30 flex items-center justify-between gap-4"
            >
              <div className="min-w-0 flex-1">
                <div className="flex items-center justify-between text-xs mb-1.5">
                  <span className="font-semibold text-slate-800 dark:text-slate-100 capitalize">
                    {dl.toolId} {dl.version} ·{" "}
                    <span className="text-sky-500 font-normal">{dl.message}</span>
                  </span>
                  <span className="font-mono text-[11px] text-slate-500">
                    {dl.percent.toFixed(0)}%
                  </span>
                </div>
                <div className="h-1.5 rounded-full bg-slate-200 dark:bg-slate-800 overflow-hidden">
                  <div
                    className="h-full bg-emerald-500 transition-all duration-200"
                    style={{ width: `${Math.max(4, dl.percent)}%` }}
                  />
                </div>
              </div>
            </div>
          ))}
        </div>
      )}

      {/* Active Stack Inline Version Switcher */}
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
        {quickSwitchTools.map((tool) => (
          <div
            key={tool.id}
            className="p-3.5 rounded-xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800/90 flex flex-col justify-between gap-2"
          >
            <div className="flex items-center justify-between">
              <span className="text-[11px] font-medium uppercase tracking-wider text-slate-500 dark:text-slate-400">
                {tool.name}
              </span>
              {tool.updateAvailable && (
                <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-amber-500/15 text-amber-600 dark:text-amber-400">
                  Update
                </span>
              )}
            </div>

            {tool.installedVersions.length > 0 ? (
              <div className="flex items-center justify-between gap-2">
                <select
                  value={tool.activeVersion ?? ""}
                  onChange={(e) => onSwitchVersion(tool.id, e.target.value)}
                  className="w-full bg-slate-50 dark:bg-slate-900 border border-slate-200 dark:border-slate-700/80 rounded-lg px-2.5 py-1.5 text-xs font-mono font-medium text-slate-900 dark:text-slate-100 focus:outline-none focus:border-emerald-500 cursor-pointer"
                >
                  {tool.installedVersions.map((v) => (
                    <option key={v} value={v}>
                      v{v}
                    </option>
                  ))}
                </select>
              </div>
            ) : (
              <button
                onClick={() => onInstallRecommended(tool.id)}
                className="flex items-center justify-center gap-1.5 py-1.5 px-2.5 rounded-lg text-xs font-medium bg-slate-100 dark:bg-slate-800/80 hover:bg-emerald-500/15 hover:text-emerald-600 dark:hover:text-emerald-400 text-slate-600 dark:text-slate-300 transition cursor-pointer"
              >
                <Download className="w-3.5 h-3.5" />
                Install {tool.latestVersion}
              </button>
            )}
          </div>
        ))}
      </div>

      {/* Services Grid */}
      <div>
        <div className="flex items-center justify-between mb-3">
          <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400">
            Managed Services
          </h2>
          <button
            onClick={() => onNavigate("doctor")}
            className="text-xs text-slate-500 hover:text-emerald-500 transition flex items-center gap-1 cursor-pointer"
          >
            Inspect Ports
            <ArrowUpRight className="w-3.5 h-3.5" />
          </button>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-3">
          {services.map((svc) => {
            const isBusy = busyService === svc.id;
            return (
              <div
                key={svc.id}
                className={`p-4 rounded-xl border transition-all bg-white dark:bg-[#0F172A] ${
                  svc.running
                    ? "border-emerald-500/35 shadow-sm shadow-emerald-500/5"
                    : "border-slate-200 dark:border-slate-800/90"
                }`}
              >
                <div className="flex items-start justify-between gap-2">
                  <div className="flex items-center gap-2.5">
                    <div
                      className={`w-2.5 h-2.5 rounded-full shrink-0 ${
                        svc.running
                          ? "bg-emerald-500 status-pulse"
                          : svc.installed
                          ? "bg-slate-400 dark:bg-slate-600"
                          : "bg-slate-200 dark:bg-slate-800"
                      }`}
                    />
                    <div>
                      <div className="flex items-center gap-2">
                        <span className="text-sm font-semibold text-slate-900 dark:text-slate-100">
                          {svc.name}
                        </span>
                        {svc.version && (
                          <span className="text-[11px] font-mono text-slate-500 dark:text-slate-400">
                            {svc.version}
                          </span>
                        )}
                      </div>
                      <p className="text-[11px] text-slate-500 dark:text-slate-400 mt-0.5">
                        {svc.description}
                      </p>
                    </div>
                  </div>
                </div>

                {/* Telemetry Row */}
                <div className="mt-3.5 pt-3 border-t border-slate-100 dark:border-slate-800/80 flex items-center justify-between text-[11px] font-mono text-slate-500 dark:text-slate-400">
                  <div className="flex items-center gap-2.5">
                    <span className="px-1.5 py-0.5 rounded bg-slate-100 dark:bg-slate-800/90 text-slate-700 dark:text-slate-300">
                      :{svc.port}
                      {svc.extraPort ? ` / :${svc.extraPort}` : ""}
                    </span>
                    {svc.running && (
                      <>
                        {svc.memoryMb > 0 && <span>{svc.memoryMb} MB</span>}
                        {svc.uptimeSecs > 0 && (
                          <span>{formatUptime(svc.uptimeSecs)}</span>
                        )}
                      </>
                    )}
                  </div>

                  <div className="flex items-center gap-1">
                    {!svc.installed ? (
                      <button
                        onClick={() => onInstallRecommended(svc.id)}
                        className="flex items-center gap-1 px-2.5 py-1 rounded-md text-[11px] font-sans font-medium bg-emerald-500/12 text-emerald-600 dark:text-emerald-400 hover:bg-emerald-500/20 transition cursor-pointer"
                      >
                        <Download className="w-3 h-3" />
                        Install
                      </button>
                    ) : svc.running ? (
                      <>
                        {svc.id === "mailpit" && (
                          <button
                            onClick={() =>
                              onOpenExternal(`http://127.0.0.1:${svc.port}`)
                            }
                            title="Open Mailpit Web Inbox"
                            className="p-1.5 rounded-md text-sky-500 hover:bg-sky-500/15 transition cursor-pointer"
                          >
                            <ExternalLink className="w-3.5 h-3.5" />
                          </button>
                        )}
                        <button
                          disabled={isBusy}
                          onClick={() => onRestartService(svc.id)}
                          title="Restart"
                          className="p-1.5 rounded-md text-slate-500 hover:text-slate-900 dark:hover:text-white hover:bg-slate-100 dark:hover:bg-slate-800 transition cursor-pointer"
                        >
                          <RotateCw
                            className={`w-3.5 h-3.5 ${isBusy ? "animate-spin" : ""}`}
                          />
                        </button>
                        <button
                          disabled={isBusy}
                          onClick={() => onStopService(svc.id)}
                          title="Stop"
                          className="p-1.5 rounded-md text-red-500 hover:bg-red-500/15 transition cursor-pointer"
                        >
                          <Square className="w-3.5 h-3.5 fill-current" />
                        </button>
                      </>
                    ) : (
                      <button
                        disabled={isBusy}
                        onClick={() => onStartService(svc.id)}
                        className="flex items-center gap-1 px-2.5 py-1 rounded-md text-[11px] font-sans font-semibold bg-emerald-500/15 text-emerald-600 dark:text-emerald-400 hover:bg-emerald-500 hover:text-slate-950 transition cursor-pointer"
                      >
                        <Play className="w-3 h-3 fill-current" />
                        Start
                      </button>
                    )}
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      </div>

      {/* Quick Actions Dock */}
      <div>
        <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400 mb-3">
          Quick Actions
        </h2>
        <div className="grid grid-cols-2 md:grid-cols-5 gap-2.5">
          <button
            onClick={onOpenDbManager}
            className="p-3 rounded-xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800/90 hover:border-purple-500/50 text-left transition cursor-pointer"
          >
            <Database className="w-4 h-4 text-purple-400 mb-2" />
            <div className="text-xs font-semibold text-slate-800 dark:text-slate-100">
              Database (DBMS)
            </div>
            <div className="text-[11px] text-slate-500 mt-0.5">
              Adminer / phpMyAdmin
            </div>
          </button>

          <button
            onClick={onOpenTerminal}
            className="p-3 rounded-xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800/90 hover:border-emerald-500/50 text-left transition group cursor-pointer"
          >
            <Terminal className="w-4 h-4 text-emerald-500 mb-2" />
            <div className="text-xs font-semibold text-slate-800 dark:text-slate-100">
              Dev Terminal
            </div>
            <div className="text-[11px] text-slate-500 mt-0.5">
              Live Shim PATH
            </div>
          </button>

          <button
            onClick={() =>
              config && onOpenExternal(config.projectsDir)
            }
            className="p-3 rounded-xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800/90 hover:border-sky-500/50 text-left transition cursor-pointer"
          >
            <FolderOpen className="w-4 h-4 text-sky-500 mb-2" />
            <div className="text-xs font-semibold text-slate-800 dark:text-slate-100">
              Projects Root
            </div>
            <div className="text-[11px] text-slate-500 mt-0.5 truncate font-mono">
              {config?.projectsDir ?? "www"}
            </div>
          </button>

          <button
            onClick={() =>
              onOpenExternal(
                `http://127.0.0.1:${config?.ports.mailpitHttp ?? 8025}`
              )
            }
            className="p-3 rounded-xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800/90 hover:border-pink-500/50 text-left transition cursor-pointer"
          >
            <Mail className="w-4 h-4 text-pink-400 mb-2" />
            <div className="text-xs font-semibold text-slate-800 dark:text-slate-100">
              Mailpit Inbox
            </div>
            <div className="text-[11px] text-slate-500 mt-0.5 font-mono">
              localhost:{config?.ports.mailpitHttp ?? 8025}
            </div>
          </button>

          <button
            onClick={onSyncHosts}
            className="p-3 rounded-xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800/90 hover:border-amber-500/50 text-left transition cursor-pointer"
          >
            <Globe className="w-4 h-4 text-amber-400 mb-2" />
            <div className="text-xs font-semibold text-slate-800 dark:text-slate-100">
              Sync Hosts & VHosts
            </div>
            <div className="text-[11px] text-slate-500 mt-0.5">
              Update *.{config?.domainSuffix ?? "test"}
            </div>
          </button>
        </div>
      </div>

      {/* Recent Sites Preview */}
      {sites.length > 0 && (
        <div>
          <div className="flex items-center justify-between mb-3">
            <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400">
              Local Sites ({sites.length})
            </h2>
            <button
              onClick={() => onNavigate("sites")}
              className="text-xs text-slate-500 hover:text-emerald-500 transition flex items-center gap-1 cursor-pointer"
            >
              Manage All
              <ArrowUpRight className="w-3.5 h-3.5" />
            </button>
          </div>
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-2.5">
            {sites.slice(0, 6).map((site) => (
              <div
                key={site.domain}
                className="p-3 rounded-xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800/90 flex items-center justify-between gap-2"
              >
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <Server className="w-3.5 h-3.5 text-slate-400 shrink-0" />
                    <span className="text-xs font-semibold text-slate-900 dark:text-slate-100 truncate">
                      {site.name}
                    </span>
                    <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-slate-100 dark:bg-slate-800 text-slate-500 dark:text-slate-400">
                      {site.framework}
                    </span>
                  </div>
                  <div className="text-[11px] font-mono text-emerald-600 dark:text-emerald-400 truncate mt-1">
                    {site.url}
                  </div>
                </div>
                <button
                  onClick={() => onOpenSiteUrl(site.url)}
                  title={`Open ${site.url} (auto-starts web server)`}
                  className="p-1.5 rounded-lg text-slate-400 hover:text-emerald-500 hover:bg-emerald-500/10 transition cursor-pointer shrink-0"
                >
                  <ExternalLink className="w-3.5 h-3.5" />
                </button>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
