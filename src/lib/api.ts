import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type {
  AppConfig,
  AppUpdateInfo,
  AppUpdateProgressEvent,
  AutoResolveReport,
  BackupFileInfo,
  DatabaseInfo,
  DiagnosticIssue,
  DownloadProgressEvent,
  EnvOverview,
  LogFileInfo,
  PhpExtension,
  PhpIniSettings,
  PortEntry,
  RuntimeToolView,
  ServiceStatus,
  ShimInfo,
  SiteInfo,
  SslStatus,
  SystemTelemetry,
} from "../types";

export const isTauri = () =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const api = {
  getConfig: () => invoke<AppConfig>("get_config"),
  getAppDataPath: () => invoke<string>("get_app_data_path"),
  getAppVersion: () => invoke<string>("get_app_version"),
  checkAppUpdate: () => invoke<AppUpdateInfo>("check_app_update"),
  installAppUpdate: (silent = false) =>
    invoke<string>("install_app_update", { silent }),
  updateConfig: (config: AppConfig) =>
    invoke<AppConfig>("update_config", { config }),

  getRuntimes: () => invoke<RuntimeToolView[]>("get_runtimes"),
  checkRuntimeUpdates: () => invoke<string[]>("check_runtime_updates"),
  installRuntime: (toolId: string, version: string) =>
    invoke<void>("install_runtime", { toolId, version }),
  switchRuntimeVersion: (toolId: string, version: string) =>
    invoke<AppConfig>("switch_runtime_version", { toolId, version }),
  uninstallRuntime: (toolId: string, version: string) =>
    invoke<void>("uninstall_runtime", { toolId, version }),

  getServicesStatus: () => invoke<ServiceStatus[]>("get_services_status"),
  startService: (serviceId: string) =>
    invoke<void>("start_service", { serviceId }),
  stopService: (serviceId: string) =>
    invoke<void>("stop_service", { serviceId }),
  restartService: (serviceId: string) =>
    invoke<void>("restart_service", { serviceId }),
  startAllServices: () => invoke<string[]>("start_all_services"),
  stopAllServices: () => invoke<void>("stop_all_services"),

  getSites: () => invoke<SiteInfo[]>("get_sites"),
  toggleSiteSsl: (siteName: string, enable: boolean) =>
    invoke<SiteInfo[]>("toggle_site_ssl", { siteName, enable }),
  linkExistingProject: (
    path: string,
    customDomain: string,
    docRoot: string | null,
    sslEnabled: boolean,
    syncHosts: boolean
  ) =>
    invoke<SiteInfo[]>("link_existing_project", {
      path,
      customDomain,
      docRoot,
      sslEnabled,
      syncHosts,
    }),
  unlinkProject: (domain: string) =>
    invoke<SiteInfo[]>("unlink_project", { domain }),
  openSiteUrl: (url: string) => invoke<void>("open_site_url", { url }),
  openDbManager: (toolId: string) =>
    invoke<string>("open_db_manager", { toolId }),
  syncVhostsAndHosts: () => invoke<string>("sync_vhosts_and_hosts"),
  getSslStatus: () => invoke<SslStatus>("get_ssl_status"),
  trustRootCa: () => invoke<string>("trust_root_ca"),

  scanPorts: () => invoke<PortEntry[]>("scan_ports"),
  killPortProcess: (pid: number) => invoke<string>("kill_port_process", { pid }),
  autoResolvePorts: (strategy: "smart" | "shift_only" = "smart") =>
    invoke<AutoResolveReport>("auto_resolve_ports", { strategy }),
  runDiagnostics: () => invoke<DiagnosticIssue[]>("run_diagnostics"),
  fixDiagnosticIssue: (issueId: string) =>
    invoke<string>("fix_diagnostic_issue", { issueId }),
  autoFixAllIssues: () => invoke<string[]>("auto_fix_all_issues"),
  getSystemTelemetry: () => invoke<SystemTelemetry>("get_system_telemetry"),
  syncWindowsPath: (enable: boolean) =>
    invoke<string>("sync_windows_path", { enable }),
  getEnvOverview: () => invoke<EnvOverview>("get_env_overview"),
  regenerateShims: () => invoke<ShimInfo[]>("regenerate_shims"),
  setUserEnvVar: (name: string, value: string) =>
    invoke<void>("set_user_env_var", { name, value }),
  deleteUserEnvVar: (name: string) =>
    invoke<void>("delete_user_env_var", { name }),
  updateUserPathEntries: (entries: string[]) =>
    invoke<void>("update_user_path_entries", { entries }),

  getPhpExtensions: () => invoke<PhpExtension[]>("get_php_extensions"),
  togglePhpExtension: (extName: string, enable: boolean) =>
    invoke<void>("toggle_php_extension", { extName, enable }),
  getPhpIniSettings: () => invoke<PhpIniSettings>("get_php_ini_settings"),
  savePhpIniSettings: (settings: PhpIniSettings) =>
    invoke<void>("save_php_ini_settings", { settings }),

  openDevTerminal: (workingDir?: string) =>
    invoke<void>("open_dev_terminal", { workingDir: workingDir ?? null }),
  openInVscode: (path: string) => invoke<void>("open_in_vscode", { path }),
  openExternal: (target: string) => invoke<void>("open_external", { target }),
  quickCreateProject: (name: string, template: string) =>
    invoke<string>("quick_create_project", { name, template }),

  listLogs: () => invoke<LogFileInfo[]>("list_logs"),
  readLog: (logId: string, maxLines = 250) =>
    invoke<string>("read_log", { logId, maxLines }),
  clearLog: (logId: string) => invoke<void>("clear_log", { logId }),

  listDatabases: (engine: "mariadb" | "postgres" = "mariadb") =>
    invoke<DatabaseInfo[]>("list_databases", { engine }),
  createDatabase: (name: string, engine: "mariadb" | "postgres" = "mariadb") =>
    invoke<string>("create_database", { name, engine }),
  dropDatabase: (name: string, engine: "mariadb" | "postgres" = "mariadb") =>
    invoke<string>("drop_database", { name, engine }),
  backupDatabase: (name: string, engine: "mariadb" | "postgres" = "mariadb") =>
    invoke<BackupFileInfo>("backup_database", { name, engine }),
  listDbBackups: () => invoke<BackupFileInfo[]>("list_db_backups"),
  restoreDbBackup: (
    dbName: string,
    sqlPath: string,
    engine: "mariadb" | "postgres" = "mariadb"
  ) => invoke<string>("restore_db_backup", { dbName, sqlPath, engine }),
  deleteDbBackup: (filename: string) =>
    invoke<void>("delete_db_backup", { filename }),
  getBackupsDir: () => invoke<string>("get_backups_dir"),
  autoWireProjectEnv: (
    projectPath: string,
    siteUrl: string,
    dbName?: string | null
  ) =>
    invoke<string>("auto_wire_project_env", {
      projectPath,
      siteUrl,
      dbName: dbName ?? null,
    }),

  pickSqlFile: async (): Promise<string | null> => {
    const selected = await openDialog({
      directory: false,
      multiple: false,
      title: "Select SQL Dump File (.sql)",
      filters: [{ name: "SQL Dump", extensions: ["sql"] }],
    });
    return typeof selected === "string" ? selected : null;
  },

  pickFolder: async (defaultPath?: string): Promise<string | null> => {
    const selected = await openDialog({
      directory: true,
      multiple: false,
      defaultPath,
      title: "Select Projects Directory",
    });
    return typeof selected === "string" ? selected : null;
  },

  onDownloadProgress: (
    handler: (ev: DownloadProgressEvent) => void
  ): Promise<UnlistenFn> => {
    return listen<DownloadProgressEvent>("download-progress", (e) =>
      handler(e.payload)
    );
  },

  onCatalogUpdated: (handler: (count: number) => void): Promise<UnlistenFn> => {
    return listen<number>("catalog-updated", (e) => handler(e.payload));
  },

  onAppUpdateAvailable: (
    handler: (info: AppUpdateInfo) => void
  ): Promise<UnlistenFn> => {
    return listen<AppUpdateInfo>("app-update-available", (e) =>
      handler(e.payload)
    );
  },

  onAppUpdateProgress: (
    handler: (ev: AppUpdateProgressEvent) => void
  ): Promise<UnlistenFn> => {
    return listen<AppUpdateProgressEvent>("app-update-progress", (e) =>
      handler(e.payload)
    );
  },
};

export function formatUptime(secs: number): string {
  if (secs <= 0) return "just started";
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  const s = secs % 60;
  if (h > 0) return `${h}h ${m}m`;
  if (m > 0) return `${m}m ${s}s`;
  return `${s}s`;
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1048576) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1048576).toFixed(1)} MB`;
}
