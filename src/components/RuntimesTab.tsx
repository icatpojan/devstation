import { useEffect, useState } from "react";
import { Download, Globe, Play, RefreshCw, Settings2, ShieldCheck, Square, Star, Trash2 } from "lucide-react";
import { api } from "../api";
import type { DashboardOverview, NodeRelease, PhpExtension, PhpIniSettings, PhpRelease } from "../types";

interface Props {
  data: DashboardOverview;
  onRefresh: () => void;
  notify: (msg: string, kind?: "ok" | "error" | "info") => void;
}

export function RuntimesTab({ data, onRefresh, notify }: Props) {
  const [phpAvail, setPhpAvail] = useState<PhpRelease[]>([]);
  const [nodeAvail, setNodeAvail] = useState<NodeRelease[]>([]);
  const [loadingAvail, setLoadingAvail] = useState(false);

  const [extModal, setExtModal] = useState<{ version: string; list: PhpExtension[] } | null>(null);
  const [iniModal, setIniModal] = useState<{ version: string; data: PhpIniSettings; tab: "quick" | "raw" } | null>(null);

  const isInstalling = (key: string) =>
    data.tasks.find((t) => t.status === "running" && t.key === key);

  async function loadAvailable() {
    setLoadingAvail(true);
    try {
      const [p, n] = await Promise.all([api.phpAvailable(), api.nodeAvailable()]);
      setPhpAvail(p);
      setNodeAvail(n);
    } catch (e) {
      notify(`Could not fetch release lists: ${e}`, "error");
    } finally {
      setLoadingAvail(false);
    }
  }

  useEffect(() => {
    loadAvailable();
  }, []);

  async function openExtensions(version: string) {
    try {
      const list = await api.phpExtensions(version);
      setExtModal({ version, list });
    } catch (e) {
      notify(String(e), "error");
    }
  }

  async function openIni(version: string) {
    try {
      const ini = await api.phpIniRead(version);
      setIniModal({ version, data: ini, tab: "quick" });
    } catch (e) {
      notify(String(e), "error");
    }
  }

  return (
    <div className="stack">
      {/* Web Server & CA */}
      <div className="card">
        <div className="card-header">
          <span className="card-title">
            <Globe size={16} /> Nginx Web Server & Local TLS
          </span>
          <div className="row">
            {data.web.ca.trusted ? (
              <button
                className="btn btn-sm badge-green"
                onClick={async () => {
                  try {
                    await api.caUntrust();
                    notify("Removed Local CA from user trust store", "ok");
                    onRefresh();
                  } catch (e) {
                    notify(String(e), "error");
                  }
                }}
              >
                <ShieldCheck size={13} /> CA Trusted
              </button>
            ) : (
              <button
                className="btn btn-sm"
                onClick={async () => {
                  try {
                    await api.caTrust();
                    notify("Trusted DevStation Local CA", "ok");
                    onRefresh();
                  } catch (e) {
                    notify(String(e), "error");
                  }
                }}
              >
                <ShieldCheck size={13} /> Trust Local CA
              </button>
            )}
            <button
              className={`btn btn-sm ${data.web.running ? "btn-danger" : "btn-primary"}`}
              disabled={!data.web.nginx_version}
              onClick={async () => {
                try {
                  if (data.web.running) {
                    await api.webStop();
                    notify("Nginx stopped", "ok");
                  } else {
                    await api.webStart();
                    notify("Nginx started", "ok");
                  }
                  onRefresh();
                } catch (e) {
                  notify(String(e), "error");
                }
              }}
            >
              {data.web.running ? <Square size={13} /> : <Play size={13} />}
              {data.web.running ? "Stop Nginx" : "Start Nginx"}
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
        <div className="row-wrap" style={{ gap: 12 }}>
          <span className="muted">Nginx versions:</span>
          {data.web.nginx_available.map((v) => {
            const installed = data.web.nginx_installed.includes(v);
            const active = data.web.nginx_version === v;
            return (
              <div key={v} className="row" style={{ gap: 6 }}>
                {installed ? (
                  <button
                    className={`btn btn-sm ${active ? "btn-primary" : ""}`}
                    disabled={active || data.web.running}
                    title={
                      active
                        ? "Currently active Nginx version"
                        : data.web.running
                        ? "Stop Nginx before switching version"
                        : `Switch to Nginx ${v}`
                    }
                    onClick={async () => {
                      try {
                        await api.webSetNginxVersion(v);
                        onRefresh();
                      } catch (e) {
                        notify(String(e), "error");
                      }
                    }}
                  >
                    Nginx {v} {active ? "(active)" : ""}
                  </button>
                ) : (() => {
                  const task = isInstalling(`install:nginx:${v}`);
                  const pct = task?.progress != null ? ` (${Math.round(task.progress * 100)}%)` : "";
                  return (
                    <button
                      className="btn btn-sm"
                      disabled={!!task}
                      onClick={async () => {
                        try {
                          await api.webInstallNginx(v);
                          notify(`Installing Nginx ${v}…`);
                          onRefresh();
                        } catch (e) {
                          notify(String(e), "error");
                        }
                      }}
                    >
                      <Download size={12} /> {task ? `Installing…${pct}` : `Install ${v}`}
                    </button>
                  );
                })()}
              </div>
            );
          })}
          <span className="spacer" />
          {data.web.pools.map((pool) => (
            <span key={pool.minor} className="badge mono">
              PHP {pool.minor} FCGI: {pool.running}/{pool.ports.length}
            </span>
          ))}
        </div>
      </div>

      {/* PHP & Node side by side */}
      <div className="grid-2">
        <div className="card">
          <div className="card-header">
            <span className="card-title">PHP Versions</span>
            <button className="btn btn-sm" onClick={loadAvailable} disabled={loadingAvail}>
              <RefreshCw size={12} /> Refresh
            </button>
          </div>
          <div className="stack" style={{ gap: 8 }}>
            {data.php.length === 0 && <div className="dim">No PHP versions installed yet.</div>}
            {data.php.map((p) => {
              const pool = data.web.pools.find((pl) => pl.minor === p.minor);
              const poolRunning = (pool?.running ?? 0) > 0;
              return (
                <div
                  key={p.version}
                  className="row"
                  style={{ padding: "8px 10px", background: "var(--bg-elev)", borderRadius: 6 }}
                >
                  <span className="mono" style={{ fontWeight: 600 }}>
                    PHP {p.version}
                  </span>
                  {p.is_default && <span className="badge badge-amber">default</span>}
                  {pool && poolRunning && (
                    <span className="badge badge-green mono">
                      <span className="dot on" /> FCGI {pool.running}/{pool.ports.length}
                    </span>
                  )}
                  <span className="spacer" />
                  {!p.is_default && (
                    <button
                      className="btn btn-sm"
                      title="Set as default"
                      onClick={async () => {
                        await api.phpSetDefault(p.minor);
                        notify(`Default PHP set to ${p.minor}`, "ok");
                        onRefresh();
                      }}
                    >
                      <Star size={12} /> Default
                    </button>
                  )}
                  <button className="btn btn-sm" onClick={() => openExtensions(p.version)}>
                    Extensions
                  </button>
                  <button className="btn btn-sm" onClick={() => openIni(p.version)}>
                    <Settings2 size={12} /> php.ini
                  </button>
                  <button
                    className="btn btn-icon btn-danger"
                    disabled={poolRunning}
                    title={poolRunning ? "Stop Nginx before uninstalling" : "Uninstall"}
                    onClick={async () => {
                      try {
                        await api.phpUninstall(p.version);
                        notify(`Uninstalled PHP ${p.version}`, "ok");
                        onRefresh();
                      } catch (e) {
                        notify(String(e), "error");
                      }
                    }}
                  >
                    <Trash2 size={12} />
                  </button>
                </div>
              );
            })}

            <div className="dim" style={{ fontSize: 11.5, marginTop: 6 }}>
              Available to install:
            </div>
            <div className="row-wrap">
              {phpAvail
                .filter((r) => !r.installed && !data.php.some((p) => p.version === r.version))
                .map((r) => {
                  const task = isInstalling(`install:php:${r.version}`);
                  const pct = task?.progress != null ? ` (${Math.round(task.progress * 100)}%)` : "";
                  return (
                    <button
                      key={r.version}
                      className="btn btn-sm"
                      disabled={!!task}
                      onClick={async () => {
                        try {
                          await api.phpInstall(r.version, r.url);
                          notify(`Downloading PHP ${r.version}…`);
                          onRefresh();
                        } catch (e) {
                          notify(String(e), "error");
                        }
                      }}
                    >
                      <Download size={12} /> {task ? `PHP ${r.version}${pct}` : `PHP ${r.version}`}
                    </button>
                  );
                })}
            </div>
          </div>
        </div>

        <div className="card">
          <div className="card-header">
            <span className="card-title">Node.js Versions</span>
            <button className="btn btn-sm" onClick={loadAvailable} disabled={loadingAvail}>
              <RefreshCw size={12} /> Refresh
            </button>
          </div>
          <div className="stack" style={{ gap: 8 }}>
            {data.node.length === 0 && <div className="dim">No Node.js versions installed yet.</div>}
            {data.node.map((n) => (
              <div
                key={n.version}
                className="row"
                style={{ padding: "8px 10px", background: "var(--bg-elev)", borderRadius: 6 }}
              >
                <span className="mono" style={{ fontWeight: 600 }}>
                  Node v{n.version}
                </span>
                {n.is_default && <span className="badge badge-amber">default</span>}
                <span className="spacer" />
                {!n.is_default && (
                  <button
                    className="btn btn-sm"
                    onClick={async () => {
                      await api.nodeSetDefault(n.version);
                      onRefresh();
                    }}
                  >
                    <Star size={12} /> Default
                  </button>
                )}
                <button
                  className="btn btn-icon btn-danger"
                  title="Uninstall"
                  onClick={async () => {
                    try {
                      await api.nodeUninstall(n.version);
                      notify(`Uninstalled Node ${n.version}`, "ok");
                      onRefresh();
                    } catch (e) {
                      notify(String(e), "error");
                    }
                  }}
                >
                  <Trash2 size={12} />
                </button>
              </div>
            ))}

            <div className="dim" style={{ fontSize: 11.5, marginTop: 6 }}>
              Available LTS & Current:
            </div>
            <div className="row-wrap">
              {nodeAvail
                .filter((r) => !r.installed && !data.node.some((n) => n.version === r.version))
                .map((r) => {
                  const task = isInstalling(`install:node:${r.version}`);
                  const pct = task?.progress != null ? ` (${Math.round(task.progress * 100)}%)` : "";
                  return (
                    <button
                      key={r.version}
                      className="btn btn-sm"
                      disabled={!!task}
                      onClick={async () => {
                        try {
                          await api.nodeInstall(r.version);
                          notify(`Downloading Node.js ${r.version}…`);
                          onRefresh();
                        } catch (e) {
                          notify(String(e), "error");
                        }
                      }}
                    >
                      <Download size={12} />{" "}
                      {task ? `v${r.version}${pct}` : `v${r.version} ${r.lts ? `(${r.lts})` : ""}`}
                    </button>
                  );
                })}
            </div>
          </div>
        </div>
      </div>

      {/* PHP Extensions Modal */}
      {extModal && (
        <div className="modal-backdrop" onClick={() => setExtModal(null)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <b>PHP {extModal.version} Extensions</b>
              <button className="btn btn-sm" onClick={() => setExtModal(null)}>
                Close
              </button>
            </div>
            <div className="modal-body">
              <div className="grid-2" style={{ gap: 8 }}>
                {extModal.list.map((ext) => (
                  <label
                    key={ext.name}
                    className="row"
                    style={{
                      padding: "6px 10px",
                      background: "var(--bg-elev)",
                      borderRadius: 6,
                      cursor: "pointer",
                    }}
                  >
                    <input
                      type="checkbox"
                      checked={ext.enabled}
                      onChange={async (e) => {
                        const enabled = e.target.checked;
                        try {
                          await api.phpSetExtension(extModal.version, ext.name, enabled);
                          setExtModal({
                            ...extModal,
                            list: extModal.list.map((x) => (x.name === ext.name ? { ...x, enabled } : x)),
                          });
                          notify(`${ext.name} ${enabled ? "enabled" : "disabled"}`, "ok");
                        } catch (err) {
                          notify(String(err), "error");
                        }
                      }}
                    />
                    <span className="mono">{ext.name}</span>
                    {ext.zend && <span className="badge">zend</span>}
                  </label>
                ))}
              </div>
            </div>
          </div>
        </div>
      )}

      {/* PHP INI Modal */}
      {iniModal && (
        <div className="modal-backdrop" onClick={() => setIniModal(null)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <b>php.ini — PHP {iniModal.version}</b>
              <div className="row">
                <button
                  className={`btn btn-sm ${iniModal.tab === "quick" ? "btn-primary" : ""}`}
                  onClick={() => setIniModal({ ...iniModal, tab: "quick" })}
                >
                  Quick
                </button>
                <button
                  className={`btn btn-sm ${iniModal.tab === "raw" ? "btn-primary" : ""}`}
                  onClick={() => setIniModal({ ...iniModal, tab: "raw" })}
                >
                  Raw php.ini
                </button>
              </div>
            </div>
            <div className="modal-body">
              {iniModal.tab === "quick" ? (
                <div className="grid-2">
                  <div className="field">
                    <label>memory_limit</label>
                    <input
                      className="input mono"
                      value={iniModal.data.memory_limit}
                      onChange={(e) =>
                        setIniModal({ ...iniModal, data: { ...iniModal.data, memory_limit: e.target.value } })
                      }
                    />
                  </div>
                  <div className="field">
                    <label>upload_max_filesize</label>
                    <input
                      className="input mono"
                      value={iniModal.data.upload_max_filesize}
                      onChange={(e) =>
                        setIniModal({ ...iniModal, data: { ...iniModal.data, upload_max_filesize: e.target.value } })
                      }
                    />
                  </div>
                  <div className="field">
                    <label>post_max_size</label>
                    <input
                      className="input mono"
                      value={iniModal.data.post_max_size}
                      onChange={(e) =>
                        setIniModal({ ...iniModal, data: { ...iniModal.data, post_max_size: e.target.value } })
                      }
                    />
                  </div>
                  <div className="field">
                    <label>max_execution_time</label>
                    <input
                      className="input mono"
                      value={iniModal.data.max_execution_time}
                      onChange={(e) =>
                        setIniModal({ ...iniModal, data: { ...iniModal.data, max_execution_time: e.target.value } })
                      }
                    />
                  </div>
                </div>
              ) : (
                <textarea
                  className="textarea"
                  rows={18}
                  value={iniModal.data.raw}
                  onChange={(e) => setIniModal({ ...iniModal, data: { ...iniModal.data, raw: e.target.value } })}
                />
              )}
            </div>
            <div className="modal-footer">
              <button className="btn" onClick={() => setIniModal(null)}>
                Cancel
              </button>
              <button
                className="btn btn-primary"
                onClick={async () => {
                  try {
                    if (iniModal.tab === "quick") {
                      await api.phpIniSaveQuick(
                        iniModal.version,
                        iniModal.data.memory_limit,
                        iniModal.data.upload_max_filesize,
                        iniModal.data.post_max_size,
                        iniModal.data.max_execution_time
                      );
                    } else {
                      await api.phpIniWriteRaw(iniModal.version, iniModal.data.raw);
                    }
                    notify(`Updated php.ini for PHP ${iniModal.version}`, "ok");
                    setIniModal(null);
                  } catch (e) {
                    notify(String(e), "error");
                  }
                }}
              >
                Save & Restart Pool
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
