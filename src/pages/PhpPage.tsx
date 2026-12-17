import { useEffect, useMemo, useState } from "react";
import {
  Download,
  ExternalLink,
  Save,
  Search,
  SlidersHorizontal,
} from "lucide-react";
import { api } from "../lib/api";
import type { PhpExtension, PhpIniSettings, RuntimeToolView } from "../types";

interface PhpPageProps {
  phpRuntime: RuntimeToolView | undefined;
  onSwitchPhp: (version: string) => void;
  onInstallPhp: () => void;
  onOpenExternal: (path: string) => void;
  onNotify: (type: "success" | "error" | "info", title: string, detail?: string) => void;
}

export function PhpPage({
  phpRuntime,
  onSwitchPhp,
  onInstallPhp,
  onOpenExternal,
  onNotify,
}: PhpPageProps) {
  const [extensions, setExtensions] = useState<PhpExtension[]>([]);
  const [ini, setIni] = useState<PhpIniSettings | null>(null);
  const [query, setQuery] = useState("");
  const [filterMode, setFilterMode] = useState<"all" | "enabled" | "disabled">("all");
  const [savingIni, setSavingIni] = useState(false);

  const loadPhpData = async () => {
    if (!phpRuntime?.activeVersion) {
      setExtensions([]);
      setIni(null);
      return;
    }
    try {
      const [exts, iniSettings] = await Promise.all([
        api.getPhpExtensions(),
        api.getPhpIniSettings(),
      ]);
      setExtensions(exts);
      setIni(iniSettings);
    } catch (e) {
      onNotify("error", "Failed to read PHP configuration", String(e));
    }
  };

  useEffect(() => {
    void loadPhpData();
  }, [phpRuntime?.activeVersion]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return extensions.filter((ext) => {
      if (filterMode === "enabled" && !ext.enabled) return false;
      if (filterMode === "disabled" && ext.enabled) return false;
      if (!q) return true;
      return (
        ext.name.toLowerCase().includes(q) ||
        ext.description.toLowerCase().includes(q)
      );
    });
  }, [extensions, filterMode, query]);

  const handleToggle = async (ext: PhpExtension) => {
    const next = !ext.enabled;
    setExtensions((prev) =>
      prev.map((x) => (x.name === ext.name ? { ...x, enabled: next } : x))
    );
    try {
      await api.togglePhpExtension(ext.name, next);
      onNotify(
        "success",
        `${next ? "Enabled" : "Disabled"} php_${ext.name}`,
        "php.ini updated & PHP-CGI reloaded."
      );
    } catch (e) {
      onNotify("error", `Could not toggle ${ext.name}`, String(e));
      void loadPhpData();
    }
  };

  const handleSaveIni = async () => {
    if (!ini) return;
    setSavingIni(true);
    try {
      await api.savePhpIniSettings(ini);
      onNotify("success", "Saved php.ini tuning", "PHP-CGI automatically reloaded.");
    } catch (e) {
      onNotify("error", "Failed to save php.ini", String(e));
    } finally {
      setSavingIni(false);
    }
  };

  if (!phpRuntime?.activeVersion) {
    return (
      <div className="p-12 rounded-2xl border border-dashed border-slate-300 dark:border-slate-800 text-center space-y-3">
        <SlidersHorizontal className="w-8 h-8 text-slate-400 mx-auto" />
        <h2 className="text-base font-semibold text-slate-800 dark:text-slate-100">
          No PHP Runtime Installed
        </h2>
        <p className="text-xs text-slate-500 max-w-md mx-auto">
          Install PHP with 1 click to manage extensions, switch versions
          instantly, and tune <code className="font-mono">php.ini</code>.
        </p>
        <button
          onClick={onInstallPhp}
          className="inline-flex items-center gap-2 px-4 py-2 rounded-xl text-xs font-semibold bg-emerald-500 hover:bg-emerald-400 text-slate-950 transition cursor-pointer"
        >
          <Download className="w-4 h-4" />
          Install PHP {phpRuntime?.latestVersion ?? "8.4"}
        </button>
      </div>
    );
  }

  return (
    <div className="space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold tracking-tight text-slate-900 dark:text-slate-50">
            PHP & Extensions
          </h1>
          <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
            Toggle extensions or tune php.ini with instant auto-reload.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <select
            value={phpRuntime.activeVersion}
            onChange={(e) => onSwitchPhp(e.target.value)}
            className="bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-700 rounded-lg px-3 py-1.5 text-xs font-mono font-semibold text-slate-900 dark:text-slate-100 cursor-pointer"
          >
            {phpRuntime.installedVersions.map((v) => (
              <option key={v} value={v}>
                PHP v{v}
              </option>
            ))}
          </select>

          {ini?.iniPath && (
            <button
              onClick={() => onOpenExternal(ini.iniPath)}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium bg-white dark:bg-slate-800/80 border border-slate-200 dark:border-slate-700 text-slate-700 dark:text-slate-200 hover:border-emerald-500/50 transition cursor-pointer"
            >
              <ExternalLink className="w-3.5 h-3.5" />
              Edit php.ini
            </button>
          )}
        </div>
      </div>

      {/* Quick php.ini Tuning Card */}
      {ini && (
        <div className="p-4 rounded-xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800/90 space-y-3">
          <div className="flex items-center justify-between">
            <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400">
              Quick php.ini Limits
            </h2>
            <button
              disabled={savingIni}
              onClick={handleSaveIni}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold bg-emerald-500 hover:bg-emerald-400 text-slate-950 transition cursor-pointer disabled:opacity-50"
            >
              <Save className="w-3.5 h-3.5" />
              {savingIni ? "Saving..." : "Save & Reload"}
            </button>
          </div>
          <div className="grid grid-cols-2 md:grid-cols-5 gap-3">
            {[
              { key: "memoryLimit", label: "memory_limit" },
              { key: "uploadMaxFilesize", label: "upload_max_filesize" },
              { key: "postMaxSize", label: "post_max_size" },
              { key: "maxExecutionTime", label: "max_execution_time" },
              { key: "displayErrors", label: "display_errors" },
            ].map((field) => (
              <div key={field.key}>
                <label className="block text-[11px] font-mono text-slate-500 mb-1">
                  {field.label}
                </label>
                <input
                  value={ini[field.key as keyof PhpIniSettings]}
                  onChange={(e) =>
                    setIni({ ...ini, [field.key]: e.target.value })
                  }
                  className="w-full px-2.5 py-1.5 rounded-lg text-xs font-mono bg-slate-50 dark:bg-slate-900 border border-slate-200 dark:border-slate-700/80 text-slate-900 dark:text-slate-100 focus:outline-none focus:border-emerald-500"
                />
              </div>
            ))}
          </div>
        </div>
      )}

      {/* Search & Filter */}
      <div className="flex flex-wrap items-center gap-2">
        <div className="relative flex-1 min-w-[200px]">
          <Search className="w-4 h-4 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2" />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search PHP extensions (curl, gd, intl, pdo_mysql, zip...)"
            className="w-full pl-9 pr-4 py-2 rounded-xl text-xs bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800 text-slate-900 dark:text-slate-100 placeholder:text-slate-400 focus:outline-none focus:border-emerald-500"
          />
        </div>
        <div className="flex items-center gap-1">
          {(["all", "enabled", "disabled"] as const).map((m) => (
            <button
              key={m}
              onClick={() => setFilterMode(m)}
              className={`px-3 py-2 rounded-lg text-xs font-medium capitalize transition cursor-pointer ${
                filterMode === m
                  ? "bg-slate-900 dark:bg-slate-100 text-white dark:text-slate-950"
                  : "bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800 text-slate-500"
              }`}
            >
              {m}
            </button>
          ))}
        </div>
      </div>

      {/* Extensions Grid */}
      <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-2.5">
        {filtered.map((ext) => (
          <button
            key={ext.name}
            onClick={() => handleToggle(ext)}
            className={`p-3.5 rounded-xl border text-left transition flex items-start justify-between gap-3 cursor-pointer ${
              ext.enabled
                ? "bg-emerald-500/8 border-emerald-500/35"
                : "bg-white dark:bg-[#0F172A] border-slate-200 dark:border-slate-800/90 hover:border-slate-300 dark:hover:border-slate-700"
            }`}
          >
            <div className="min-w-0">
              <div className="text-xs font-mono font-semibold text-slate-900 dark:text-slate-100">
                {ext.name}
              </div>
              <div className="text-[11px] text-slate-500 dark:text-slate-400 mt-0.5 leading-snug">
                {ext.description}
              </div>
            </div>
            <div
              className={`w-9 h-5 rounded-full p-0.5 transition-colors shrink-0 mt-0.5 ${
                ext.enabled ? "bg-emerald-500" : "bg-slate-300 dark:bg-slate-700"
              }`}
            >
              <div
                className={`w-4 h-4 rounded-full bg-white shadow transition-transform ${
                  ext.enabled ? "translate-x-4" : "translate-x-0"
                }`}
              />
            </div>
          </button>
        ))}
      </div>
    </div>
  );
}
