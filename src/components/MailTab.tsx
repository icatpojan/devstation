import { useEffect, useState } from "react";
import { Mail, Paperclip, Play, RefreshCw, Send, Square, Trash2 } from "lucide-react";
import { api } from "../api";
import type { MailDetail, MailSummary } from "../types";

interface Props {
  mailRunning?: string | null;
  onRefreshOverview: () => void;
  notify: (msg: string, kind?: "ok" | "error" | "info") => void;
}

export function MailTab({ mailRunning, onRefreshOverview, notify }: Props) {
  const [list, setList] = useState<MailSummary[]>([]);
  const [selected, setSelected] = useState<MailDetail | null>(null);
  const [view, setView] = useState<"html" | "text" | "headers" | "raw">("html");

  async function load() {
    try {
      const items = await api.mailList();
      setList(items);
    } catch (e) {
      notify(String(e), "error");
    }
  }

  useEffect(() => {
    load();
    const id = setInterval(load, 3000);
    return () => clearInterval(id);
  }, []);

  async function openMail(id: string) {
    try {
      const d = await api.mailGet(id);
      setSelected(d);
      setView(d.html ? "html" : "text");
      setList((prev) => prev.map((m) => (m.id === id ? { ...m, read: true } : m)));
      onRefreshOverview();
    } catch (e) {
      notify(String(e), "error");
    }
  }

  return (
    <div className="stack">
      <div className="row">
        <span className={`badge mono ${mailRunning ? "badge-green" : ""}`}>
          <span className={`dot ${mailRunning ? "on" : ""}`} />
          SMTP Catcher: {mailRunning ?? "Stopped"}
        </span>
        <button
          className={`btn btn-sm ${mailRunning ? "btn-danger" : "btn-primary"}`}
          onClick={async () => {
            try {
              await api.updateSettings({ mail_enabled: !mailRunning });
              onRefreshOverview();
              notify(mailRunning ? "SMTP Catcher stopped" : "SMTP Catcher started", "ok");
            } catch (e) {
              notify(String(e), "error");
            }
          }}
        >
          {mailRunning ? <Square size={12} /> : <Play size={12} />}
          {mailRunning ? "Stop" : "Start"}
        </button>
        <span className="dim" style={{ fontSize: 12 }}>
          Point your app's <code>MAIL_HOST=127.0.0.1</code> and <code>MAIL_PORT=2525</code>
        </span>
        <span className="spacer" />
        <button
          className="btn btn-primary btn-sm"
          disabled={!mailRunning}
          onClick={async () => {
            try {
              await api.mailSendTest();
              await load();
              onRefreshOverview();
              notify("Test email sent & captured", "ok");
            } catch (e) {
              notify(String(e), "error");
            }
          }}
        >
          <Send size={12} /> Send Test Email
        </button>
        <button className="btn btn-sm" onClick={load}>
          <RefreshCw size={12} /> Refresh
        </button>
        <button
          className="btn btn-sm btn-danger"
          disabled={list.length === 0}
          onClick={async () => {
            await api.mailClear();
            setList([]);
            setSelected(null);
            onRefreshOverview();
            notify("Cleared inbox", "ok");
          }}
        >
          <Trash2 size={12} /> Clear All
        </button>
      </div>

      <div className="split-pane">
        <div className="pane-list">
          {list.length === 0 ? (
            <div className="empty-state">
              <Mail size={28} style={{ opacity: 0.4, marginBottom: 8 }} />
              <div>No captured emails yet.</div>
            </div>
          ) : (
            list.map((m) => (
              <div
                key={m.id}
                className={`list-item ${selected?.summary.id === m.id ? "active" : ""}`}
                onClick={() => openMail(m.id)}
              >
                <div className="row" style={{ gap: 6 }}>
                  {!m.read && <span className="dot on" style={{ flexShrink: 0 }} />}
                  <b
                    style={{
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                      fontSize: 13,
                    }}
                  >
                    {m.subject}
                  </b>
                  {m.attachments > 0 && <Paperclip size={12} color="var(--text-dim)" />}
                </div>
                <div className="muted" style={{ fontSize: 11.5, marginTop: 2 }}>
                  {m.from || "(unknown)"} → {m.to.join(", ") || "?"}
                </div>
                <div className="dim" style={{ fontSize: 11, marginTop: 2 }}>
                  {new Date(m.date).toLocaleString()}
                </div>
              </div>
            ))
          )}
        </div>

        <div className="pane-detail">
          {!selected ? (
            <div className="empty-state" style={{ margin: "auto" }}>
              Select an email to inspect its HTML, plain text, headers, or raw source.
            </div>
          ) : (
            <>
              <div style={{ padding: "12px 16px", borderBottom: "1px solid var(--border)" }}>
                <div className="row">
                  <b style={{ fontSize: 15 }}>{selected.summary.subject}</b>
                  <span className="spacer" />
                  <button
                    className="btn btn-sm btn-danger"
                    onClick={async () => {
                      await api.mailDelete(selected.summary.id);
                      setList((prev) => prev.filter((x) => x.id !== selected.summary.id));
                      setSelected(null);
                      onRefreshOverview();
                    }}
                  >
                    <Trash2 size={12} /> Delete
                  </button>
                </div>
                <div className="muted" style={{ fontSize: 12, marginTop: 4 }}>
                  From: <span className="mono">{selected.summary.from}</span> · To:{" "}
                  <span className="mono">{selected.summary.to.join(", ")}</span>
                </div>
                <div className="row" style={{ marginTop: 10 }}>
                  {selected.html && (
                    <button
                      className={`btn btn-sm ${view === "html" ? "btn-primary" : ""}`}
                      onClick={() => setView("html")}
                    >
                      HTML
                    </button>
                  )}
                  <button
                    className={`btn btn-sm ${view === "text" ? "btn-primary" : ""}`}
                    onClick={() => setView("text")}
                  >
                    Text
                  </button>
                  <button
                    className={`btn btn-sm ${view === "headers" ? "btn-primary" : ""}`}
                    onClick={() => setView("headers")}
                  >
                    Headers ({selected.headers.length})
                  </button>
                  <button
                    className={`btn btn-sm ${view === "raw" ? "btn-primary" : ""}`}
                    onClick={() => setView("raw")}
                  >
                    Raw
                  </button>
                  {selected.attachments.length > 0 && (
                    <span className="badge" style={{ marginLeft: "auto" }}>
                      <Paperclip size={11} /> {selected.attachments.map((a) => a.name).join(", ")}
                    </span>
                  )}
                </div>
              </div>

              {view === "html" && selected.html ? (
                <iframe
                  title="Email HTML Preview"
                  sandbox=""
                  srcDoc={selected.html}
                  style={{ flex: 1, border: "none", background: "#fff", width: "100%" }}
                />
              ) : view === "headers" ? (
                <div style={{ flex: 1, overflow: "auto", padding: 14 }}>
                  <table>
                    <tbody>
                      {selected.headers.map(([k, v], i) => (
                        <tr key={i}>
                          <td className="mono dim" style={{ width: 180, padding: "5px 8px" }}>
                            {k}
                          </td>
                          <td className="mono" style={{ padding: "5px 8px", wordBreak: "break-all" }}>
                            {v}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              ) : (
                <pre className="log-pre">
                  {view === "text" ? selected.text || "(no plain-text body)" : selected.raw}
                </pre>
              )}
            </>
          )}
        </div>
      </div>
    </div>
  );
}
