export type NavTab =
  | "overview"
  | "runtimes"
  | "databases"
  | "env"
  | "sites"
  | "php"
  | "doctor"
  | "logs"
  | "settings";

export interface ServicePorts {
  http: number;
  https: number;
  phpCgi: number;
  mariadb: number;
  postgres: number;
  redis: number;
  mailpitHttp: number;
  mailpitSmtp: number;
  adminer: number;
  phpmyadmin: number;
}

export interface LinkedSite {
  name: string;
  domain: string;
  path: string;
  docRoot: string | null;
  sslEnabled: boolean;
}

export interface AppConfig {
  projectsDir: string;
  domainSuffix: string;
  autoVhosts: boolean;
  autoSsl: boolean;
  activeWebServer: string;
  theme: "dark" | "light" | string;
  autoStartServices: boolean;
  launchAtStartup: boolean;
  minimizeToTray: boolean;
  updateMode: "auto" | "manual" | string;
  autoCheckUpdates: boolean;
  autoResolveConflicts: boolean;
  ports: ServicePorts;
  activeVersions: Record<string, string>;
  enabledServices: string[];
  customDocRoots: Record<string, string>;
  sslDisabledSites: string[];
  linkedSites?: LinkedSite[];
}

export interface RuntimeRelease {
  version: string;
  label: string;
  downloadUrl: string;
  fileType: string;
  recommended: boolean;
  sizeHint: string;
}

export interface RuntimeToolView {
  id: string;
  name: string;
  category: "web" | "language" | "database" | "cache" | "tools" | string;
  description: string;
  isService: boolean;
  homepage: string;
  installedVersions: string[];
  activeVersion: string | null;
  latestVersion: string | null;
  updateAvailable: boolean;
  releases: RuntimeRelease[];
}

export interface DownloadProgressEvent {
  toolId: string;
  version: string;
  stage: "downloading" | "extracting" | "configuring" | "done" | "error";
  downloadedBytes: number;
  totalBytes: number;
  percent: number;
  message: string;
}

export interface ServiceStatus {
  id: string;
  name: string;
  installed: boolean;
  version: string | null;
  running: boolean;
  pid: number | null;
  port: number;
  extraPort: number | null;
  memoryMb: number;
  uptimeSecs: number;
  description: string;
}

export interface SiteInfo {
  name: string;
  domain: string;
  url: string;
  path: string;
  docRoot: string;
  framework: string;
  sslEnabled: boolean;
  certReady: boolean;
  hostsSynced: boolean;
  isLinked: boolean;
}

export interface SslStatus {
  caExists: boolean;
  caTrusted: boolean;
  caPath: string;
}

export interface PortEntry {
  port: number;
  localAddress: string;
  pid: number;
  processName: string;
  memoryMb: number;
  conflictsWith: string | null;
  isDevdockManaged: boolean;
}

export interface AutoResolveReport {
  adopted: string[];
  killed: string[];
  shifted: string[];
  unresolved: string[];
  summary: string;
}

export interface DiagnosticIssue {
  id: string;
  title: string;
  category: "ports" | "database" | "web" | "php" | "ssl" | "env" | string;
  severity: "ok" | "warning" | "error" | string;
  summary: string;
  fixLabel: string | null;
  autoFixable: boolean;
}

export interface SystemTelemetry {
  cpuPercent: number;
  memoryUsedGb: number;
  memoryTotalGb: number;
  pathSynced: boolean;
}

export interface PhpExtension {
  name: string;
  dllName: string;
  enabled: boolean;
  description: string;
}

export interface PhpIniSettings {
  memoryLimit: string;
  uploadMaxFilesize: string;
  postMaxSize: string;
  maxExecutionTime: string;
  displayErrors: string;
  iniPath: string;
}

export interface LogFileInfo {
  id: string;
  label: string;
  filename: string;
  sizeBytes: number;
}

export interface ShimInfo {
  command: string;
  toolId: string;
  version: string;
  targetPath: string;
  shimPath: string;
}

export interface EnvVarEntry {
  name: string;
  value: string;
}

export interface PathEntryInfo {
  path: string;
  exists: boolean;
  isDevdockShims: boolean;
}

export interface EnvOverview {
  shimsDir: string;
  shimsInPath: boolean;
  shimsIsFirst: boolean;
  shims: ShimInfo[];
  pathEntries: PathEntryInfo[];
  userVars: EnvVarEntry[];
}

export interface AppUpdateInfo {
  currentVersion: string;
  latestVersion: string;
  updateAvailable: boolean;
  releaseName: string;
  releaseNotes: string;
  publishedAt: string | null;
  releaseUrl: string;
  downloadUrl: string | null;
  assetName: string | null;
  assetSizeBytes: number;
}

export interface AppUpdateProgressEvent {
  version: string;
  stage: "downloading" | "launching" | "done" | "error";
  downloadedBytes: number;
  totalBytes: number;
  percent: number;
  message: string;
}

export interface DatabaseInfo {
  name: string;
  tablesCount: number;
  sizeMb: number;
  isSystem: boolean;
  engine: "mariadb" | "postgres" | string;
}

export interface BackupFileInfo {
  filename: string;
  dbName: string;
  engine: "mariadb" | "postgres" | string;
  path: string;
  sizeBytes: number;
  modifiedAt: string;
}

export interface ToastItem {
  id: string;
  type: "success" | "error" | "info";
  title: string;
  detail?: string;
}
