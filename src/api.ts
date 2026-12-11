import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  DashboardOverview,
  LogChunk,
  LogSource,
  MailDetail,
  MailSummary,
  NodeInstall,
  NodeRelease,
  PhpExtension,
  PhpIniSettings,
  PhpInstall,
  PhpRelease,
  ServiceInfo,
  Site,
  Task,
  ToolsStatus,
  WebStatus,
} from "./types";

export async function pickFolder(title = "Select Folder"): Promise<string | null> {
  const res = await open({ directory: true, multiple: false, title });
  return typeof res === "string" ? res : null;
}

export const api = {
  getOverview: () => invoke<DashboardOverview>("get_overview"),
  tasksList: () => invoke<Task[]>("tasks_list"),
  tasksClear: () => invoke<void>("tasks_clear"),

  updateSettings: (patch: {
    tld?: string;
    http_port?: number;
    https_port?: number;
    php_workers?: number;
    manage_hosts?: boolean;
    autostart_web?: boolean;
    editor?: string;
    mail_enabled?: boolean;
    mail_port?: number;
  }) => invoke<string[]>("update_settings", { patch }),

  openPath: (target: string) => invoke<void>("open_path", { target }),
  openTerminal: (dir: string, cmdline?: string) => invoke<void>("open_terminal", { dir, cmdline }),
  openInEditor: (dir: string) => invoke<void>("open_in_editor", { dir }),

  sitesList: () => invoke<Site[]>("sites_list"),
  sitePark: (dir: string) => invoke<string[]>("site_park", { dir }),
  siteUnpark: (dir: string) => invoke<string[]>("site_unpark", { dir }),
  siteLink: (dir: string, name?: string) => invoke<string[]>("site_link", { dir, name }),
  siteUnlink: (name: string) => invoke<string[]>("site_unlink", { name }),
  siteUpdate: (
    name: string,
    patch: {
      php?: string | null;
      node?: string | null;
      secured?: boolean;
      proxy?: string | null;
      web_root?: string | null;
    }
  ) => invoke<string[]>("site_update", { name, patch }),
  siteCreate: (name: string, template: string) => invoke<string>("site_create", { name, template }),
  siteReadEnv: (name: string) => invoke<string>("site_read_env", { name }),
  siteWriteEnv: (name: string, content: string) => invoke<void>("site_write_env", { name, content }),

  webStatus: () => invoke<WebStatus>("web_status"),
  webInstallNginx: (version: string) => invoke<string>("web_install_nginx", { version }),
  webSetNginxVersion: (version: string) => invoke<void>("web_set_nginx_version", { version }),
  webStart: () => invoke<string[]>("web_start"),
  webStop: () => invoke<void>("web_stop"),
  webReload: () => invoke<string[]>("web_reload"),
  caTrust: () => invoke<void>("ca_trust"),
  caUntrust: () => invoke<void>("ca_untrust"),

  phpList: () => invoke<PhpInstall[]>("php_list"),
  phpAvailable: () => invoke<PhpRelease[]>("php_available"),
  phpInstall: (version: string, url: string) => invoke<string>("php_install", { version, url }),
  phpUninstall: (version: string) => invoke<void>("php_uninstall", { version }),
  phpSetDefault: (minor: string) => invoke<void>("php_set_default", { minor }),
  phpExtensions: (version: string) => invoke<PhpExtension[]>("php_extensions", { version }),
  phpSetExtension: (version: string, name: string, enabled: boolean) =>
    invoke<void>("php_set_extension", { version, name, enabled }),
  phpIniRead: (version: string) => invoke<PhpIniSettings>("php_ini_read", { version }),
  phpIniSaveQuick: (
    version: string,
    memoryLimit: string,
    uploadMaxFilesize: string,
    postMaxSize: string,
    maxExecutionTime: string
  ) =>
    invoke<void>("php_ini_save_quick", {
      version,
      memoryLimit,
      uploadMaxFilesize,
      postMaxSize,
      maxExecutionTime,
    }),
  phpIniWriteRaw: (version: string, raw: string) => invoke<void>("php_ini_write_raw", { version, raw }),

  nodeList: () => invoke<NodeInstall[]>("node_list"),
  nodeAvailable: () => invoke<NodeRelease[]>("node_available"),
  nodeInstall: (version: string) => invoke<string>("node_install", { version }),
  nodeUninstall: (version: string) => invoke<void>("node_uninstall", { version }),
  nodeSetDefault: (version: string) => invoke<void>("node_set_default", { version }),

  servicesList: () => invoke<ServiceInfo[]>("services_list"),
  serviceInstall: (id: string, version: string) => invoke<string>("service_install", { id, version }),
  serviceUninstall: (id: string, version: string, deleteData: boolean) =>
    invoke<void>("service_uninstall", { id, version, deleteData }),
  serviceStart: (id: string) => invoke<void>("service_start", { id }),
  serviceStop: (id: string) => invoke<void>("service_stop", { id }),
  serviceRestart: (id: string) => invoke<void>("service_restart", { id }),
  serviceSettings: (id: string, settings: { version?: string; port?: number; autostart?: boolean }) =>
    invoke<void>("service_settings", { id, ...settings }),
  serviceReadConfig: (id: string) => invoke<string>("service_read_config", { id }),
  serviceWriteConfig: (id: string, content: string) => invoke<void>("service_write_config", { id, content }),

  mailList: () => invoke<MailSummary[]>("mail_list"),
  mailGet: (id: string) => invoke<MailDetail>("mail_get", { id }),
  mailDelete: (id: string) => invoke<void>("mail_delete", { id }),
  mailClear: () => invoke<void>("mail_clear"),
  mailSendTest: () => invoke<void>("mail_send_test"),

  logSources: () => invoke<LogSource[]>("log_sources"),
  logTail: (path: string, maxBytes?: number) => invoke<LogChunk>("log_tail", { path, maxBytes }),
  logReadSince: (path: string, offset: number) => invoke<LogChunk>("log_read_since", { path, offset }),
  logClear: (path: string) => invoke<void>("log_clear", { path }),

  toolsStatus: () => invoke<ToolsStatus>("tools_status"),
  toolsAddToPath: () => invoke<void>("tools_add_to_path"),
  toolsInstallShims: () => invoke<void>("tools_install_shims"),
  toolsInstallComposer: () => invoke<string>("tools_install_composer"),
};
