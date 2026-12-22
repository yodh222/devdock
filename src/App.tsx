import { useCallback, useEffect, useState } from "react";
import { CommandPalette } from "./components/CommandPalette";
import { DbManagerModal } from "./components/DbManagerModal";
import { LinkProjectModal } from "./components/LinkProjectModal";
import { QuickCreateModal } from "./components/QuickCreateModal";
import { Sidebar } from "./components/Sidebar";
import { StatusBar } from "./components/StatusBar";
import { ToastStack } from "./components/ToastStack";
import { api } from "./lib/api";
import { DatabasesPage } from "./pages/DatabasesPage";
import { DoctorPage } from "./pages/DoctorPage";
import { EnvPage } from "./pages/EnvPage";
import { LogsPage } from "./pages/LogsPage";
import { OverviewPage } from "./pages/OverviewPage";
import { PhpPage } from "./pages/PhpPage";
import { RuntimesPage } from "./pages/RuntimesPage";
import { SettingsPage } from "./pages/SettingsPage";
import { SitesPage } from "./pages/SitesPage";
import type {
  AppConfig,
  AppUpdateInfo,
  AppUpdateProgressEvent,
  DownloadProgressEvent,
  NavTab,
  PortEntry,
  RuntimeToolView,
  ServiceStatus,
  SiteInfo,
  SslStatus,
  SystemTelemetry,
  ToastItem,
} from "./types";

