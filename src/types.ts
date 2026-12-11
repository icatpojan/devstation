export interface LinkedSite {
  name: string;
  path: string;
}

export interface SiteSettings {
  php?: string | null;
  node?: string | null;
  secured: boolean;
  proxy?: string | null;
  web_root?: string | null;
}

export interface MailSettings {
  enabled: boolean;
  port: number;
}

export interface Config {
  tld: string;
  http_port: number;
  https_port: number;
  default_php?: string | null;
  default_node?: string | null;
  nginx_version?: string | null;
  parked: string[];
  linked: LinkedSite[];
  sites: Record<string, SiteSettings>;
  mail: MailSettings;
  php_workers: number;
  manage_hosts: boolean;
  autostart_web: boolean;
  editor: string;
}

export interface CaStatus {
  exists: boolean;
  trusted: boolean;
  path: string;
}

export interface PhpPool {
  minor: string;
  version: string;
  ports: number[];
  running: number;
}

export interface WebStatus {
  nginx_available: string[];
  nginx_installed: string[];
  nginx_version?: string | null;
  running: boolean;
  pid?: number | null;
  last_exit?: string | null;
  http_port: number;
  https_port: number;
  conf_path: string;
  pools: PhpPool[];
  ca: CaStatus;
}

export interface Site {
  name: string;
  domain: string;
  url: string;
  path: string;
  web_root: string;
  source: "parked" | "linked";
  framework?: string | null;
  php?: string | null;
  php_isolated: boolean;
  node?: string | null;
  secured: boolean;
  proxy?: string | null;
  has_env: boolean;
}

export interface PhpRelease {
  version: string;
  minor: string;
  url: string;
  installed: boolean;
}

export interface PhpInstall {
  version: string;
  minor: string;
  path: string;
  is_default: boolean;
  ini_path: string;
  fcgi_port: number;
}

export interface PhpExtension {
  name: string;
  enabled: boolean;
  zend: boolean;
}

export interface PhpIniSettings {
  memory_limit: string;
  upload_max_filesize: string;
  post_max_size: string;
  max_execution_time: string;
  raw: string;
}

export interface NodeRelease {
  version: string;
  major: string;
  lts?: string | null;
  date: string;
  installed: boolean;
}

export interface NodeInstall {
  version: string;
  major: string;
  path: string;
  is_default: boolean;
}

export interface ServiceInfo {
  id: string;
  name: string;
  category: string;
  available: string[];
  installed: string[];
  version?: string | null;
  port: number;
  autostart: boolean;
  running: boolean;
  pid?: number | null;
  started_at?: string | null;
  last_exit?: string | null;
  config_path?: string | null;
  log_path: string;
  data_path?: string | null;
  connection?: string | null;
}

export interface ToolsStatus {
  bin_dir: string;
  on_path: boolean;
  hf_installed: boolean;
  composer_installed: boolean;
  shims: string[];
}

export interface Task {
  id: string;
  key: string;
  title: string;
  status: "running" | "done" | "failed";
  progress?: number | null;
  message: string;
  started_at: string;
}

export interface MailSummary {
  id: string;
  from: string;
  to: string[];
  subject: string;
  date: string;
  size: number;
  has_html: boolean;
  attachments: number;
  read: boolean;
}

export interface MailAttachment {
  name: string;
  content_type: string;
  size: number;
}

export interface MailDetail {
  summary: MailSummary;
  text?: string | null;
  html?: string | null;
  headers: [string, string][];
  attachments: MailAttachment[];
  raw: string;
}

export interface LogSource {
  id: string;
  label: string;
  group: string;
  path: string;
  size: number;
}

export interface LogChunk {
  content: string;
  offset: number;
  reset: boolean;
}

export interface DashboardOverview {
  config: Config;
  web: WebStatus;
  sites: Site[];
  php: PhpInstall[];
  node: NodeInstall[];
  services: ServiceInfo[];
  tools: ToolsStatus;
  mail_unread: number;
  mail_running?: string | null;
  tasks: Task[];
  data_dir: string;
}
