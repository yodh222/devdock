import { useState } from "react";
import { Database, Download, ExternalLink, Loader2, X } from "lucide-react";
import type { RuntimeToolView } from "../types";

interface DbManagerModalProps {
  open: boolean;
  runtimes: RuntimeToolView[];
  onClose: () => void;
  onInstall: (toolId: string, version: string) => Promise<void>;
  onOpenDbManager: (toolId: string) => Promise<void>;
}

const DBMS_CARDS = [
  {
    id: "adminer",
    badge: "Ultra-Light · 400 KB",
    tagline: "Single-file dark-themed Web DBMS for MariaDB, MySQL, PostgreSQL & SQLite",
  },
  {
    id: "phpmyadmin",
    badge: "Classic Web UI",
    tagline: "Full-featured phpMyAdmin with 1-click passwordless root login to MariaDB",
  },
  {
    id: "heidisql",
    badge: "Native Windows GUI",
    tagline: "Blazing-fast Laragon-style desktop DBMS for MariaDB, MySQL, Postgres & SQLite",
  },
];

export function DbManagerModal({
  open,
  runtimes,
  onClose,
  onInstall,
  onOpenDbManager,
}: DbManagerModalProps) {
  const [busyId, setBusyId] = useState<string | null>(null);

  if (!open) return null;

  const handleAction = async (id: string, installed: boolean, latestVersion?: string) => {
    setBusyId(id);
    try {
      if (!installed && latestVersion) {
        await onInstall(id, latestVersion);
      }
      await onOpenDbManager(id);
      onClose();
    } catch {
      // Parent handler displays toast notification; keep modal open
    } finally {
      setBusyId(null);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-slate-950/65 backdrop-blur-xs flex items-center justify-center p-4"
      onClick={() => !busyId && onClose()}
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="w-full max-w-lg rounded-2xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-700/80 shadow-2xl overflow-hidden"
      >
        <div className="px-5 py-4 border-b border-slate-200 dark:border-slate-800 flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Database className="w-4 h-4 text-emerald-500" />
            <h2 className="text-[15px] font-semibold text-slate-900 dark:text-slate-100">
              Database Manager (DBMS)
            </h2>
          </div>
          <button
            type="button"
            disabled={Boolean(busyId)}
            onClick={onClose}
            className="p-1 rounded-md text-slate-400 hover:text-slate-600 dark:hover:text-slate-200 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 space-y-3">
          <p className="text-xs text-slate-500 dark:text-slate-400">
            Choose a lightweight database manager. DevDock automatically starts MariaDB and logs you in with 1 click.
          </p>

          {DBMS_CARDS.map((card) => {
            const rt = runtimes.find((r) => r.id === card.id);
            const installed = Boolean(rt?.activeVersion);
            const isBusy = busyId === card.id;
            return (
              <div
                key={card.id}
                className="p-3.5 rounded-xl bg-slate-50 dark:bg-slate-900/70 border border-slate-200 dark:border-slate-800 flex items-center justify-between gap-3"
              >
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="text-sm font-semibold text-slate-900 dark:text-slate-100">
                      {rt?.name ?? card.id}
                    </span>
                    <span className="text-[10px] font-mono px-2 py-0.5 rounded-full bg-emerald-500/12 text-emerald-600 dark:text-emerald-400">
                      {card.badge}
                    </span>
                    {rt?.activeVersion && (
                      <span className="text-[10px] font-mono text-slate-500">
                        v{rt.activeVersion}
                      </span>
                    )}
                  </div>
                  <p className="text-[11px] text-slate-500 dark:text-slate-400 mt-1">
                    {card.tagline}
                  </p>
                </div>

                <button
                  disabled={Boolean(busyId)}
                  onClick={() =>
                    void handleAction(
                      card.id,
                      installed,
                      rt?.latestVersion ?? rt?.releases[0]?.version
                    )
                  }
                  className={`flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold transition cursor-pointer shrink-0 disabled:opacity-50 ${
                    installed
                      ? "bg-emerald-500 hover:bg-emerald-400 text-slate-950"
                      : "bg-slate-900 dark:bg-slate-100 text-white dark:text-slate-950 hover:opacity-90"
                  }`}
                >
                  {isBusy ? (
                    <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  ) : installed ? (
                    <ExternalLink className="w-3.5 h-3.5" />
                  ) : (
                    <Download className="w-3.5 h-3.5" />
                  )}
                  {isBusy
                    ? "Starting..."
                    : installed
                    ? "Open"
                    : "Install & Open"}
                </button>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
