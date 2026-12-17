import { Cpu, HardDrive, ShieldCheck, ShieldOff, TerminalSquare } from "lucide-react";
import type { AppConfig, NavTab, SslStatus, SystemTelemetry } from "../types";

interface StatusBarProps {
  config: AppConfig | null;
  telemetry: SystemTelemetry | null;
  sslStatus: SslStatus | null;
  runningCount: number;
  onNavigate: (tab: NavTab) => void;
}

export function StatusBar({
  config,
  telemetry,
  sslStatus,
  runningCount,
  onNavigate,
}: StatusBarProps) {
  const pyVer = config?.activeVersions["python"];
  const phpVer = config?.activeVersions["php"];
  const nodeVer = config?.activeVersions["node"];
  const dbVer = config?.activeVersions["mariadb"];

  return (
    <footer className="h-7 shrink-0 px-4 border-t border-slate-200 dark:border-slate-800/90 bg-slate-50 dark:bg-[#080D18] flex items-center justify-between text-[11px] text-slate-500 dark:text-slate-400 font-mono">
      <div className="flex items-center gap-4">
        <button
          onClick={() => onNavigate("overview")}
          className="flex items-center gap-1.5 hover:text-slate-800 dark:hover:text-slate-200 transition cursor-pointer"
        >
          <span
            className={`w-2 h-2 rounded-full ${
              runningCount > 0 ? "bg-emerald-500 status-pulse" : "bg-slate-500"
            }`}
          />
          <span>{runningCount > 0 ? `${runningCount} active` : "Idle"}</span>
        </button>

        <button
          onClick={() => onNavigate("runtimes")}
          className="hover:text-slate-800 dark:hover:text-slate-200 transition cursor-pointer"
        >
          Py <span className="text-slate-700 dark:text-slate-200">{pyVer ?? "—"}</span>
        </button>

        <button
          onClick={() => onNavigate("runtimes")}
          className="hover:text-slate-800 dark:hover:text-slate-200 transition cursor-pointer"
        >
          PHP <span className="text-slate-700 dark:text-slate-200">{phpVer ?? "—"}</span>
        </button>

        <button
          onClick={() => onNavigate("runtimes")}
          className="hover:text-slate-800 dark:hover:text-slate-200 transition cursor-pointer"
        >
          Node <span className="text-slate-700 dark:text-slate-200">{nodeVer ?? "—"}</span>
        </button>

        <button
          onClick={() => onNavigate("runtimes")}
          className="hidden md:inline hover:text-slate-800 dark:hover:text-slate-200 transition cursor-pointer"
        >
          DB <span className="text-slate-700 dark:text-slate-200">{dbVer ?? "—"}</span>
        </button>
      </div>

      <div className="flex items-center gap-4">
        <button
          onClick={() => onNavigate("env")}
          className={`flex items-center gap-1 transition cursor-pointer ${
            telemetry?.pathSynced
              ? "text-emerald-600 dark:text-emerald-400"
              : "text-slate-500 hover:text-slate-700 dark:hover:text-slate-300"
          }`}
          title="Auto-Shim Windows User PATH Status"
        >
          <TerminalSquare className="w-3 h-3" />
          <span>Shims {telemetry?.pathSynced ? "Live" : "Off"}</span>
        </button>

        <button
          onClick={() => onNavigate("sites")}
          className={`flex items-center gap-1 transition cursor-pointer ${
            sslStatus?.caTrusted
              ? "text-emerald-600 dark:text-emerald-400"
              : "text-amber-600 dark:text-amber-400"
          }`}
          title="Local Root CA SSL Trust Status"
        >
          {sslStatus?.caTrusted ? (
            <ShieldCheck className="w-3 h-3" />
          ) : (
            <ShieldOff className="w-3 h-3" />
          )}
          <span>SSL {sslStatus?.caTrusted ? "Trusted" : "Untrusted"}</span>
        </button>

        {telemetry && (
          <div className="hidden sm:flex items-center gap-3 text-slate-500">
            <span className="flex items-center gap-1">
              <Cpu className="w-3 h-3" />
              {telemetry.cpuPercent.toFixed(0)}%
            </span>
            <span className="flex items-center gap-1">
              <HardDrive className="w-3 h-3" />
              {telemetry.memoryUsedGb.toFixed(1)}/{telemetry.memoryTotalGb.toFixed(0)}G
            </span>
          </div>
        )}
      </div>
    </footer>
  );
}
