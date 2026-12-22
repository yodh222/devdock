import { useEffect, useState } from "react";
import {
  CheckCircle2,
  Download,
  ExternalLink,
  FolderOpen,
  Moon,
  RefreshCw,
  Save,
  ShieldCheck,
  Sparkles,
  Sun,
  TerminalSquare,
} from "lucide-react";
import { api, formatBytes } from "../lib/api";
import type {
  AppConfig,
  AppUpdateInfo,
  AppUpdateProgressEvent,
  SslStatus,
  SystemTelemetry,
} from "../types";

interface SettingsPageProps {
  config: AppConfig;
  appDataPath: string;
  appVersion: string;
  appUpdate: AppUpdateInfo | null;
  appUpdateProgress: AppUpdateProgressEvent | null;
  checkingAppUpdate: boolean;
  installingAppUpdate: boolean;
  telemetry: SystemTelemetry | null;
  sslStatus: SslStatus | null;
  onSaveConfig: (next: AppConfig) => Promise<void>;
  onSyncPath: (enable: boolean) => Promise<void>;
  onTrustCa: () => Promise<void>;
  onCheckAppUpdate: () => Promise<void>;
  onInstallAppUpdate: () => Promise<void>;
  onOpenExternal: (path: string) => void;
}

export function SettingsPage({
  config,
  appDataPath,
  appVersion,
  appUpdate,
  appUpdateProgress,
  checkingAppUpdate,
  installingAppUpdate,
  telemetry,
  sslStatus,
  onSaveConfig,
  onSyncPath,
  onTrustCa,
  onCheckAppUpdate,
  onInstallAppUpdate,
  onOpenExternal,
}: SettingsPageProps) {
  const [draft, setDraft] = useState<AppConfig>(config);
  const [saving, setSaving] = useState(false);

  // Keep draft synchronized when external config changes (e.g. runtime switch or linked sites)
  useEffect(() => {
    setDraft(config);
  }, [config]);

  const handleBrowse = async () => {
    const picked = await api.pickFolder(draft.projectsDir);
    if (picked) {
      setDraft({ ...draft, projectsDir: picked });
    }
  };

  const handleSave = async () => {
    setSaving(true);
    try {
      await onSaveConfig({
        ...draft,
        projectsDir: draft.projectsDir.trim(),
        domainSuffix: draft.domainSuffix.trim().replace(/^\.+/, ""),
      });
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="space-y-5 max-w-3xl">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold tracking-tight text-slate-900 dark:text-slate-50">
            Settings & Environment
          </h1>
          <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
            Configure your AppData-managed stack, project root, ports, and Windows integration.
          </p>
        </div>

        <button
          disabled={saving}
          onClick={handleSave}
          className="flex items-center gap-1.5 px-4 py-2 rounded-lg text-xs font-semibold bg-emerald-500 hover:bg-emerald-400 text-slate-950 transition cursor-pointer disabled:opacity-60"
        >
          <Save className="w-3.5 h-3.5" />
          {saving ? "Saving..." : "Save Changes"}
        </button>
      </div>

      {/* Directories */}
      <section className="p-4 rounded-xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800/90 space-y-4">
        <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-500">
          Directories & Domains
        </h2>

        <div>
          <label className="block text-xs font-medium text-slate-700 dark:text-slate-300 mb-1.5">
            Projects Root Directory (Auto-scanned for Virtual Hosts)
          </label>
          <div className="flex gap-2">
            <input
              value={draft.projectsDir}
              onChange={(e) =>
                setDraft({ ...draft, projectsDir: e.target.value })
              }
              className="flex-1 px-3 py-2 rounded-lg text-xs font-mono bg-slate-50 dark:bg-slate-900 border border-slate-200 dark:border-slate-700 text-slate-900 dark:text-slate-100 focus:outline-none focus:border-emerald-500"
            />
            <button
              type="button"
              onClick={handleBrowse}
              className="px-3 py-2 rounded-lg text-xs font-medium bg-slate-100 dark:bg-slate-800 hover:bg-slate-200 dark:hover:bg-slate-700 text-slate-700 dark:text-slate-200 transition cursor-pointer"
            >
              Browse
            </button>
          </div>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
          <div>
            <label className="block text-xs font-medium text-slate-700 dark:text-slate-300 mb-1.5">
              Local Domain Suffix
            </label>
            <input
              value={draft.domainSuffix}
              onChange={(e) =>
                setDraft({
                  ...draft,
                  domainSuffix: e.target.value.replace(/[^a-zA-Z0-9-]/g, ""),
                })
              }
              placeholder="test"
              className="w-full px-3 py-2 rounded-lg text-xs font-mono bg-slate-50 dark:bg-slate-900 border border-slate-200 dark:border-slate-700 text-slate-900 dark:text-slate-100 focus:outline-none focus:border-emerald-500"
            />
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-700 dark:text-slate-300 mb-1.5">
              Default Web Server
            </label>
            <select
              value={draft.activeWebServer}
              onChange={(e) =>
                setDraft({ ...draft, activeWebServer: e.target.value })
              }
              className="w-full px-3 py-2 rounded-lg text-xs font-mono bg-slate-50 dark:bg-slate-900 border border-slate-200 dark:border-slate-700 text-slate-900 dark:text-slate-100 cursor-pointer"
            >
              <option value="nginx">Nginx (Recommended)</option>
              <option value="apache">Apache HTTP</option>
            </select>
          </div>
        </div>

        <div className="flex items-center justify-between pt-2 border-t border-slate-100 dark:border-slate-800/70">
          <div>
            <div className="text-xs font-medium text-slate-700 dark:text-slate-200">
              Managed AppData Storage
            </div>
            <div className="text-[11px] font-mono text-slate-500 mt-0.5">
              {appDataPath}
            </div>
          </div>
          <button
            type="button"
            onClick={() => onOpenExternal(appDataPath)}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium bg-slate-100 dark:bg-slate-800 hover:bg-slate-200 dark:hover:bg-slate-700 text-slate-700 dark:text-slate-200 transition cursor-pointer"
          >
            <FolderOpen className="w-3.5 h-3.5" />
            Open Folder
          </button>
        </div>
      </section>

      {/* One-Click Windows Integrations */}
      <section className="p-4 rounded-xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800/90 space-y-3">
        <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-500">
          1-Click Windows Integration
        </h2>

        <div className="flex flex-wrap items-center justify-between gap-3 p-3 rounded-lg bg-slate-50 dark:bg-slate-900/70 border border-slate-200/70 dark:border-slate-800">
          <div className="flex items-center gap-3">
            <TerminalSquare className="w-4 h-4 text-emerald-500 shrink-0" />
            <div>
              <div className="text-xs font-semibold text-slate-800 dark:text-slate-100">
                Windows User PATH Sync
              </div>
              <div className="text-[11px] text-slate-500">
                Expose active PHP, Composer, Node, npm, and MariaDB CLI globally in any terminal.
              </div>
            </div>
          </div>
          <button
            onClick={() => onSyncPath(!telemetry?.pathSynced)}
            className={`px-3 py-1.5 rounded-lg text-xs font-semibold transition cursor-pointer ${
              telemetry?.pathSynced
                ? "bg-red-500/12 text-red-500 hover:bg-red-500/20"
                : "bg-emerald-500 hover:bg-emerald-400 text-slate-950"
            }`}
          >
            {telemetry?.pathSynced ? "Remove from PATH" : "Add to Windows PATH"}
          </button>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3 p-3 rounded-lg bg-slate-50 dark:bg-slate-900/70 border border-slate-200/70 dark:border-slate-800">
          <div className="flex items-center gap-3">
            <ShieldCheck className="w-4 h-4 text-sky-500 shrink-0" />
            <div>
              <div className="text-xs font-semibold text-slate-800 dark:text-slate-100">
                Local HTTPS Root Certificate
              </div>
              <div className="text-[11px] text-slate-500">
                {sslStatus?.caTrusted
                  ? "Trusted in Windows User Root Store — HTTPS works with zero browser warnings."
                  : "Install DevDock's local Root CA so https://*.test loads with a green padlock."}
              </div>
            </div>
          </div>
          <button
            onClick={onTrustCa}
            className="px-3 py-1.5 rounded-lg text-xs font-semibold bg-sky-500/15 text-sky-600 dark:text-sky-400 hover:bg-sky-500/25 transition cursor-pointer"
          >
            {sslStatus?.caTrusted ? "Re-trust Root CA" : "Trust Root CA"}
          </button>
        </div>
      </section>

      {/* Ports */}
      <section className="p-4 rounded-xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800/90 space-y-3">
        <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-500">
          Service Ports
        </h2>
        <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
          {(
            [
              ["http", "HTTP"],
              ["https", "HTTPS"],
              ["phpCgi", "PHP-CGI"],
              ["mariadb", "MariaDB"],
              ["postgres", "PostgreSQL"],
              ["redis", "Redis"],
              ["adminer", "Adminer UI"],
              ["phpmyadmin", "phpMyAdmin"],
              ["mailpitHttp", "Mailpit UI"],
              ["mailpitSmtp", "Mailpit SMTP"],
            ] as const
          ).map(([key, label]) => (
            <div key={key}>
              <label className="block text-[11px] font-mono text-slate-500 mb-1">
                {label}
              </label>
              <input
                type="number"
                min={1}
                max={65535}
                value={draft.ports[key]}
                onChange={(e) => {
                  const raw = parseInt(e.target.value, 10);
                  const clamped = Number.isFinite(raw)
                    ? Math.max(1, Math.min(65535, raw))
                    : 1;
                  setDraft({
                    ...draft,
                    ports: {
                      ...draft.ports,
                      [key]: clamped,
                    },
                  });
                }}
                className="w-full px-2.5 py-1.5 rounded-lg text-xs font-mono bg-slate-50 dark:bg-slate-900 border border-slate-200 dark:border-slate-700 text-slate-900 dark:text-slate-100 focus:outline-none focus:border-emerald-500"
              />
            </div>
          ))}
        </div>
      </section>

      {/* Behavior & Appearance */}
      <section className="p-4 rounded-xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800/90 space-y-3">
        <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-500">
          Behavior & Appearance
        </h2>

        <div className="flex items-center justify-between py-1">
          <span className="text-xs font-medium text-slate-700 dark:text-slate-200">
            Color Theme
          </span>
          <div className="flex items-center gap-1 bg-slate-100 dark:bg-slate-900 p-1 rounded-lg">
            <button
              type="button"
              onClick={() => setDraft({ ...draft, theme: "dark" })}
              className={`flex items-center gap-1.5 px-2.5 py-1 rounded-md text-xs font-medium cursor-pointer ${
                draft.theme === "dark"
                  ? "bg-slate-800 text-white"
                  : "text-slate-500"
              }`}
            >
              <Moon className="w-3.5 h-3.5" />
              Dark
            </button>
            <button
              type="button"
              onClick={() => setDraft({ ...draft, theme: "light" })}
              className={`flex items-center gap-1.5 px-2.5 py-1 rounded-md text-xs font-medium cursor-pointer ${
                draft.theme === "light"
                  ? "bg-white text-slate-900 shadow-xs"
                  : "text-slate-500"
              }`}
            >
              <Sun className="w-3.5 h-3.5" />
              Light
            </button>
          </div>
        </div>

        {(
          [
            ["autoVhosts", "Auto-generate Virtual Hosts for project folders"],
            ["autoSsl", "Enable local HTTPS SSL certificates by default"],
            ["launchAtStartup", "Launch DevDock automatically when Windows starts"],
            ["autoStartServices", "Automatically start services when DevDock opens"],
            ["autoResolveConflicts", "Auto-resolve port conflicts & stale locks before starting services"],
            ["minimizeToTray", "Minimize to Windows System Tray on window close"],
          ] as const
        ).map(([key, label]) => (
          <label
            key={key}
            className="flex items-center justify-between py-1.5 cursor-pointer"
          >
            <span className="text-xs text-slate-700 dark:text-slate-300">
              {label}
            </span>
            <input
              type="checkbox"
              checked={Boolean(draft[key])}
              onChange={(e) =>
                setDraft({ ...draft, [key]: e.target.checked })
              }
              className="w-4 h-4 accent-emerald-500 rounded cursor-pointer"
            />
          </label>
        ))}
      </section>

      {/* Application Updates (Auto vs Manual) */}
      <section className="p-4 rounded-xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800/90 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-500">
              DevDock Version & Updates
            </h2>
            <p className="text-[11px] text-slate-500 mt-0.5">
              Current version:{" "}
              <span className="font-mono font-semibold text-slate-700 dark:text-slate-200">
                v{appVersion || "1.3.0"}
              </span>
            </p>
          </div>
          <button
            type="button"
            disabled={checkingAppUpdate || installingAppUpdate}
            onClick={() => void onCheckAppUpdate()}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium bg-slate-100 dark:bg-slate-800 hover:bg-slate-200 dark:hover:bg-slate-700 text-slate-700 dark:text-slate-200 transition cursor-pointer disabled:opacity-50"
          >
            <RefreshCw
              className={`w-3.5 h-3.5 ${checkingAppUpdate ? "animate-spin" : ""}`}
            />
            {checkingAppUpdate ? "Checking..." : "Check for Updates"}
          </button>
        </div>

        {/* Update Mode Selector */}
        <div className="flex flex-wrap items-center justify-between gap-3 p-3 rounded-lg bg-slate-50 dark:bg-slate-900/70 border border-slate-200/70 dark:border-slate-800">
          <div>
            <div className="text-xs font-semibold text-slate-800 dark:text-slate-100">
              Update Mode
            </div>
            <div className="text-[11px] text-slate-500 mt-0.5">
              {draft.updateMode === "auto"
                ? "Automatic — DevDock checks GitHub Releases on startup and downloads/installs updates automatically."
                : "Manual — DevDock only installs updates when you explicitly click Download & Install."}
            </div>
          </div>
          <div className="flex items-center gap-1 bg-slate-200/70 dark:bg-slate-950 p-1 rounded-lg shrink-0">
            <button
              type="button"
              onClick={() =>
                setDraft({
                  ...draft,
                  updateMode: "auto",
                  autoCheckUpdates: true,
                })
              }
              className={`px-3 py-1.5 rounded-md text-xs font-semibold transition cursor-pointer ${
                draft.updateMode === "auto"
                  ? "bg-emerald-500 text-slate-950 shadow-xs"
                  : "text-slate-500 hover:text-slate-800 dark:hover:text-slate-200"
              }`}
            >
              Automatic
            </button>
            <button
              type="button"
              onClick={() => setDraft({ ...draft, updateMode: "manual" })}
              className={`px-3 py-1.5 rounded-md text-xs font-semibold transition cursor-pointer ${
                draft.updateMode !== "auto"
                  ? "bg-slate-800 dark:bg-slate-100 text-white dark:text-slate-950 shadow-xs"
                  : "text-slate-500 hover:text-slate-800 dark:hover:text-slate-200"
              }`}
            >
              Manual
            </button>
          </div>
        </div>

        <label className="flex items-center justify-between py-1 cursor-pointer">
          <span className="text-xs text-slate-700 dark:text-slate-300">
            Check for new DevDock versions automatically on startup
          </span>
          <input
            type="checkbox"
            checked={draft.updateMode === "auto" ? true : Boolean(draft.autoCheckUpdates)}
            disabled={draft.updateMode === "auto"}
            onChange={(e) =>
              setDraft({ ...draft, autoCheckUpdates: e.target.checked })
            }
            className="w-4 h-4 accent-emerald-500 rounded cursor-pointer disabled:opacity-60"
          />
        </label>

        {/* Update Status Card */}
        {appUpdate && (
          <div
            className={`p-3.5 rounded-xl border space-y-2.5 ${
              appUpdate.updateAvailable
                ? "bg-emerald-500/8 border-emerald-500/35"
                : "bg-slate-50 dark:bg-slate-900/60 border-slate-200 dark:border-slate-800"
            }`}
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                {appUpdate.updateAvailable ? (
                  <Sparkles className="w-4 h-4 text-emerald-500 shrink-0" />
                ) : (
                  <CheckCircle2 className="w-4 h-4 text-emerald-500 shrink-0" />
                )}
                <div>
                  <div className="text-xs font-semibold text-slate-900 dark:text-slate-100">
                    {appUpdate.updateAvailable
                      ? `New Version Available: v${appUpdate.latestVersion}`
                      : `DevDock v${appUpdate.currentVersion} is up to date`}
                  </div>
                  {appUpdate.assetName && appUpdate.updateAvailable && (
                    <div className="text-[11px] font-mono text-slate-500">
                      {appUpdate.assetName}
                      {appUpdate.assetSizeBytes > 0
                        ? ` (${formatBytes(appUpdate.assetSizeBytes)})`
                        : ""}
                    </div>
                  )}
                </div>
              </div>

              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => onOpenExternal(appUpdate.releaseUrl)}
                  className="flex items-center gap-1 px-2.5 py-1.5 rounded-lg text-[11px] font-medium bg-white dark:bg-slate-800 border border-slate-200 dark:border-slate-700 text-slate-700 dark:text-slate-200 hover:border-sky-500/50 transition cursor-pointer"
                >
                  <ExternalLink className="w-3 h-3" />
                  Release Notes
                </button>
                {appUpdate.updateAvailable && (
                  <button
                    type="button"
                    disabled={installingAppUpdate}
                    onClick={() => void onInstallAppUpdate()}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold bg-emerald-500 hover:bg-emerald-400 text-slate-950 transition cursor-pointer disabled:opacity-50"
                  >
                    <Download className="w-3.5 h-3.5" />
                    {installingAppUpdate
                      ? "Updating..."
                      : appUpdate.downloadUrl
                      ? `Update to v${appUpdate.latestVersion}`
                      : "Download on GitHub"}
                  </button>
                )}
              </div>
            </div>

            {appUpdate.updateAvailable && appUpdate.releaseNotes && (
              <p className="text-[11px] text-slate-600 dark:text-slate-400 whitespace-pre-line line-clamp-4 bg-white/60 dark:bg-slate-950/60 p-2.5 rounded-lg border border-slate-200/70 dark:border-slate-800/80 font-mono">
                {appUpdate.releaseNotes}
              </p>
            )}

            {appUpdateProgress && (
              <div className="space-y-1">
                <div className="flex items-center justify-between text-[11px] font-mono text-slate-600 dark:text-slate-300">
                  <span>{appUpdateProgress.message}</span>
                  <span>{appUpdateProgress.percent.toFixed(0)}%</span>
                </div>
                <div className="h-1.5 w-full rounded-full bg-slate-200 dark:bg-slate-800 overflow-hidden">
                  <div
                    className="h-full bg-emerald-500 transition-all duration-200"
                    style={{ width: `${Math.min(100, appUpdateProgress.percent)}%` }}
                  />
                </div>
              </div>
            )}
          </div>
        )}
      </section>
    </div>
  );
}
