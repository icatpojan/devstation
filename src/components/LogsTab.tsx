import { useEffect, useRef, useState } from "react";
import { FolderOpen, Pause, Play, RefreshCw, Trash2 } from "lucide-react";
import { api } from "../api";
import type { LogSource } from "../types";

interface Props {
  initialPath?: string | null;
  notify: (msg: string, kind?: "ok" | "error" | "info") => void;
}

export function LogsTab({ initialPath, notify }: Props) {
  const [sources, setSources] = useState<LogSource[]>([]);
  const [activePath, setActivePath] = useState<string>(initialPath ?? "");
  const [content, setContent] = useState("");
  const [offset, setOffset] = useState(0);
  const [follow, setFollow] = useState(true);
  const [filter, setFilter] = useState("");
  const preRef = useRef<HTMLPreElement>(null);

  async function loadSources() {
    const s = await api.logSources();
    setSources(s);
    if (!activePath && s.length > 0) {
      setActivePath(s[0].path);
    }
  }

  useEffect(() => {
    loadSources();
  }, []);

  useEffect(() => {
    if (initialPath) setActivePath(initialPath);
  }, [initialPath]);

  useEffect(() => {
    if (!activePath) return;
    let cancelled = false;
    api.logTail(activePath, 131_072).then((chunk) => {
      if (cancelled) return;
      setContent(chunk.content);
      setOffset(chunk.offset);
    });
    return () => {
      cancelled = true;
    };
  }, [activePath]);

  useEffect(() => {
    if (!activePath || !follow) return;
    const id = setInterval(async () => {
      const chunk = await api.logReadSince(activePath, offset);
      if (chunk.reset) {
        setContent(chunk.content);
        setOffset(chunk.offset);
      } else if (chunk.content.length > 0) {
        setContent((prev) => (prev + chunk.content).slice(-300_000));
        setOffset(chunk.offset);
      }
    }, 1000);
    return () => clearInterval(id);
  }, [activePath, offset, follow]);

  useEffect(() => {
    if (follow && preRef.current) {
      preRef.current.scrollTop = preRef.current.scrollHeight;
    }
  }, [content, follow]);

  const groups = Array.from(new Set(sources.map((s) => s.group)));
  const visibleText = filter
    ? content
        .split("\n")
        .filter((l) => l.toLowerCase().includes(filter.toLowerCase()))
        .join("\n")
    : content;

  return (
    <div className="split-pane" style={{ height: "calc(100vh - 105px)" }}>
      <div className="pane-list">
        <div className="row" style={{ padding: "8px 12px", borderBottom: "1px solid var(--border)" }}>
          <b style={{ fontSize: 12.5 }}>Log Files</b>
          <span className="spacer" />
          <button className="btn btn-icon" onClick={loadSources} title="Refresh sources">
            <RefreshCw size={12} />
          </button>
        </div>
        {groups.map((g) => (
          <div key={g}>
            <div
              className="dim"
              style={{
                padding: "7px 12px 4px",
                fontSize: 11,
                fontWeight: 600,
                textTransform: "uppercase",
                letterSpacing: "0.05em",
              }}
            >
              {g}
            </div>
            {sources
              .filter((s) => s.group === g)
              .map((s) => (
                <div
                  key={s.path}
                  className={`list-item ${activePath === s.path ? "active" : ""}`}
                  onClick={() => setActivePath(s.path)}
                >
                  <div style={{ fontSize: 12.5, fontWeight: 500 }}>{s.label}</div>
                  <div className="dim mono" style={{ fontSize: 10.5 }}>
                    {(s.size / 1024).toFixed(1)} KB
                  </div>
                </div>
              ))}
          </div>
        ))}
      </div>

      <div className="pane-detail">
        <div
          className="row"
          style={{ padding: "8px 12px", borderBottom: "1px solid var(--border)", flexWrap: "wrap" }}
        >
          <input
            className="input"
            placeholder="Filter log lines…"
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
            style={{ width: 220, padding: "4px 8px" }}
          />
          <span className="spacer" />
          <button
            className={`btn btn-sm ${follow ? "btn-primary" : ""}`}
            onClick={() => setFollow(!follow)}
          >
            {follow ? <Pause size={12} /> : <Play size={12} />}
            {follow ? "Following" : "Paused"}
          </button>
          <button
            className="btn btn-sm"
            disabled={!activePath}
            onClick={() => api.openPath(activePath)}
          >
            <FolderOpen size={12} /> Open
          </button>
          <button
            className="btn btn-sm btn-danger"
            disabled={!activePath}
            onClick={async () => {
              await api.logClear(activePath);
              setContent("");
              setOffset(0);
              notify("Log cleared", "ok");
            }}
          >
            <Trash2 size={12} /> Clear
          </button>
        </div>
        <pre ref={preRef} className="log-pre">
          {visibleText || "(log is empty)"}
        </pre>
      </div>
    </div>
  );
}
