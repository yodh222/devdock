import { useEffect, useRef, useState } from "react";
import { Copy, RefreshCw, Search, Trash2 } from "lucide-react";
import { api, formatBytes } from "../lib/api";
import type { LogFileInfo } from "../types";

interface LogsPageProps {
  onNotify: (type: "success" | "error" | "info", title: string, detail?: string) => void;
}

export function LogsPage({ onNotify }: LogsPageProps) {
  const [sources, setSources] = useState<LogFileInfo[]>([]);
  const [selectedId, setSelectedId] = useState("devdock");
  const [content, setContent] = useState("");
  const [search, setSearch] = useState("");
  const [live, setLive] = useState(true);
  const preRef = useRef<HTMLPreElement>(null);

  const loadLog = async (id = selectedId) => {
    try {
      const [list, text] = await Promise.all([
        api.listLogs(),
        api.readLog(id, 300),
      ]);
      setSources(list);
      setContent(text);
    } catch {
      // Ignore transient read issues
    }
  };

  useEffect(() => {
    void loadLog(selectedId);
  }, [selectedId]);

  useEffect(() => {
    if (!live) return;
    const t = setInterval(() => {
      void loadLog(selectedId);
    }, 2000);
    return () => clearInterval(t);
  }, [live, selectedId]);

  useEffect(() => {
    if (live && preRef.current) {
      preRef.current.scrollTop = preRef.current.scrollHeight;
    }
  }, [content, live]);

  const displayed = search.trim()
    ? content
        .split("\n")
        .filter((l) => l.toLowerCase().includes(search.toLowerCase()))
        .join("\n")
    : content;

  const handleClear = async () => {
    try {
      await api.clearLog(selectedId);
      setContent("");
      onNotify("success", "Log cleared");
      void loadLog(selectedId);
    } catch (e) {
      onNotify("error", "Failed to clear log", String(e));
    }
  };

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(displayed);
      onNotify("info", "Copied log to clipboard");
    } catch (e) {
      onNotify("error", "Clipboard write failed", String(e));
    }
  };

  return (
    <div className="h-full flex flex-col gap-4">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold tracking-tight text-slate-900 dark:text-slate-50">
            Live Logs
          </h1>
          <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
            Real-time service output & DevDock activity logs.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={() => setLive((v) => !v)}
            className={`px-3 py-1.5 rounded-lg text-xs font-medium border transition cursor-pointer flex items-center gap-1.5 ${
              live
                ? "bg-emerald-500/12 border-emerald-500/35 text-emerald-600 dark:text-emerald-400"
                : "bg-white dark:bg-[#0F172A] border-slate-200 dark:border-slate-700 text-slate-500"
            }`}
          >
            <span
              className={`w-2 h-2 rounded-full ${
                live ? "bg-emerald-500 status-pulse" : "bg-slate-400"
              }`}
            />
            {live ? "Live Tail" : "Paused"}
          </button>
          <button
            onClick={() => void loadLog(selectedId)}
            className="p-2 rounded-lg bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-700 text-slate-500 hover:text-slate-900 dark:hover:text-white cursor-pointer"
            title="Refresh"
          >
            <RefreshCw className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={handleCopy}
            className="p-2 rounded-lg bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-700 text-slate-500 hover:text-slate-900 dark:hover:text-white cursor-pointer"
            title="Copy Log"
          >
            <Copy className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={handleClear}
            className="p-2 rounded-lg bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-700 text-slate-500 hover:text-red-500 cursor-pointer"
            title="Clear Log"
          >
            <Trash2 className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      {/* Source Tabs */}
      <div className="flex flex-wrap items-center gap-1.5">
        {sources.map((src) => (
          <button
            key={src.id}
            onClick={() => setSelectedId(src.id)}
            className={`px-3 py-1.5 rounded-lg text-xs font-medium transition cursor-pointer flex items-center gap-2 ${
              selectedId === src.id
                ? "bg-slate-900 dark:bg-slate-100 text-white dark:text-slate-950"
                : "bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-400 hover:border-slate-300 dark:hover:border-slate-700"
            }`}
          >
            <span>{src.label}</span>
            <span className="text-[10px] font-mono opacity-65">
              {formatBytes(src.sizeBytes)}
            </span>
          </button>
        ))}
      </div>

      {/* Search */}
      <div className="relative">
        <Search className="w-4 h-4 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2" />
        <input
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          placeholder="Filter log lines..."
          className="w-full pl-9 pr-4 py-2 rounded-xl text-xs bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-800 text-slate-900 dark:text-slate-100 placeholder:text-slate-400 focus:outline-none focus:border-emerald-500"
        />
      </div>

      {/* Terminal Output */}
      <pre
        ref={preRef}
        className="flex-1 min-h-[320px] max-h-[58vh] overflow-auto p-4 rounded-xl bg-slate-950 text-slate-200 border border-slate-800 font-mono text-[11.5px] leading-relaxed select-text whitespace-pre-wrap break-all"
      >
        {displayed || "— Log file is currently empty —"}
      </pre>
    </div>
  );
}
