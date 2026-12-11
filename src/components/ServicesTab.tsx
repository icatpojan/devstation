import { useState } from "react";
import { Copy, Download, FileCode, Play, RotateCw, ScrollText, Square, Trash2 } from "lucide-react";
import { api } from "../api";
import type { DashboardOverview, ServiceInfo } from "../types";

interface Props {
  data: DashboardOverview;
  onRefresh: () => void;
  onOpenLog: (path: string) => void;
  notify: (msg: string, kind?: "ok" | "error" | "info") => void;
}

export function ServicesTab({ data, onRefresh, onOpenLog, notify }: Props) {
  const [selectedVer, setSelectedVer] = useState<Record<string, string>>({});
  const [portEdits, setPortEdits] = useState<Record<string, string>>({});
  const [cfgModal, setCfgModal] = useState<{ svc: ServiceInfo; content: string } | null>(null);

  async function openConfig(svc: ServiceInfo) {
    try {
      const content = await api.serviceReadConfig(svc.id);
      setCfgModal({ svc, content });
    } catch (e) {
      notify(String(e), "error");
    }
  }

  return (
    <div className="grid-2">
      {data.services.map((svc) => {
        const isInstalled = svc.installed.length > 0;
        const verToInstall = selectedVer[svc.id] ?? svc.available[0];
        const portValue = portEdits[svc.id] ?? String(svc.port);
        const runningInstall = data.tasks.find(
          (t) => t.status === "running" && t.key.startsWith(`install:${svc.id}:`)
        );
        const pct =
          runningInstall?.progress != null ? ` (${Math.round(runningInstall.progress * 100)}%)` : "";

        return (
          <div key={svc.id} className="card">
            <div className="card-header">
              <div>
                <div className="card-title">
                  {svc.name}
                  <span className="badge">{svc.category}</span>
                </div>
                {svc.version && <div className="dim mono" style={{ fontSize: 11.5 }}>v{svc.version}</div>}
              </div>
              <span className={`badge ${svc.running ? "badge-green" : ""}`}>
                <span className={`dot ${svc.running ? "on" : ""}`} />
                {svc.running ? `Running (PID ${svc.pid ?? "?"})` : isInstalled ? "Stopped" : "Not installed"}
              </span>
            </div>

            {!isInstalled ? (
              <div className="row" style={{ marginTop: 10 }}>
                <select
                  className="select"
                  disabled={!!runningInstall}
                  value={verToInstall}
                  onChange={(e) => setSelectedVer({ ...selectedVer, [svc.id]: e.target.value })}
                >
                  {svc.available.map((v) => (
                    <option key={v} value={v}>
                      v{v}
                    </option>
                  ))}
                </select>
                <button
                  className="btn btn-primary"
                  disabled={!!runningInstall}
                  onClick={async () => {
                    try {
                      await api.serviceInstall(svc.id, verToInstall);
                      notify(`Installing ${svc.name} ${verToInstall}…`);
                      onRefresh();
                    } catch (e) {
                      notify(String(e), "error");
                    }
                  }}
                >
                  <Download size={13} />{" "}
                  {runningInstall ? `Installing…${pct}` : `Install ${svc.name}`}
                </button>
              </div>
            ) : (
              <div className="stack" style={{ gap: 10 }}>
                <div className="row-wrap">
                  <label className="dim" style={{ fontSize: 12 }}>
                    Version:
                  </label>
                  <select
                    className="select"
                    disabled={svc.running}
                    value={svc.version ?? ""}
                    onChange={async (e) => {
                      try {
                        await api.serviceSettings(svc.id, { version: e.target.value });
                        onRefresh();
                      } catch (err) {
                        notify(String(err), "error");
                      }
                    }}
                  >
                    {svc.installed.map((v) => (
                      <option key={v} value={v}>
                        v{v}
                      </option>
                    ))}
                  </select>

                  <label className="dim" style={{ fontSize: 12 }}>
                    Port:
                  </label>
                  <input
                    className="input mono"
                    style={{ width: 76 }}
                    disabled={svc.running}
                    value={portValue}
                    onChange={(e) => setPortEdits({ ...portEdits, [svc.id]: e.target.value })}
                    onBlur={async () => {
                      const p = Number(portValue);
                      if (!Number.isInteger(p) || p < 1 || p > 65535 || p === svc.port) return;
                      try {
                        await api.serviceSettings(svc.id, { port: p });
                        notify(`${svc.name} port set to ${p}`, "ok");
                        onRefresh();
                      } catch (err) {
                        notify(String(err), "error");
                      }
                    }}
                  />

                  <label className="row dim" style={{ fontSize: 12, cursor: "pointer", marginLeft: "auto" }}>
                    <input
                      type="checkbox"
                      checked={svc.autostart}
                      onChange={async (e) => {
                        await api.serviceSettings(svc.id, { autostart: e.target.checked });
                        onRefresh();
                      }}
                    />
                    Autostart
                  </label>
                </div>

                {svc.connection && (
                  <div
                    className="row"
                    style={{ background: "var(--bg-elev)", padding: "6px 10px", borderRadius: 6, fontSize: 12 }}
                  >
                    <span className="mono muted" style={{ overflow: "hidden", textOverflow: "ellipsis" }}>
                      {svc.connection}
                    </span>
                    <span className="spacer" />
                    <button
                      className="btn btn-icon"
                      title="Copy connection string"
                      onClick={() => {
                        navigator.clipboard.writeText(svc.connection!);
                        notify("Copied connection string", "ok");
                      }}
                    >
                      <Copy size={12} />
                    </button>
                  </div>
                )}

                <div className="row-wrap">
                  {svc.running ? (
                    <>
                      <button
                        className="btn btn-sm btn-danger"
                        onClick={async () => {
                          await api.serviceStop(svc.id);
                          notify(`${svc.name} stopped`, "ok");
                          onRefresh();
                        }}
                      >
                        <Square size={12} /> Stop
                      </button>
                      <button
                        className="btn btn-sm"
                        onClick={async () => {
                          try {
                            await api.serviceRestart(svc.id);
                            notify(`${svc.name} restarted`, "ok");
                            onRefresh();
                          } catch (e) {
                            notify(String(e), "error");
                          }
                        }}
                      >
                        <RotateCw size={12} /> Restart
                      </button>
                    </>
                  ) : (
                    <button
                      className="btn btn-sm btn-primary"
                      onClick={async () => {
                        try {
                          await api.serviceStart(svc.id);
                          notify(`${svc.name} started on port ${svc.port}`, "ok");
                          onRefresh();
                        } catch (e) {
                          notify(String(e), "error");
                        }
                      }}
                    >
                      <Play size={12} /> Start
                    </button>
                  )}

                  {svc.config_path && (
                    <button className="btn btn-sm" onClick={() => openConfig(svc)}>
                      <FileCode size={12} /> Config
                    </button>
                  )}
                  <button className="btn btn-sm" onClick={() => onOpenLog(svc.log_path)}>
                    <ScrollText size={12} /> Logs
                  </button>
                  <span className="spacer" />
                  {svc.available.some((v) => !svc.installed.includes(v)) && (
                    <button
                      className="btn btn-sm"
                      disabled={!!runningInstall}
                      onClick={async () => {
                        const missing = svc.available.find((v) => !svc.installed.includes(v));
                        if (!missing) return;
                        try {
                          await api.serviceInstall(svc.id, missing);
                          notify(`Installing ${svc.name} ${missing}…`);
                          onRefresh();
                        } catch (e) {
                          notify(String(e), "error");
                        }
                      }}
                    >
                      <Download size={12} />{" "}
                      {runningInstall
                        ? `Installing…${pct}`
                        : `Add v${svc.available.find((v) => !svc.installed.includes(v))}`}
                    </button>
                  )}
                  {svc.version && !svc.running && (
                    <button
                      className="btn btn-icon btn-danger"
                      title={`Uninstall ${svc.name} ${svc.version}`}
                      onClick={async () => {
                        try {
                          await api.serviceUninstall(svc.id, svc.version!, false);
                          notify(`Uninstalled ${svc.name} ${svc.version}`, "ok");
                          onRefresh();
                        } catch (e) {
                          notify(String(e), "error");
                        }
                      }}
                    >
                      <Trash2 size={12} />
                    </button>
                  )}
                </div>
              </div>
            )}
          </div>
        );
      })}

      {cfgModal && (
        <div className="modal-backdrop" onClick={() => setCfgModal(null)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <b>{cfgModal.svc.name} Configuration</b>
              <span className="dim mono" style={{ fontSize: 11 }}>
                {cfgModal.svc.config_path}
              </span>
            </div>
            <div className="modal-body">
              <textarea
                className="textarea"
                rows={16}
                value={cfgModal.content}
                onChange={(e) => setCfgModal({ ...cfgModal, content: e.target.value })}
              />
            </div>
            <div className="modal-footer">
              <button className="btn" onClick={() => setCfgModal(null)}>
                Cancel
              </button>
              <button
                className="btn btn-primary"
                onClick={async () => {
                  try {
                    await api.serviceWriteConfig(cfgModal.svc.id, cfgModal.content);
                    notify(`Saved ${cfgModal.svc.name} config (restart service to apply)`, "ok");
                    setCfgModal(null);
                  } catch (e) {
                    notify(String(e), "error");
                  }
                }}
              >
                Save Config
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
