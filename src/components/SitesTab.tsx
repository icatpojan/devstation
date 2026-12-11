import { useState } from "react";
import {
  Code2,
  ExternalLink,
  FileText,
  FolderOpen,
  FolderPlus,
  Link2,
  Lock,
  LockOpen,
  Plus,
  Terminal,
  Trash2,
  Waypoints,
} from "lucide-react";
import { api, pickFolder } from "../api";
import type { DashboardOverview, Site } from "../types";

interface Props {
  data: DashboardOverview;
  onRefresh: () => void;
  notify: (msg: string, kind?: "ok" | "error" | "info") => void;
}

export function SitesTab({ data, onRefresh, notify }: Props) {
  const [search, setSearch] = useState("");
  const [envModal, setEnvModal] = useState<{ site: Site; content: string } | null>(null);
  const [proxyModal, setProxyModal] = useState<{ site: Site; proxy: string; webRoot: string } | null>(null);
  const [createModal, setCreateModal] = useState<{ name: string; template: string } | null>(null);

  const phpMinors = Array.from(new Set(data.php.map((p) => p.minor)));
  const nodeMajors = Array.from(new Set(data.node.map((n) => n.major)));

  const filtered = data.sites.filter(
    (s) =>
      s.name.toLowerCase().includes(search.toLowerCase()) ||
      s.domain.toLowerCase().includes(search.toLowerCase()) ||
      (s.framework ?? "").toLowerCase().includes(search.toLowerCase())
  );

  async function handlePark() {
    const dir = await pickFolder("Select a parent folder to park (subfolders become sites)");
    if (!dir) return;
    try {
      await api.sitePark(dir);
      notify(`Parked ${dir}`, "ok");
      onRefresh();
    } catch (e) {
      notify(String(e), "error");
    }
  }

  async function handleLink() {
    const dir = await pickFolder("Select a project folder to link");
    if (!dir) return;
    try {
      await api.siteLink(dir);
      notify(`Linked ${dir}`, "ok");
      onRefresh();
    } catch (e) {
      notify(String(e), "error");
    }
  }

  async function openEnv(site: Site) {
    try {
      const content = await api.siteReadEnv(site.name);
      setEnvModal({ site, content });
    } catch (e) {
      notify(String(e), "error");
    }
  }

  return (
    <div className="stack">
      <div className="row-wrap">
        <input
          className="input"
          placeholder="Filter sites by name, domain, framework…"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          style={{ width: 280 }}
        />
        <span className="spacer" />
        <button className="btn" onClick={handlePark}>
          <FolderPlus size={14} /> Park Folder
        </button>
        <button className="btn" onClick={handleLink}>
          <Link2 size={14} /> Link Folder
        </button>
        <button
          className="btn btn-primary"
          onClick={() => setCreateModal({ name: "", template: "php" })}
          disabled={data.config.parked.length === 0}
          title={data.config.parked.length === 0 ? "Park a folder first" : "Create project in first parked folder"}
        >
          <Plus size={14} /> New Project
        </button>
      </div>

      {data.config.parked.length > 0 && (
        <div className="card" style={{ padding: "10px 14px" }}>
          <div className="row-wrap" style={{ gap: 10 }}>
            <span className="dim" style={{ fontSize: 12 }}>
              Parked paths:
            </span>
            {data.config.parked.map((p) => (
              <span key={p} className="badge mono">
                {p}
                <button
                  style={{ background: "none", border: "none", color: "var(--text-dim)", cursor: "pointer", padding: 0 }}
                  title="Unpark"
                  onClick={async () => {
                    await api.siteUnpark(p);
                    onRefresh();
                  }}
                >
                  ×
                </button>
              </span>
            ))}
          </div>
        </div>
      )}

      <div className="table-wrap">
        <table>
          <thead>
            <tr>
              <th>Site</th>
              <th>Framework</th>
              <th>PHP</th>
              <th>Node</th>
              <th>HTTPS</th>
              <th style={{ textAlign: "right" }}>Actions</th>
            </tr>
          </thead>
          <tbody>
            {filtered.length === 0 ? (
              <tr>
                <td colSpan={6} className="empty-state">
                  No sites yet. Click <b>Park Folder</b> (e.g. your <code>Sites</code> directory) or{" "}
                  <b>Link Folder</b> to add a project.
                </td>
              </tr>
            ) : (
              filtered.map((site) => (
                <tr key={site.name}>
                  <td>
                    <div className="row" style={{ gap: 6 }}>
                      <button
                        className="link-btn mono"
                        style={{ fontWeight: 600 }}
                        onClick={() => {
                          if (!data.web.running) {
                            notify("Web Server is stopped — click Start in the bottom-left sidebar first", "error");
                            return;
                          }
                          api.openPath(site.url);
                        }}
                      >
                        {site.domain}
                      </button>
                      <ExternalLink size={12} color="var(--text-dim)" />
                      {site.source === "linked" && <span className="badge badge-blue">linked</span>}
                      {site.proxy && <span className="badge badge-amber">proxy → {site.proxy}</span>}
                    </div>
                    <div className="dim mono" style={{ fontSize: 11, marginTop: 2 }}>
                      {site.path}
                    </div>
                  </td>
                  <td>
                    {site.framework ? <span className="badge">{site.framework}</span> : <span className="dim">—</span>}
                  </td>
                  <td>
                    <select
                      className="select"
                      style={{ padding: "3px 6px", fontSize: 12 }}
                      value={site.php_isolated ? site.php ?? "" : ""}
                      onChange={async (e) => {
                        try {
                          await api.siteUpdate(site.name, { php: e.target.value || null });
                          notify(`Updated PHP for ${site.domain}`, "ok");
                          onRefresh();
                        } catch (err) {
                          notify(String(err), "error");
                        }
                      }}
                    >
                      <option value="">Default ({site.php ?? "none"})</option>
                      {phpMinors.map((m) => (
                        <option key={m} value={m}>
                          PHP {m}
                        </option>
                      ))}
                    </select>
                  </td>
                  <td>
                    <select
                      className="select"
                      style={{ padding: "3px 6px", fontSize: 12 }}
                      value={data.config.sites[site.name]?.node ?? ""}
                      onChange={async (e) => {
                        try {
                          await api.siteUpdate(site.name, { node: e.target.value || null });
                          notify(`Updated Node for ${site.domain}`, "ok");
                          onRefresh();
                        } catch (err) {
                          notify(String(err), "error");
                        }
                      }}
                    >
                      <option value="">Default ({site.node ?? "none"})</option>
                      {nodeMajors.map((m) => (
                        <option key={m} value={m}>
                          Node {m}
                        </option>
                      ))}
                    </select>
                  </td>
                  <td>
                    <button
                      className={`btn btn-sm ${site.secured ? "badge-green" : ""}`}
                      onClick={async () => {
                        try {
                          await api.siteUpdate(site.name, { secured: !site.secured });
                          notify(`${site.domain} HTTPS ${!site.secured ? "enabled" : "disabled"}`, "ok");
                          onRefresh();
                        } catch (err) {
                          notify(String(err), "error");
                        }
                      }}
                      title={site.secured ? "Disable HTTPS" : "Enable HTTPS"}
                    >
                      {site.secured ? <Lock size={12} /> : <LockOpen size={12} />}
                      {site.secured ? "HTTPS" : "HTTP"}
                    </button>
                  </td>
                  <td>
                    <div className="row" style={{ justifyContent: "flex-end" }}>
                      <button
                        className="btn btn-icon"
                        title="Edit .env"
                        onClick={() => openEnv(site)}
                      >
                        <FileText size={13} />
                      </button>
                      <button
                        className="btn btn-icon"
                        title="Proxy & Web Root settings"
                        onClick={() =>
                          setProxyModal({
                            site,
                            proxy: site.proxy ?? "",
                            webRoot: data.config.sites[site.name]?.web_root ?? "",
                          })
                        }
                      >
                        <Waypoints size={13} />
                      </button>
                      <button
                        className="btn btn-icon"
                        title="Open in Terminal (with DevStation PATH)"
                        onClick={() => api.openTerminal(site.path)}
                      >
                        <Terminal size={13} />
                      </button>
                      <button
                        className="btn btn-icon"
                        title={`Open in ${data.config.editor || "Editor"}`}
                        onClick={() => api.openInEditor(site.path).catch((e) => notify(String(e), "error"))}
                      >
                        <Code2 size={13} />
                      </button>
                      <button
                        className="btn btn-icon"
                        title="Open Folder"
                        onClick={() => api.openPath(site.path)}
                      >
                        <FolderOpen size={13} />
                      </button>
                      {site.source === "linked" && (
                        <button
                          className="btn btn-icon btn-danger"
                          title="Unlink site"
                          onClick={async () => {
                            await api.siteUnlink(site.name);
                            notify(`Unlinked ${site.name}`, "ok");
                            onRefresh();
                          }}
                        >
                          <Trash2 size={13} />
                        </button>
                      )}
                    </div>
                  </td>
                </tr>
              ))
            )}
          </tbody>
        </table>
      </div>

      {envModal && (
        <div className="modal-backdrop" onClick={() => setEnvModal(null)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <b>.env — {envModal.site.domain}</b>
              <button className="btn btn-sm" onClick={() => setEnvModal(null)}>
                Close
              </button>
            </div>
            <div className="modal-body">
              <textarea
                className="textarea"
                rows={16}
                value={envModal.content}
                onChange={(e) => setEnvModal({ ...envModal, content: e.target.value })}
                placeholder="APP_NAME=MyApp&#10;APP_URL=http://myapp.test"
              />
            </div>
            <div className="modal-footer">
              <button className="btn" onClick={() => setEnvModal(null)}>
                Cancel
              </button>
              <button
                className="btn btn-primary"
                onClick={async () => {
                  try {
                    await api.siteWriteEnv(envModal.site.name, envModal.content);
                    notify(`Saved .env for ${envModal.site.domain}`, "ok");
                    setEnvModal(null);
                    onRefresh();
                  } catch (e) {
                    notify(String(e), "error");
                  }
                }}
              >
                Save .env
              </button>
            </div>
          </div>
        </div>
      )}

      {proxyModal && (
        <div className="modal-backdrop" onClick={() => setProxyModal(null)}>
          <div className="modal" style={{ maxWidth: 480 }} onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <b>Routing — {proxyModal.site.domain}</b>
            </div>
            <div className="modal-body">
              <div className="field">
                <label>Reverse Proxy URL (optional, e.g. http://127.0.0.1:5173 for Vite/Next)</label>
                <input
                  className="input mono"
                  value={proxyModal.proxy}
                  onChange={(e) => setProxyModal({ ...proxyModal, proxy: e.target.value })}
                  placeholder="http://127.0.0.1:3000"
                />
              </div>
              <div className="field">
                <label>Relative Web Root (optional, leave empty for auto-detect)</label>
                <input
                  className="input mono"
                  value={proxyModal.webRoot}
                  onChange={(e) => setProxyModal({ ...proxyModal, webRoot: e.target.value })}
                  placeholder="public"
                />
              </div>
            </div>
            <div className="modal-footer">
              <button className="btn" onClick={() => setProxyModal(null)}>
                Cancel
              </button>
              <button
                className="btn btn-primary"
                onClick={async () => {
                  try {
                    await api.siteUpdate(proxyModal.site.name, {
                      proxy: proxyModal.proxy.trim() || null,
                      web_root: proxyModal.webRoot.trim() || null,
                    });
                    notify(`Updated routing for ${proxyModal.site.domain}`, "ok");
                    setProxyModal(null);
                    onRefresh();
                  } catch (e) {
                    notify(String(e), "error");
                  }
                }}
              >
                Save & Reload Nginx
              </button>
            </div>
          </div>
        </div>
      )}

      {createModal && (
        <div className="modal-backdrop" onClick={() => setCreateModal(null)}>
          <div className="modal" style={{ maxWidth: 440 }} onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <b>Create New Project</b>
            </div>
            <div className="modal-body">
              <div className="field">
                <label>Project Name (created in {data.config.parked[0]})</label>
                <input
                  className="input"
                  value={createModal.name}
                  onChange={(e) => setCreateModal({ ...createModal, name: e.target.value })}
                  placeholder="my-app"
                  autoFocus
                />
              </div>
              <div className="field">
                <label>Template</label>
                <select
                  className="select"
                  value={createModal.template}
                  onChange={(e) => setCreateModal({ ...createModal, template: e.target.value })}
                >
                  <option value="php">Plain PHP (phpinfo)</option>
                  <option value="html">Static HTML</option>
                  <option value="laravel">Laravel (via Composer)</option>
                </select>
              </div>
            </div>
            <div className="modal-footer">
              <button className="btn" onClick={() => setCreateModal(null)}>
                Cancel
              </button>
              <button
                className="btn btn-primary"
                disabled={!createModal.name.trim()}
                onClick={async () => {
                  try {
                    await api.siteCreate(createModal.name.trim(), createModal.template);
                    notify(
                      createModal.template === "laravel"
                        ? "Creating Laravel project in background…"
                        : `Created ${createModal.name}`,
                      "ok"
                    );
                    setCreateModal(null);
                    onRefresh();
                  } catch (e) {
                    notify(String(e), "error");
                  }
                }}
              >
                Create
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
