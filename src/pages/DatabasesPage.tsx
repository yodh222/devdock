import { useCallback, useEffect, useState } from "react";
import {
  Archive,
  Database,
  Download,
  ExternalLink,
  FolderOpen,
  History,
  Loader2,
  Play,
  Plus,
  RefreshCw,
  RotateCcw,
  Trash2,
  Upload,
} from "lucide-react";
import { api, formatBytes } from "../lib/api";
import type { BackupFileInfo, DatabaseInfo, ServiceStatus } from "../types";

type DbEngine = "mariadb" | "postgres";

interface DatabasesPageProps {
  mariadbService: ServiceStatus | undefined;
  postgresService: ServiceStatus | undefined;
  onStartService: (serviceId: string) => Promise<void>;
  onInstallRuntime: (toolId: string) => void;
  onOpenDbManager: () => void;
  onOpenExternal: (target: string) => void;
  onNotify: (type: "success" | "error" | "info", title: string, detail?: string) => void;
}

export function DatabasesPage({
  mariadbService,
  postgresService,
  onStartService,
  onInstallRuntime,
  onOpenDbManager,
  onOpenExternal,
  onNotify,
}: DatabasesPageProps) {
  const [engine, setEngine] = useState<DbEngine>("mariadb");
  const [databases, setDatabases] = useState<DatabaseInfo[]>([]);
  const [backups, setBackups] = useState<BackupFileInfo[]>([]);
  const [backupsDir, setBackupsDir] = useState("");
  const [loading, setLoading] = useState(false);
  const [newDbName, setNewDbName] = useState("");
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [confirmDrop, setConfirmDrop] = useState<string | null>(null);
  const [showSystem, setShowSystem] = useState(false);

  const activeService = engine === "postgres" ? postgresService : mariadbService;
  const engineLabel = engine === "postgres" ? "PostgreSQL" : "MariaDB / MySQL";

  const loadAll = useCallback(async () => {
    setLoading(true);
    try {
      const [bks, bDir] = await Promise.all([
        api.listDbBackups(),
        api.getBackupsDir(),
      ]);
      setBackups(bks);
      setBackupsDir(bDir);

      if (activeService?.running) {
        const dbs = await api.listDatabases(engine);
        setDatabases(dbs);
      } else {
        setDatabases([]);
      }
    } catch (e) {
      onNotify("error", `Failed loading ${engineLabel} databases`, String(e));
    } finally {
      setLoading(false);
    }
  }, [activeService?.running, engine, engineLabel, onNotify]);

  useEffect(() => {
    setConfirmDrop(null);
    void loadAll();
  }, [loadAll]);

  const handleCreateDb = async (e: React.FormEvent) => {
    e.preventDefault();
    const clean = newDbName.trim();
    if (!clean || busyAction) return;
    setBusyAction("create");
    try {
      const msg = await api.createDatabase(clean, engine);
      setNewDbName("");
      await loadAll();
      onNotify("success", "Database Created", msg);
    } catch (e) {
      onNotify("error", "Create database failed", String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const handleBackupDb = async (name: string) => {
    setBusyAction(`backup:${name}`);
    try {
      const info = await api.backupDatabase(name, engine);
      await loadAll();
      onNotify(
        "success",
        `Snapshot saved for ${name}`,
        `${info.filename} (${formatBytes(info.sizeBytes)})`
      );
    } catch (e) {
      onNotify("error", `Backup failed for ${name}`, String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const handleDropDb = async (name: string) => {
    setBusyAction(`drop:${name}`);
    try {
      const msg = await api.dropDatabase(name, engine);
      setConfirmDrop(null);
      await loadAll();
      onNotify("info", "Database Deleted", msg);
    } catch (e) {
      onNotify("error", `Could not drop ${name}`, String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const handleImportSqlInto = async (dbName: string) => {
    let picked: string | null = null;
    try {
      picked = await api.pickSqlFile();
    } catch (e) {
      onNotify("error", "File picker failed", String(e));
      return;
    }
    if (!picked) return;
    setBusyAction(`import:${dbName}`);
    try {
      const msg = await api.restoreDbBackup(dbName, picked, engine);
      await loadAll();
      onNotify("success", "SQL Import Complete", msg);
    } catch (e) {
      onNotify("error", `Import into ${dbName} failed`, String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const handleRestoreSnapshot = async (bk: BackupFileInfo) => {
    const targetEngine: DbEngine =
      bk.engine === "postgres" ? "postgres" : "mariadb";
    setBusyAction(`restore:${bk.filename}`);
    try {
      const msg = await api.restoreDbBackup(bk.dbName, bk.path, targetEngine);
      await loadAll();
      onNotify("success", `Restored ${bk.dbName}`, msg);
    } catch (e) {
      onNotify("error", "Restore failed", String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const handleDeleteBackup = async (filename: string) => {
    setBusyAction(`delbk:${filename}`);
    try {
      await api.deleteDbBackup(filename);
      await loadAll();
      onNotify("info", `Deleted snapshot ${filename}`);
    } catch (e) {
      onNotify("error", "Delete backup failed", String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const visibleDbs = showSystem
    ? databases
    : databases.filter((d) => !d.isSystem);

  return (
    <div className="space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold tracking-tight text-slate-900 dark:text-slate-50">
            Database Studio &amp; Snapshots
          </h1>
          <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
            Manage MariaDB &amp; PostgreSQL databases, take 1-click SQL snapshots, and import huge .sql dumps with zero upload limits.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            onClick={onOpenDbManager}
            className="flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-medium bg-white dark:bg-slate-800/80 border border-slate-200 dark:border-slate-700 text-slate-700 dark:text-slate-200 hover:border-purple-500/50 transition cursor-pointer"
          >
            <ExternalLink className="w-3.5 h-3.5" />
            Adminer / phpMyAdmin / HeidiSQL
          </button>
          <button
            disabled={loading}
            onClick={() => void loadAll()}
            className="flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold bg-emerald-500 hover:bg-emerald-400 text-slate-950 transition cursor-pointer disabled:opacity-60"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </button>
        </div>
      </div>

      {/* Engine Switcher (MariaDB vs PostgreSQL) */}
      <div className="flex items-center gap-2">
        {(
          [
            {
              id: "mariadb" as const,
              label: "MariaDB / MySQL",
              svc: mariadbService,
            },
            {
              id: "postgres" as const,
              label: "PostgreSQL",
              svc: postgresService,
            },
          ] as const
        ).map((tab) => {
          const active = engine === tab.id;
          return (
            <button
              key={tab.id}
              onClick={() => setEngine(tab.id)}
              className={`flex items-center gap-2 px-3.5 py-2 rounded-xl text-xs font-semibold border transition cursor-pointer ${
                active
                  ? "bg-slate-900 dark:bg-slate-100 text-white dark:text-slate-950 border-transparent"
                  : "bg-white dark:bg-[#0F172A] border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-400 hover:border-slate-300 dark:hover:border-slate-700"
              }`}
            >
              <span
                className={`w-2 h-2 rounded-full ${
                  tab.svc?.running
                    ? "bg-emerald-500"
                    : tab.svc?.installed
                    ? "bg-amber-400"
                    : "bg-slate-400"
                }`}
              />
              <span>{tab.label}</span>
              {tab.svc?.port ? (
                <span className="font-mono text-[10px] opacity-70">
                  :{tab.svc.port}
                </span>
              ) : null}
            </button>
          );
        })}
      </div>

      {/* Engine Status / Quick Start Banner */}
      {!activeService?.installed ? (
        <div className="p-10 rounded-2xl border border-dashed border-slate-300 dark:border-slate-800 text-center space-y-3">
          <Database className="w-8 h-8 text-slate-400 mx-auto" />
          <h2 className="text-base font-semibold text-slate-800 dark:text-slate-100">
            {engineLabel} Is Not Installed Yet
          </h2>
          <p className="text-xs text-slate-500 max-w-md mx-auto">
            Install {engineLabel} in 1 click to create local databases, take instant SQL snapshots, and restore `.sql` dumps.
          </p>
          <button
            onClick={() => onInstallRuntime(engine)}
            className="inline-flex items-center gap-2 px-4 py-2 rounded-xl text-xs font-semibold bg-emerald-500 hover:bg-emerald-400 text-slate-950 transition cursor-pointer"
          >
            <Download className="w-4 h-4" />
            1-Click Install {engineLabel}
          </button>
        </div>
      ) : !activeService.running ? (
        <div className="p-4 rounded-xl bg-amber-500/10 border border-amber-500/30 flex flex-wrap items-center justify-between gap-3">
          <div>
            <div className="text-xs font-semibold text-amber-700 dark:text-amber-300">
              {engineLabel} is currently stopped (port :{activeService.port})
            </div>
            <div className="text-[11px] text-amber-700/80 dark:text-amber-200/70">
              Start {engineLabel} to list, create, backup, or restore local databases.
            </div>
          </div>
          <button
            onClick={() => void onStartService(engine)}
            className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg text-xs font-semibold bg-emerald-500 hover:bg-emerald-400 text-slate-950 transition cursor-pointer"
          >
            <Play className="w-3.5 h-3.5 fill-current" />
            Start {engineLabel}
          </button>
        </div>
      ) : (
        <>
          {/* Create Database Form */}
          <form
            onSubmit={handleCreateDb}
            className="flex flex-wrap gap-2 p-3 rounded-xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800/90"
          >
            <input
              value={newDbName}
              onChange={(e) =>
                setNewDbName(e.target.value.replace(/[^a-zA-Z0-9_]/g, ""))
              }
              placeholder={`new_${engine}_database (letters, numbers, underscore)...`}
              className="flex-1 min-w-[200px] px-3 py-2 rounded-lg text-xs font-mono bg-slate-50 dark:bg-slate-900 border border-slate-200 dark:border-slate-700 text-slate-900 dark:text-slate-100 focus:outline-none focus:border-emerald-500"
            />
            <button
              type="submit"
              disabled={!newDbName.trim() || Boolean(busyAction)}
              className="flex items-center gap-1.5 px-4 py-2 rounded-lg text-xs font-semibold bg-emerald-500 hover:bg-emerald-400 text-slate-950 transition cursor-pointer disabled:opacity-50"
            >
              {busyAction === "create" ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
              ) : (
                <Plus className="w-3.5 h-3.5" />
              )}
              Create Database
            </button>
          </form>

          {/* Live Databases Table */}
          <section className="space-y-2.5">
            <div className="flex items-center justify-between">
              <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-500">
                {engineLabel} Databases ({visibleDbs.length}) · 127.0.0.1:{activeService.port}
              </h2>
              <label className="flex items-center gap-1.5 text-[11px] text-slate-500 cursor-pointer">
                <input
                  type="checkbox"
                  checked={showSystem}
                  onChange={(e) => setShowSystem(e.target.checked)}
                  className="accent-emerald-500 cursor-pointer"
                />
                Show system schemas
              </label>
            </div>

            <div className="rounded-xl border border-slate-200 dark:border-slate-800/90 bg-white dark:bg-[#0F172A] overflow-hidden">
              {visibleDbs.length === 0 ? (
                <div className="p-8 text-center text-xs text-slate-500">
                  No user databases in {engineLabel} yet. Create one above!
                </div>
              ) : (
                <div className="overflow-x-auto">
                  <table className="w-full text-left text-xs">
                    <thead>
                      <tr className="border-b border-slate-200 dark:border-slate-800 text-[11px] font-semibold uppercase tracking-wider text-slate-500">
                        <th className="py-2.5 px-4">Database</th>
                        {engine === "mariadb" && <th className="py-2.5 px-4">Tables</th>}
                        <th className="py-2.5 px-4">Size</th>
                        <th className="py-2.5 px-4 text-right">Actions</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-100 dark:divide-slate-800/70">
                      {visibleDbs.map((db) => (
                        <tr
                          key={`${db.engine}-${db.name}`}
                          className="hover:bg-slate-50 dark:hover:bg-slate-800/40 transition"
                        >
                          <td className="py-2.5 px-4 font-mono font-semibold text-slate-900 dark:text-slate-100 flex items-center gap-2">
                            <Database className="w-3.5 h-3.5 text-emerald-500 shrink-0" />
                            <span>{db.name}</span>
                            {db.isSystem && (
                              <span className="text-[10px] px-1.5 py-0.5 rounded bg-slate-200 dark:bg-slate-800 text-slate-500 font-normal">
                                system
                              </span>
                            )}
                          </td>
                          {engine === "mariadb" && (
                            <td className="py-2.5 px-4 font-mono text-slate-500">
                              {db.tablesCount}
                            </td>
                          )}
                          <td className="py-2.5 px-4 font-mono text-slate-500">
                            {db.sizeMb.toFixed(2)} MB
                          </td>
                          <td className="py-2.5 px-4 text-right whitespace-nowrap">
                            <div className="inline-flex items-center gap-1.5">
                              <button
                                disabled={Boolean(busyAction)}
                                onClick={() => void handleBackupDb(db.name)}
                                title="Create 1-Click SQL Snapshot"
                                className="inline-flex items-center gap-1 px-2.5 py-1 rounded-md text-[11px] font-medium bg-emerald-500/12 text-emerald-600 dark:text-emerald-400 hover:bg-emerald-500/20 transition cursor-pointer disabled:opacity-50"
                              >
                                {busyAction === `backup:${db.name}` ? (
                                  <Loader2 className="w-3 h-3 animate-spin" />
                                ) : (
                                  <Archive className="w-3 h-3" />
                                )}
                                Snapshot
                              </button>
                              {!db.isSystem && (
                                <>
                                  <button
                                    disabled={Boolean(busyAction)}
                                    onClick={() => void handleImportSqlInto(db.name)}
                                    title="Import .sql dump into this database"
                                    className="inline-flex items-center gap-1 px-2.5 py-1 rounded-md text-[11px] font-medium bg-sky-500/12 text-sky-600 dark:text-sky-400 hover:bg-sky-500/20 transition cursor-pointer disabled:opacity-50"
                                  >
                                    {busyAction === `import:${db.name}` ? (
                                      <Loader2 className="w-3 h-3 animate-spin" />
                                    ) : (
                                      <Upload className="w-3 h-3" />
                                    )}
                                    Import .sql
                                  </button>
                                  {confirmDrop === db.name ? (
                                    <button
                                      disabled={Boolean(busyAction)}
                                      onClick={() => void handleDropDb(db.name)}
                                      className="px-2.5 py-1 rounded-md text-[11px] font-semibold bg-red-500 text-white hover:bg-red-400 transition cursor-pointer"
                                    >
                                      Confirm Drop
                                    </button>
                                  ) : (
                                    <button
                                      disabled={Boolean(busyAction)}
                                      onClick={() => setConfirmDrop(db.name)}
                                      title="Drop Database"
                                      className="p-1.5 rounded-md text-slate-400 hover:text-red-500 hover:bg-red-500/10 transition cursor-pointer"
                                    >
                                      <Trash2 className="w-3.5 h-3.5" />
                                    </button>
                                  )}
                                </>
                              )}
                            </div>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </div>
          </section>
        </>
      )}

      {/* SQL Snapshots & Backup History */}
      <section className="space-y-2.5">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <History className="w-4 h-4 text-slate-400" />
            <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-500">
              SQL Snapshots &amp; Backups ({backups.length})
            </h2>
          </div>
          {backupsDir && (
            <button
              onClick={() => onOpenExternal(backupsDir)}
              className="flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-[11px] font-medium bg-white dark:bg-slate-800 border border-slate-200 dark:border-slate-700 text-slate-600 dark:text-slate-300 hover:border-sky-500/50 transition cursor-pointer"
            >
              <FolderOpen className="w-3 h-3" />
              Open Backups Folder
            </button>
          )}
        </div>

        <div className="rounded-xl border border-slate-200 dark:border-slate-800/90 bg-white dark:bg-[#0F172A] overflow-hidden">
          {backups.length === 0 ? (
            <div className="p-8 text-center text-xs text-slate-500">
              No SQL snapshots saved yet. Click <strong>Snapshot</strong> on any MariaDB or PostgreSQL database before running risky migrations!
            </div>
          ) : (
            <div className="divide-y divide-slate-100 dark:divide-slate-800/70">
              {backups.map((bk) => {
                const isPg = bk.engine === "postgres";
                const canRestore = isPg
                  ? Boolean(postgresService?.running)
                  : Boolean(mariadbService?.running);
                return (
                  <div
                    key={bk.filename}
                    className="px-4 py-3 flex flex-wrap items-center justify-between gap-3 text-xs hover:bg-slate-50 dark:hover:bg-slate-800/40 transition"
                  >
                    <div className="min-w-0">
                      <div className="flex items-center gap-2">
                        <span className="font-mono font-semibold text-slate-900 dark:text-slate-100 truncate">
                          {bk.filename}
                        </span>
                        <span
                          className={`text-[10px] font-mono px-1.5 py-0.5 rounded ${
                            isPg
                              ? "bg-sky-500/15 text-sky-600 dark:text-sky-400"
                              : "bg-emerald-500/15 text-emerald-600 dark:text-emerald-400"
                          }`}
                        >
                          {isPg ? "PostgreSQL" : "MariaDB"}
                        </span>
                      </div>
                      <div className="text-[11px] font-mono text-slate-500 mt-0.5">
                        DB: <span className="text-emerald-600 dark:text-emerald-400">{bk.dbName}</span> · {formatBytes(bk.sizeBytes)} · {bk.modifiedAt}
                      </div>
                    </div>
                    <div className="flex items-center gap-1.5 shrink-0">
                      {canRestore && (
                        <button
                          disabled={Boolean(busyAction)}
                          onClick={() => void handleRestoreSnapshot(bk)}
                          className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg text-[11px] font-semibold bg-sky-500/15 text-sky-600 dark:text-sky-400 hover:bg-sky-500/25 transition cursor-pointer disabled:opacity-50"
                        >
                          {busyAction === `restore:${bk.filename}` ? (
                            <Loader2 className="w-3 h-3 animate-spin" />
                          ) : (
                            <RotateCcw className="w-3 h-3" />
                          )}
                          Restore
                        </button>
                      )}
                      <button
                        disabled={Boolean(busyAction)}
                        onClick={() => void handleDeleteBackup(bk.filename)}
                        title="Delete Snapshot"
                        className="p-1.5 rounded-lg text-slate-400 hover:text-red-500 hover:bg-red-500/10 transition cursor-pointer"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </section>
    </div>
  );
}