export default function App() {
  const [activeTab, setActiveTab] = useState<NavTab>("overview");
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [appDataPath, setAppDataPath] = useState("");
  const [appVersion, setAppVersion] = useState("");
  const [appUpdate, setAppUpdate] = useState<AppUpdateInfo | null>(null);
  const [appUpdateProgress, setAppUpdateProgress] =
    useState<AppUpdateProgressEvent | null>(null);
  const [checkingAppUpdate, setCheckingAppUpdate] = useState(false);
  const [installingAppUpdate, setInstallingAppUpdate] = useState(false);
  const [services, setServices] = useState<ServiceStatus[]>([]);
  const [runtimes, setRuntimes] = useState<RuntimeToolView[]>([]);
  const [sites, setSites] = useState<SiteInfo[]>([]);
  const [sslStatus, setSslStatus] = useState<SslStatus | null>(null);
  const [ports, setPorts] = useState<PortEntry[]>([]);
  const [telemetry, setTelemetry] = useState<SystemTelemetry | null>(null);
  const [downloads, setDownloads] = useState<Record<string, DownloadProgressEvent>>({});

  const [busyAll, setBusyAll] = useState(false);
  const [busyService, setBusyService] = useState<string | null>(null);
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const [syncingHosts, setSyncingHosts] = useState(false);
  const [scanningPorts, setScanningPorts] = useState(false);

  const [cmdOpen, setCmdOpen] = useState(false);
  const [createOpen, setCreateOpen] = useState(false);
  const [linkOpen, setLinkOpen] = useState(false);
  const [dbModalOpen, setDbModalOpen] = useState(false);
  const [toasts, setToasts] = useState<ToastItem[]>([]);

  const notify = useCallback(
    (type: ToastItem["type"], title: string, detail?: string) => {
      const id = `${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
      setToasts((prev) => [...prev.slice(-3), { id, type, title, detail }]);
      setTimeout(() => {
        setToasts((prev) => prev.filter((t) => t.id !== id));
      }, 4500);
    },
    []
  );

  const refreshCore = useCallback(async () => {
    try {
      const [cfg, svcs, rts, siteList, ssl] = await Promise.all([
        api.getConfig(),
        api.getServicesStatus(),
        api.getRuntimes(),
        api.getSites(),
        api.getSslStatus(),
      ]);
      setConfig(cfg);
      setServices(svcs);
      setRuntimes(rts);
      setSites(siteList);
      setSslStatus(ssl);
    } catch (e) {
      console.error("Failed to refresh DevDock state:", e);
    }
  }, []);

  const refreshPorts = useCallback(async () => {
    setScanningPorts(true);
    try {
      const list = await api.scanPorts();
      setPorts(list);
    } finally {
      setScanningPorts(false);
    }
  }, []);

  const refreshTelemetry = useCallback(async () => {
    try {
      const tel = await api.getSystemTelemetry();
      setTelemetry(tel);
    } catch {
      // ignore
    }
  }, []);

  // Theme sync
  useEffect(() => {
    const isDark = (config?.theme ?? "dark") === "dark";
    document.documentElement.classList.toggle("dark", isDark);
  }, [config?.theme]);

  // Initial load + periodic polling
  useEffect(() => {
    void refreshCore();
    void refreshPorts();
    void refreshTelemetry();
    void api.getAppDataPath().then(setAppDataPath).catch(() => {});
    void api.getAppVersion().then(setAppVersion).catch(() => {});

    const svcInterval = setInterval(() => {
      void api.getServicesStatus().then(setServices).catch(() => {});
    }, 3000);

    const telInterval = setInterval(() => {
      void refreshTelemetry();
    }, 6000);

    return () => {
      clearInterval(svcInterval);
      clearInterval(telInterval);
    };
  }, [refreshCore, refreshPorts, refreshTelemetry]);

  // Listen to real-time Rust download progress & live internet catalog sync events
  useEffect(() => {
    let unlistenDl: (() => void) | undefined;
    let unlistenCat: (() => void) | undefined;
    let unlistenAppUpd: (() => void) | undefined;
    let unlistenAppUpdProg: (() => void) | undefined;
    void api
      .onDownloadProgress((ev) => {
        const key = `${ev.toolId}:${ev.version}`;
        setDownloads((prev) => ({ ...prev, [key]: ev }));
        if (ev.stage === "done") {
          notify("success", `Installed ${ev.toolId} ${ev.version}`, ev.message);
          void refreshCore();
          setTimeout(() => {
            setDownloads((prev) => {
              const copy = { ...prev };
              delete copy[key];
              return copy;
            });
          }, 1200);
        } else if (ev.stage === "error") {
          notify("error", `Failed installing ${ev.toolId}`, ev.message);
        }
      })
      .then((fn) => {
        unlistenDl = fn;
      })
      .catch(() => {});

    void api
      .onCatalogUpdated(() => {
        void refreshCore();
      })
      .then((fn) => {
        unlistenCat = fn;
      })
      .catch(() => {});

    void api
      .onAppUpdateAvailable((info) => {
        setAppUpdate(info);
        if (info.updateAvailable) {
          notify(
            "info",
            `DevDock v${info.latestVersion} is available!`,
            "Open Settings → DevDock Version & Updates to install."
          );
        }
      })
      .then((fn) => {
        unlistenAppUpd = fn;
      })
      .catch(() => {});

    void api
      .onAppUpdateProgress((ev) => {
        setAppUpdateProgress(ev);
        if (ev.stage === "done") {
          notify("success", `DevDock v${ev.version}`, ev.message);
        } else if (ev.stage === "error") {
          notify("error", `DevDock update failed`, ev.message);
        }
      })
      .then((fn) => {
        unlistenAppUpdProg = fn;
      })
      .catch(() => {});

    return () => {
      unlistenDl?.();
      unlistenCat?.();
      unlistenAppUpd?.();
      unlistenAppUpdProg?.();
    };
  }, [notify, refreshCore]);

  // Global Ctrl+K shortcut
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setCmdOpen((v) => !v);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  // Actions
  const handleStartAll = async () => {
    setBusyAll(true);
    try {
      const started = await api.startAllServices();
      await refreshCore();
      await refreshPorts();
      if (started.length === 0) {
        notify(
          "info",
          "No services installed yet",
          "Install Nginx, PHP, or MariaDB in Runtimes first."
        );
      } else {
        notify("success", "Services started", `Running: ${started.join(", ")}`);
      }
    } catch (e) {
      notify("error", "Start All failed", String(e));
    } finally {
      setBusyAll(false);
    }
  };

  const handleStopAll = async () => {
    setBusyAll(true);
    try {
      await api.stopAllServices();
      await refreshCore();
      await refreshPorts();
      notify("info", "All services stopped");
    } catch (e) {
      notify("error", "Stop All failed", String(e));
    } finally {
      setBusyAll(false);
    }
  };

  const handleStartService = async (id: string) => {
    setBusyService(id);
    try {
      await api.startService(id);
      await refreshCore();
      await refreshPorts();
      notify("success", `Started ${id}`);
    } catch (e) {
      notify("error", `Could not start ${id}`, String(e));
    } finally {
      setBusyService(null);
    }
  };

  const handleStopService = async (id: string) => {
    setBusyService(id);
    try {
      await api.stopService(id);
      await refreshCore();
      await refreshPorts();
      notify("info", `Stopped ${id}`);
    } catch (e) {
      notify("error", `Could not stop ${id}`, String(e));
    } finally {
      setBusyService(null);
    }
  };

  const handleRestartService = async (id: string) => {
    setBusyService(id);
    try {
      await api.restartService(id);
      await refreshCore();
      notify("success", `Restarted ${id}`);
    } catch (e) {
      notify("error", `Could not restart ${id}`, String(e));
    } finally {
      setBusyService(null);
    }
  };

  const handleInstallRuntime = async (toolId: string, version: string) => {
    try {
      await api.installRuntime(toolId, version);
      await refreshCore();
    } catch (e) {
      notify("error", `Install ${toolId} ${version} failed`, String(e));
    }
  };

  const handleInstallRecommended = (toolId: string) => {
    const tool = runtimes.find((r) => r.id === toolId);
    const rel = tool?.releases.find((r) => r.recommended) ?? tool?.releases[0];
    if (rel) {
      void handleInstallRuntime(toolId, rel.version);
    }
  };

  const handleQuickInstallStarterStack = async () => {
    notify(
      "info",
      "Installing Starter Stack",
      "Downloading Nginx, PHP, Composer, and Mailpit..."
    );
    const stack = ["nginx", "php", "composer", "mailpit"];
    for (const id of stack) {
      const tool = runtimes.find((r) => r.id === id);
      if (tool && tool.installedVersions.length === 0 && tool.releases[0]) {
        try {
          await api.installRuntime(id, tool.releases[0].version);
        } catch (e) {
          notify("error", `Failed installing ${id}`, String(e));
        }
      }
    }
    await refreshCore();
  };

  const handleSwitchVersion = async (toolId: string, version: string) => {
    try {
      await api.switchRuntimeVersion(toolId, version);
      await refreshCore();
      notify(
        "success",
        `Switched ${toolId} to v${version}`,
        "Dynamic CLI shims updated — open terminals use the new version immediately."
      );
    } catch (e) {
      notify("error", `Switch failed`, String(e));
    }
  };

  const handleUninstallRuntime = async (toolId: string, version: string) => {
    try {
      await api.uninstallRuntime(toolId, version);
      await refreshCore();
      notify("info", `Removed ${toolId} v${version}`);
    } catch (e) {
      notify("error", `Uninstall failed`, String(e));
    }
  };

  const handleCheckUpdates = async () => {
    setCheckingUpdates(true);
    try {
      const found = await api.checkRuntimeUpdates();
      await refreshCore();
      notify(
        "success",
        "Upstream check complete",
        found.length > 0
          ? `Discovered: ${found.join(", ")}`
          : "Catalog is already up to date."
      );
    } catch (e) {
      notify("error", "Update check failed", String(e));
    } finally {
      setCheckingUpdates(false);
    }
  };

  const handleSyncHosts = async () => {
    setSyncingHosts(true);
    try {
      const msg = await api.syncVhostsAndHosts();
      await refreshCore();
      notify("success", "Virtual Hosts Synced", msg);
    } catch (e) {
      notify("error", "Hosts sync failed", String(e));
    } finally {
      setSyncingHosts(false);
    }
  };

  const handleTrustCa = async () => {
    try {
      const msg = await api.trustRootCa();
      await refreshCore();
      notify("success", "Root CA Trusted", msg);
    } catch (e) {
      notify("error", "Could not trust Root CA", String(e));
    }
  };

  const handleToggleSiteSsl = async (siteName: string, enable: boolean) => {
    try {
      const updated = await api.toggleSiteSsl(siteName, enable);
      setSites(updated);
      notify(
        "success",
        `${enable ? "Enabled" : "Disabled"} SSL for ${siteName}`
      );
    } catch (e) {
      notify("error", "SSL toggle failed", String(e));
    }
  };

  const handleKillPid = async (pid: number, processName: string) => {
    try {
      const msg = await api.killPortProcess(pid);
      notify("success", `Stopped ${processName}`, msg);
      await refreshPorts();
    } catch (e) {
      notify("error", `Could not kill PID ${pid}`, String(e));
    }
  };

  const handleSaveConfig = async (next: AppConfig) => {
    try {
      const saved = await api.updateConfig(next);
      setConfig(saved);
      await refreshCore();
      notify("success", "Settings saved");
    } catch (e) {
      notify("error", "Failed to save settings", String(e));
    }
  };

  const handleCheckAppUpdate = async () => {
    setCheckingAppUpdate(true);
    try {
      const info = await api.checkAppUpdate();
      setAppUpdate(info);
      if (info.updateAvailable) {
        notify(
          "success",
          `DevDock v${info.latestVersion} available`,
          "Click Update to download and install."
        );
      } else {
        notify(
          "info",
          "DevDock is up to date",
          `You are running the latest version (v${info.currentVersion}).`
        );
      }
    } catch (e) {
      notify("error", "Update check failed", String(e));
    } finally {
      setCheckingAppUpdate(false);
    }
  };

  const handleInstallAppUpdate = async () => {
    if (appUpdate && !appUpdate.downloadUrl) {
      safeOpenExternal(appUpdate.releaseUrl);
      return;
    }
    setInstallingAppUpdate(true);
    try {
      const msg = await api.installAppUpdate(false);
      notify("success", "Update Ready", msg);
    } catch (e) {
      notify("error", "App update failed", String(e));
    } finally {
      setInstallingAppUpdate(false);
    }
  };

  const handleSyncPath = async (enable: boolean) => {
    try {
      const msg = await api.syncWindowsPath(enable);
      await refreshTelemetry();
      notify("success", enable ? "Windows PATH Updated" : "Windows PATH Cleaned", msg);
    } catch (e) {
      notify("error", "PATH update failed", String(e));
    }
  };

  const handleQuickCreate = async (name: string, template: string) => {
    try {
      const msg = await api.quickCreateProject(name, template);
      await refreshCore();
      notify("success", "Project Created", msg);
    } catch (e) {
      notify("error", "Project creation failed", String(e));
      throw e;
    }
  };

  const handleLinkProject = async (
    path: string,
    customDomain: string,
    docRoot: string | null,
    sslEnabled: boolean,
    syncHosts: boolean
  ) => {
    try {
      const updated = await api.linkExistingProject(
        path,
        customDomain,
        docRoot,
        sslEnabled,
        syncHosts
      );
      setSites(updated);
      notify(
        "success",
        "Project Linked!",
        `${customDomain} is ready — click the URL to auto-start & open.`
      );
    } catch (e) {
      notify("error", "Failed to link project", String(e));
      throw e;
    }
  };

  const handleUnlinkProject = async (domain: string) => {
    try {
      const updated = await api.unlinkProject(domain);
      setSites(updated);
      notify("info", `Unlinked ${domain}`, "Your project files were untouched.");
    } catch (e) {
      notify("error", "Unlink failed", String(e));
    }
  };

  const handleOpenSiteUrl = async (url: string) => {
    try {
      await api.openSiteUrl(url);
      await refreshCore();
    } catch (e) {
      notify("error", "Could not open site", String(e));
    }
  };

  const handleOpenDbManager = async (toolId: string) => {
    try {
      const msg = await api.openDbManager(toolId);
      await refreshCore();
      notify("success", "Database Manager Ready", msg);
    } catch (e) {
      notify("error", `Could not open ${toolId}`, String(e));
      throw e;
    }
  };

  const handleAutoWireEnv = async (projectPath: string, siteUrl: string) => {
    try {
      const msg = await api.autoWireProjectEnv(projectPath, siteUrl);
      notify("success", "Project .env Synced", msg);
    } catch (e) {
      notify("error", "Could not sync .env", String(e));
    }
  };

  const safeOpenTerminal = useCallback(
    (dir?: string) => {
      void api
        .openDevTerminal(dir)
        .catch((e) => notify("error", "Terminal error", String(e)));
    },
    [notify]
  );

  const safeOpenExternal = useCallback(
    (target: string) => {
      void api
        .openExternal(target)
        .catch((e) => notify("error", "Could not open target", String(e)));
    },
    [notify]
  );

  const webServerRunning = services.some(
    (s) => (s.id === "nginx" || s.id === "apache") && s.running
  );

  const runningCount = services.filter((s) => s.running).length;
  const installedServiceCount = services.filter((s) => s.installed).length;
  const updatesCount = runtimes.filter((r) => r.updateAvailable).length;
  const conflictsCount = ports.filter(
    (p) => p.conflictsWith && !p.isDevdockManaged
  ).length;

  return (
    <div className="h-screen w-screen flex flex-col bg-slate-100 dark:bg-[#090E1A] text-slate-900 dark:text-slate-100 overflow-hidden">
      <div className="flex-1 flex min-h-0">
        <Sidebar
          activeTab={activeTab}
          onSelectTab={setActiveTab}
          appVersion={appVersion}
          appUpdateAvailable={Boolean(appUpdate?.updateAvailable)}
          runningCount={runningCount}
          installedServiceCount={installedServiceCount}
          updatesCount={updatesCount}
          conflictsCount={conflictsCount}
          busyAll={busyAll}
          onStartAll={handleStartAll}
          onStopAll={handleStopAll}
          onOpenTerminal={() => safeOpenTerminal()}
          onOpenDbManager={() => setDbModalOpen(true)}
          onOpenProjectsDir={() => config && safeOpenExternal(config.projectsDir)}
          onOpenCommandPalette={() => setCmdOpen(true)}
        />

        <main className="flex-1 overflow-y-auto px-7 py-6">
          <div className="max-w-6xl mx-auto">
            {activeTab === "overview" && (
              <OverviewPage
                config={config}
                services={services}
                runtimes={runtimes}
                sites={sites}
                downloads={downloads}
                busyService={busyService}
                onStartService={handleStartService}
                onStopService={handleStopService}
                onRestartService={handleRestartService}
                onSwitchVersion={handleSwitchVersion}
                onInstallRecommended={handleInstallRecommended}
                onQuickInstallStarterStack={handleQuickInstallStarterStack}
                onOpenTerminal={() => safeOpenTerminal()}
                onOpenDbManager={() => setDbModalOpen(true)}
                onOpenLinkProject={() => setLinkOpen(true)}
                onOpenSiteUrl={(u) => void handleOpenSiteUrl(u)}
                onOpenExternal={safeOpenExternal}
                onSyncHosts={handleSyncHosts}
                onOpenQuickCreate={() => setCreateOpen(true)}
                onNavigate={setActiveTab}
              />
            )}

            {activeTab === "runtimes" && (
              <RuntimesPage
                runtimes={runtimes}
                downloads={downloads}
                checkingUpdates={checkingUpdates}
                onCheckUpdates={handleCheckUpdates}
                onInstall={handleInstallRuntime}
                onSwitch={handleSwitchVersion}
                onUninstall={handleUninstallRuntime}
                onOpenExternal={safeOpenExternal}
              />
            )}

            {activeTab === "databases" && (
              <DatabasesPage
                mariadbService={services.find((s) => s.id === "mariadb")}
                postgresService={services.find((s) => s.id === "postgres")}
                onStartService={handleStartService}
                onInstallRuntime={handleInstallRecommended}
                onOpenDbManager={() => setDbModalOpen(true)}
                onOpenExternal={safeOpenExternal}
                onNotify={notify}
              />
            )}

            {activeTab === "env" && (
              <EnvPage
                runtimes={runtimes}
                onSwitchVersion={handleSwitchVersion}
                onSyncPath={handleSyncPath}
                onOpenExternal={safeOpenExternal}
                onNotify={notify}
              />
            )}

            {activeTab === "sites" && (
              <SitesPage
                sites={sites}
                sslStatus={sslStatus}
                webServerRunning={webServerRunning}
                projectsDir={config?.projectsDir ?? ""}
                domainSuffix={config?.domainSuffix ?? "test"}
                syncingHosts={syncingHosts}
                onSyncHosts={handleSyncHosts}
                onTrustCa={handleTrustCa}
                onStartAll={handleStartAll}
                onToggleSiteSsl={handleToggleSiteSsl}
                onUnlinkProject={(d) => void handleUnlinkProject(d)}
                onOpenQuickCreate={() => setCreateOpen(true)}
                onOpenLinkProject={() => setLinkOpen(true)}
                onOpenSiteUrl={(u) => void handleOpenSiteUrl(u)}
                onOpenExternal={safeOpenExternal}
                onOpenVscode={(p) =>
                  void api
                    .openInVscode(p)
                    .catch((e) => notify("error", "VS Code not found", String(e)))
                }
                onOpenTerminal={(dir) => safeOpenTerminal(dir)}
                onAutoWireEnv={(p, u) => void handleAutoWireEnv(p, u)}
              />
            )}

            {activeTab === "php" && (
              <PhpPage
                phpRuntime={runtimes.find((r) => r.id === "php")}
                onSwitchPhp={(v) => void handleSwitchVersion("php", v)}
                onInstallPhp={() => handleInstallRecommended("php")}
                onOpenExternal={safeOpenExternal}
                onNotify={notify}
              />
            )}

            {activeTab === "doctor" && (
              <DoctorPage
                ports={ports}
                scanning={scanningPorts}
                onRefresh={refreshPorts}
                onRefreshAll={async () => {
                  await Promise.all([refreshCore(), refreshPorts(), refreshTelemetry()]);
                }}
                onKillPid={handleKillPid}
                onNavigate={setActiveTab}
                onNotify={notify}
              />
            )}

            {activeTab === "logs" && <LogsPage onNotify={notify} />}

            {activeTab === "settings" && config && (
              <SettingsPage
                config={config}
                appDataPath={appDataPath}
                appVersion={appVersion}
                appUpdate={appUpdate}
                appUpdateProgress={appUpdateProgress}
                checkingAppUpdate={checkingAppUpdate}
                installingAppUpdate={installingAppUpdate}
                telemetry={telemetry}
                sslStatus={sslStatus}
                onSaveConfig={handleSaveConfig}
                onSyncPath={handleSyncPath}
                onTrustCa={handleTrustCa}
                onCheckAppUpdate={handleCheckAppUpdate}
                onInstallAppUpdate={handleInstallAppUpdate}
                onOpenExternal={safeOpenExternal}
              />
            )}
          </div>
        </main>
      </div>

      <StatusBar
        config={config}
        telemetry={telemetry}
        sslStatus={sslStatus}
        runningCount={runningCount}
        onNavigate={setActiveTab}
      />

      <CommandPalette
        open={cmdOpen}
        onClose={() => setCmdOpen(false)}
        onNavigate={setActiveTab}
        onStartAll={handleStartAll}
        onStopAll={handleStopAll}
        onCheckUpdates={handleCheckUpdates}
        onOpenTerminal={() => safeOpenTerminal()}
        onSyncHosts={handleSyncHosts}
        onTrustCa={handleTrustCa}
        onOpenQuickCreate={() => setCreateOpen(true)}
      />

      <QuickCreateModal
        open={createOpen}
        domainSuffix={config?.domainSuffix ?? "test"}
        onClose={() => setCreateOpen(false)}
        onCreate={handleQuickCreate}
      />

      <LinkProjectModal
        open={linkOpen}
        domainSuffix={config?.domainSuffix ?? "test"}
        onClose={() => setLinkOpen(false)}
        onLink={handleLinkProject}
      />

      <DbManagerModal
        open={dbModalOpen}
        runtimes={runtimes}
        onClose={() => setDbModalOpen(false)}
        onInstall={handleInstallRuntime}
        onOpenDbManager={handleOpenDbManager}
      />

      <ToastStack
        toasts={toasts}
        onDismiss={(id) =>
          setToasts((prev) => prev.filter((t) => t.id !== id))
        }
      />
    </div>
  );
}
