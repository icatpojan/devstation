import { useCallback, useEffect, useState } from "react";
import {
  Cpu,
  Database,
  FolderGit2,
  LayoutDashboard,
  Mail,
  Play,
  ScrollText,
  Settings,
  Square,
} from "lucide-react";
import { api } from "./api";
import { LogsTab } from "./components/LogsTab";
import { MailTab } from "./components/MailTab";
import { OverviewTab } from "./components/OverviewTab";
import { RuntimesTab } from "./components/RuntimesTab";
import { ServicesTab } from "./components/ServicesTab";
import { SitesTab } from "./components/SitesTab";
import { ToolsSettingsTab } from "./components/ToolsSettingsTab";
import type { DashboardOverview } from "./types";

interface Toast {
  id: number;
  msg: string;
  kind: "ok" | "error" | "info";
}

const NAV = [
  { id: "overview", label: "Overview", icon: LayoutDashboard },
  { id: "sites", label: "Sites", icon: FolderGit2 },
  { id: "runtimes", label: "PHP, Node & Web", icon: Cpu },
  { id: "services", label: "Services", icon: Database },
  { id: "mail", label: "Mail Catcher", icon: Mail },
  { id: "logs", label: "Logs", icon: ScrollText },
  { id: "settings", label: "Tools & Settings", icon: Settings },
];

export function App() {
  const [tab, setTab] = useState("overview");
  const [data, setData] = useState<DashboardOverview | null>(null);
  const [logPath, setLogPath] = useState<string | null>(null);
  const [toasts, setToasts] = useState<Toast[]>([]);

  const notify = useCallback((msg: string, kind: "ok" | "error" | "info" = "info") => {
    const id = Date.now() + Math.random();
    setToasts((prev) => [...prev, { id, msg, kind }]);
    setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 4500);
  }, []);

  const refresh = useCallback(async () => {
    try {
      const ov = await api.getOverview();
      setData(ov);
    } catch (e) {
      notify(String(e), "error");
    }
  }, [notify]);

  useEffect(() => {
    refresh();
  }, [refresh]);

  const hasActiveTasks = (data?.tasks.some((t) => t.status === "running") ?? false);

  useEffect(() => {
    const interval = setInterval(refresh, hasActiveTasks ? 600 : 2500);
    return () => clearInterval(interval);
  }, [refresh, hasActiveTasks]);

  const activeTasks = data?.tasks.filter((t) => t.status === "running") ?? [];
  const currentNav = NAV.find((n) => n.id === tab) ?? NAV[0];

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-logo">D</div>
          <div>
            <div className="brand-title">DevStation</div>
            <div className="brand-sub">Local Dev Environment</div>
          </div>
        </div>

        <nav className="nav-list">
          {NAV.map((item) => {
            const Icon = item.icon;
            const badge =
              item.id === "mail" && data && data.mail_unread > 0
                ? data.mail_unread
                : item.id === "sites" && data
                ? data.sites.length
                : null;
            return (
              <button
                key={item.id}
                className={`nav-item ${tab === item.id ? "active" : ""}`}
                onClick={() => setTab(item.id)}
              >
                <Icon size={16} />
                <span>{item.label}</span>
                {badge !== null && <span className="nav-badge">{badge}</span>}
              </button>
            );
          })}
        </nav>

        {data && (
          <div className="sidebar-footer">
            <div className="web-pill">
              <div className="row" style={{ gap: 7 }}>
                <span className={`dot ${data.web.running ? "on" : ""}`} />
                <span style={{ fontSize: 12.5, fontWeight: 500 }}>
                  {data.web.running ? "Web Running" : "Web Stopped"}
                </span>
              </div>
              <button
                className="btn btn-icon"
                disabled={!data.web.nginx_version}
                title={data.web.running ? "Stop Web Server" : "Start Web Server"}
                onClick={async () => {
                  try {
                    if (data.web.running) {
                      await api.webStop();
                      notify("Web server stopped", "ok");
                    } else {
                      await api.webStart();
                      notify("Web server started", "ok");
                    }
                    refresh();
                  } catch (e) {
                    notify(String(e), "error");
                  }
                }}
              >
                {data.web.running ? <Square size={12} /> : <Play size={12} />}
              </button>
            </div>
          </div>
        )}
      </aside>

      <div className="main-area">
        <header className="topbar">
          <h1 className="topbar-title">{currentNav.label}</h1>
          <div className="row">
            {data && (
              <span className="badge mono">
                .{data.config.tld} · PHP {data.php.find((p) => p.is_default)?.minor ?? "—"} · Node{" "}
                {data.node.find((n) => n.is_default)?.major ?? "—"}
              </span>
            )}
          </div>
        </header>

        <main className="content-scroll">
          {!data ? (
            <div className="empty-state">Loading DevStation…</div>
          ) : tab === "overview" ? (
            <OverviewTab data={data} onNavigate={setTab} onRefresh={refresh} notify={notify} />
          ) : tab === "sites" ? (
            <SitesTab data={data} onRefresh={refresh} notify={notify} />
          ) : tab === "runtimes" ? (
            <RuntimesTab data={data} onRefresh={refresh} notify={notify} />
          ) : tab === "services" ? (
            <ServicesTab
              data={data}
              onRefresh={refresh}
              onOpenLog={(p) => {
                setLogPath(p);
                setTab("logs");
              }}
              notify={notify}
            />
          ) : tab === "mail" ? (
            <MailTab mailRunning={data.mail_running} onRefreshOverview={refresh} notify={notify} />
          ) : tab === "logs" ? (
            <LogsTab initialPath={logPath} notify={notify} />
          ) : (
            <ToolsSettingsTab data={data} onRefresh={refresh} notify={notify} />
          )}
        </main>

        {data && data.tasks.length > 0 && (
          <div className="tasks-bar">
            {activeTasks.length > 0 ? (
              activeTasks.map((t) => (
                <div key={t.id} className="row">
                  <span className="dot on" />
                  <b>{t.title}:</b>
                  <span className="muted">{t.message}</span>
                  {t.progress != null && (
                    <div className="progress-track">
                      <div className="progress-fill" style={{ width: `${Math.round(t.progress * 100)}%` }} />
                    </div>
                  )}
                </div>
              ))
            ) : (
              <div className="row" style={{ width: "100%" }}>
                <span className="muted">
                  Last task: {data.tasks[data.tasks.length - 1].title} —{" "}
                  {data.tasks[data.tasks.length - 1].message}
                </span>
                <span className="spacer" />
                <button
                  className="btn btn-sm"
                  onClick={async () => {
                    await api.tasksClear();
                    refresh();
                  }}
                >
                  Dismiss
                </button>
              </div>
            )}
          </div>
        )}
      </div>

      <div className="toast-stack">
        {toasts.map((t) => (
          <div key={t.id} className={`toast ${t.kind}`}>
            {t.msg}
          </div>
        ))}
      </div>
    </div>
  );
}
export default App;
