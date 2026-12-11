import { useState } from "react";
import { Check, Download, FolderOpen, RefreshCw, Save, Terminal } from "lucide-react";
import { api } from "../api";
import type { DashboardOverview } from "../types";

interface Props {
  data: DashboardOverview;
  onRefresh: () => void;
  notify: (msg: string, kind?: "ok" | "error" | "info") => void;
}

export function ToolsSettingsTab({ data, onRefresh, notify }: Props) {
  const [tld, setTld] = useState(data.config.tld);
  const [httpPort, setHttpPort] = useState(String(data.config.http_port));
  const [httpsPort, setHttpsPort] = useState(String(data.config.https_port));
  const [workers, setWorkers] = useState(String(data.config.php_workers));
  const [manageHosts, setManageHosts] = useState(data.config.manage_hosts);
  const [autostartWeb, setAutostartWeb] = useState(data.config.autostart_web);
  const [editor, setEditor] = useState(data.config.editor);
  const [mailEnabled, setMailEnabled] = useState(data.config.mail.enabled);
  const [mailPort, setMailPort] = useState(String(data.config.mail.port));

  async function saveSettings() {
    try {
      const warnings = await api.updateSettings({
        tld,
        http_port: Number(httpPort),
        https_port: Number(httpsPort),
        php_workers: Number(workers),
        manage_hosts: manageHosts,
        autostart_web: autostartWeb,
        editor,
        mail_enabled: mailEnabled,
        mail_port: Number(mailPort),
      });
      notify("Settings saved", "ok");
      warnings.forEach((w) => notify(w, "info"));
      onRefresh();
    } catch (e) {
      notify(String(e), "error");
    }
  }

  return (
    <div className="grid-2">
      {/* CLI Tools & Shims */}
      <div className="card">
        <div className="card-header">
          <span className="card-title">
            <Terminal size={16} /> CLI Shims & Package Managers
          </span>
          <span className={`badge ${data.tools.on_path ? "badge-green" : "badge-amber"}`}>
            {data.tools.on_path ? "On User PATH" : "Not on PATH"}
          </span>
        </div>

        <p className="muted" style={{ marginTop: 0 }}>
          Shims in <code className="mono">{data.tools.bin_dir}</code> automatically pick the right PHP, Node.js,
          Composer, or database client version based on your current project folder or{" "}
          <code>.php-version</code> / <code>.node-version</code>.
        </p>

        <div className="row-wrap" style={{ marginBottom: 14 }}>
          {!data.tools.on_path && (
            <button
              className="btn btn-primary btn-sm"
              onClick={async () => {
                try {
                  await api.toolsAddToPath();
                  notify("Added shim directory to User PATH (restart terminals to take effect)", "ok");
                  onRefresh();
                } catch (e) {
                  notify(String(e), "error");
                }
              }}
            >
              <Check size={12} /> Add to User PATH
            </button>
          )}
          <button
            className="btn btn-sm"
            onClick={async () => {
              await api.toolsInstallShims();
              notify("Re-installed CLI shims", "ok");
              onRefresh();
            }}
          >
            <RefreshCw size={12} /> Refresh Shims
          </button>
          <button
            className={`btn btn-sm ${data.tools.composer_installed ? "" : "btn-primary"}`}
            disabled={data.tasks.some((t) => t.status === "running" && t.key === "install:composer")}
            onClick={async () => {
              try {
                await api.toolsInstallComposer();
                notify("Installing/updating Composer…");
                onRefresh();
              } catch (e) {
                notify(String(e), "error");
              }
            }}
          >
            <Download size={12} />{" "}
            {data.tasks.some((t) => t.status === "running" && t.key === "install:composer")
              ? "Installing…"
              : data.tools.composer_installed
              ? "Update Composer"
              : "Install Composer"}
          </button>
          <button className="btn btn-sm" onClick={() => api.openPath(data.tools.bin_dir)}>
            <FolderOpen size={12} /> Open Bin Folder
          </button>
        </div>

        <div className="dim" style={{ fontSize: 11.5, marginBottom: 6 }}>
          Available shimmed commands:
        </div>
        <div className="row-wrap" style={{ gap: 6 }}>
          {data.tools.shims.map((s) => (
            <span key={s} className="badge mono">
              {s}
            </span>
          ))}
        </div>
      </div>

      {/* Global Settings */}
      <div className="card">
        <div className="card-header">
          <span className="card-title">Global Settings</span>
          <button className="btn btn-primary btn-sm" onClick={saveSettings}>
            <Save size={12} /> Save Settings
          </button>
        </div>

        <div className="grid-2">
          <div className="field">
            <label>Local TLD</label>
            <input className="input mono" value={tld} onChange={(e) => setTld(e.target.value)} />
          </div>
          <div className="field">
            <label>Editor Command</label>
            <input className="input mono" value={editor} onChange={(e) => setEditor(e.target.value)} placeholder="code" />
          </div>
          <div className="field">
            <label>HTTP Port</label>
            <input className="input mono" value={httpPort} onChange={(e) => setHttpPort(e.target.value)} />
          </div>
          <div className="field">
            <label>HTTPS Port</label>
            <input className="input mono" value={httpsPort} onChange={(e) => setHttpsPort(e.target.value)} />
          </div>
          <div className="field">
            <label>PHP FastCGI Workers (per version)</label>
            <input className="input mono" value={workers} onChange={(e) => setWorkers(e.target.value)} />
          </div>
          <div className="field">
            <label>Mail Catcher SMTP Port</label>
            <input className="input mono" value={mailPort} onChange={(e) => setMailPort(e.target.value)} />
          </div>
        </div>

        <div className="stack" style={{ gap: 8, marginTop: 4 }}>
          <label className="row" style={{ cursor: "pointer" }}>
            <input type="checkbox" checked={manageHosts} onChange={(e) => setManageHosts(e.target.checked)} />
            <span>Automatically manage Windows hosts file entries</span>
          </label>
          <label className="row" style={{ cursor: "pointer" }}>
            <input type="checkbox" checked={autostartWeb} onChange={(e) => setAutostartWeb(e.target.checked)} />
            <span>Automatically start Nginx & PHP pools when DevStation launches</span>
          </label>
          <label className="row" style={{ cursor: "pointer" }}>
            <input type="checkbox" checked={mailEnabled} onChange={(e) => setMailEnabled(e.target.checked)} />
            <span>Enable built-in SMTP Mail Catcher</span>
          </label>
        </div>
      </div>
    </div>
  );
}
