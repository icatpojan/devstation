import {
  CheckCircle2,
  Circle,
  Database,
  FolderGit2,
  Globe,
  Mail,
  Play,
  RefreshCw,
  ShieldCheck,
  Square,
  Terminal,
} from "lucide-react";
import { api } from "../api";
import type { DashboardOverview } from "../types";

interface Props {
  data: DashboardOverview;
  onNavigate: (tab: string) => void;
  onRefresh: () => void;
  notify: (msg: string, kind?: "ok" | "error" | "info") => void;
}

export function OverviewTab({ data, onNavigate, onRefresh, notify }: Props) {
  const runningServices = data.services.filter((s) => s.running);
  const installedServices = data.services.filter((s) => s.installed.length > 0);
  const defPhp = data.php.find((p) => p.is_default)?.version ?? "Not installed";
  const defNode = data.node.find((n) => n.is_default)?.version ?? "Not installed";

  const checklist = [
    {
      label: "Nginx web server installed",
      done: data.web.nginx_installed.length > 0,
      action: () => onNavigate("runtimes"),
      cta: "Install Nginx",
    },
    {
      label: "At least one PHP version installed",
      done: data.php.length > 0,
      action: () => onNavigate("runtimes"),
      cta: "Install PHP",
    },
    {
      label: "Composer installed",
      done: data.tools.composer_installed,
      action: async () => {
        try {
          await api.toolsInstallComposer();
          notify("Installing Composer in background…");
          onRefresh();
        } catch (e) {
          notify(String(e), "error");
        }
      },
      cta: data.tasks.some((t) => t.status === "running" && t.key === "install:composer")
        ? "Installing…"
        : "Install Composer",
    },
    {
      label: "CLI shims added to PATH",
      done: data.tools.on_path,
      action: async () => {
        try {
          await api.toolsAddToPath();
          notify("Added DevStation bin folder to User PATH", "ok");
          onRefresh();
        } catch (e) {
          notify(String(e), "error");
        }
      },
      cta: "Add to PATH",
    },
    {
      label: "Local CA certificate trusted for HTTPS",
      done: data.web.ca.trusted,
      action: async () => {
        try {
          await api.caTrust();
          notify("DevStation Local CA trusted", "ok");
          onRefresh();
        } catch (e) {
          notify(String(e), "error");
        }
      },
      cta: "Trust CA",
    },
  ];

  async function toggleWeb() {
    try {
      if (data.web.running) {
        await api.webStop();
        notify("Web server stopped", "ok");
      } else {
        const warnings = await api.webStart();
        notify("Web server started", "ok");
        warnings.forEach((w) => notify(w, "info"));
      }
      onRefresh();
    } catch (e) {
      notify(String(e), "error");
    }
  }

  return (
    <div className="stack">
      <div className="grid-3">
        <div className="card">
          <div className="card-header">
            <span className="card-title">
              <Globe size={16} /> Web Server
            </span>
            <span className={`badge ${data.web.running ? "badge-green" : ""}`}>
              <span className={`dot ${data.web.running ? "on" : ""}`} />
              {data.web.running ? "Running" : "Stopped"}
            </span>
          </div>
          <div className="stat-value">
            {data.web.nginx_version ? `Nginx ${data.web.nginx_version}` : "Not installed"}
          </div>
          <div className="muted" style={{ marginBottom: 12 }}>
            HTTP :{data.web.http_port} · HTTPS :{data.web.https_port} · .{data.config.tld}
          </div>
          <div className="row">
            <button
              className={`btn btn-sm ${data.web.running ? "btn-danger" : "btn-primary"}`}
              onClick={toggleWeb}
              disabled={!data.web.nginx_version}
            >
              {data.web.running ? <Square size={13} /> : <Play size={13} />}
              {data.web.running ? "Stop" : "Start"}
            </button>
            {data.web.running && (
              <button
                className="btn btn-sm"
                onClick={async () => {
                  try {
                    await api.webReload();
                    notify("Nginx reloaded", "ok");
                    onRefresh();
                  } catch (e) {
                    notify(String(e), "error");
                  }
                }}
              >
                <RefreshCw size={13} /> Reload
              </button>
            )}
          </div>
        </div>

        <div className="card">
          <div className="card-header">
            <span className="card-title">
              <FolderGit2 size={16} /> Local Sites
            </span>
            <button className="btn btn-sm" onClick={() => onNavigate("sites")}>
              Manage
            </button>
          </div>
          <div className="stat-value">{data.sites.length}</div>
          <div className="muted">
            {data.config.parked.length} parked folder{data.config.parked.length === 1 ? "" : "s"} ·{" "}
            {data.config.linked.length} linked
          </div>
        </div>

        <div className="card">
          <div className="card-header">
            <span className="card-title">
              <Database size={16} /> Services
            </span>
            <button className="btn btn-sm" onClick={() => onNavigate("services")}>
              Manage
            </button>
          </div>
          <div className="stat-value">
            {runningServices.length} / {installedServices.length}
          </div>
          <div className="muted">
            {runningServices.length > 0
              ? runningServices.map((s) => `${s.name} :${s.port}`).join(", ")
              : "No services running"}
          </div>
        </div>
      </div>

      <div className="grid-2">
        <div className="card">
          <div className="card-header">
            <span className="card-title">
              <Terminal size={16} /> Active Runtimes & Mail
            </span>
          </div>
          <div className="stack" style={{ gap: 10 }}>
            <div className="row">
              <span className="muted" style={{ width: 110 }}>
                Default PHP
              </span>
              <span className="mono">{defPhp}</span>
              <span className="spacer" />
              <span className="badge">{data.php.length} installed</span>
            </div>
            <div className="row">
              <span className="muted" style={{ width: 110 }}>
                Default Node
              </span>
              <span className="mono">{defNode}</span>
              <span className="spacer" />
              <span className="badge">{data.node.length} installed</span>
            </div>
            <div className="row">
              <span className="muted" style={{ width: 110 }}>
                Mail Catcher
              </span>
              <span className="mono">{data.mail_running ?? "Disabled"}</span>
              <span className="spacer" />
              <button className="btn btn-sm" onClick={() => onNavigate("mail")}>
                <Mail size={13} /> {data.mail_unread} unread
              </button>
            </div>
            <div className="row">
              <span className="muted" style={{ width: 110 }}>
                Data Folder
              </span>
              <span className="mono dim" style={{ overflow: "hidden", textOverflow: "ellipsis" }}>
                {data.data_dir}
              </span>
              <span className="spacer" />
              <button className="btn btn-sm" onClick={() => api.openPath(data.data_dir)}>
                Open
              </button>
            </div>
          </div>
        </div>

        <div className="card">
          <div className="card-header">
            <span className="card-title">
              <ShieldCheck size={16} /> Environment Checklist
            </span>
          </div>
          <div className="stack" style={{ gap: 8 }}>
            {checklist.map((item) => (
              <div key={item.label} className="row">
                {item.done ? (
                  <CheckCircle2 size={16} color="var(--green)" />
                ) : (
                  <Circle size={16} color="var(--text-dim)" />
                )}
                <span style={{ color: item.done ? "var(--text)" : "var(--text-muted)" }}>{item.label}</span>
                <span className="spacer" />
                {!item.done && (
                  <button className="btn btn-sm btn-primary" onClick={item.action}>
                    {item.cta}
                  </button>
                )}
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
