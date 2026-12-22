import { useState } from "react";
import { FolderOpen, Globe, Link2, Loader2, X } from "lucide-react";
import { api } from "../lib/api";

interface LinkProjectModalProps {
  open: boolean;
  domainSuffix: string;
  onClose: () => void;
  onLink: (
    path: string,
    customDomain: string,
    docRoot: string | null,
    sslEnabled: boolean,
    syncHosts: boolean
  ) => Promise<void>;
}

export function LinkProjectModal({
  open,
  domainSuffix,
  onClose,
  onLink,
}: LinkProjectModalProps) {
  const [path, setPath] = useState("");
  const [domain, setDomain] = useState("");
  const [docRoot, setDocRoot] = useState("");
  const [sslEnabled, setSslEnabled] = useState(true);
  const [syncHosts, setSyncHosts] = useState(true);
  const [submitting, setSubmitting] = useState(false);

  if (!open) return null;

  const suffix = domainSuffix.replace(/^\./, "") || "test";

  const handleBrowse = async () => {
    const picked = await api.pickFolder(path || undefined);
    if (picked) {
      setPath(picked);
      if (!domain.trim()) {
        const folderName = picked.split(/[\\/]/).filter(Boolean).pop() ?? "app";
        const slug = folderName
          .toLowerCase()
          .replace(/[^a-z0-9-]/g, "-")
          .replace(/^-+|-+$/g, "");
        setDomain(`${slug || "app"}.${suffix}`);
      }
    }
  };

  const previewDomain = domain.trim()
    ? domain.includes(".")
      ? domain.trim().toLowerCase()
      : `${domain.trim().toLowerCase()}.${suffix}`
    : `my-project.${suffix}`;

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!path.trim() || submitting) return;
    setSubmitting(true);
    try {
      await onLink(
        path.trim(),
        domain.trim() || previewDomain,
        docRoot.trim() || null,
        sslEnabled,
        syncHosts
      );
      setPath("");
      setDomain("");
      setDocRoot("");
      onClose();
    } catch {
      // Parent handler displays toast notification; keep modal open for correction
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-slate-950/65 backdrop-blur-xs flex items-center justify-center p-4"
      onClick={() => !submitting && onClose()}
    >
      <form
        onSubmit={handleSubmit}
        onClick={(e) => e.stopPropagation()}
        className="w-full max-w-lg rounded-2xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-700/80 shadow-2xl overflow-hidden"
      >
        <div className="px-5 py-4 border-b border-slate-200 dark:border-slate-800 flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Link2 className="w-4 h-4 text-emerald-500" />
            <h2 className="text-[15px] font-semibold text-slate-900 dark:text-slate-100">
              Open / Link Existing Project
            </h2>
          </div>
          <button
            type="button"
            disabled={submitting}
            onClick={onClose}
            className="p-1 rounded-md text-slate-400 hover:text-slate-600 dark:hover:text-slate-200 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 space-y-4">
          <p className="text-xs text-slate-500 dark:text-slate-400 leading-relaxed">
            Mount any project folder from any drive directly to a custom local domain — no need to move or copy your files into <code className="font-mono">www/</code>.
          </p>

          {/* Project Folder Picker */}
          <div>
            <label className="block text-xs font-medium text-slate-700 dark:text-slate-300 mb-1.5">
              Project Folder
            </label>
            <div className="flex gap-2">
              <input
                value={path}
                onChange={(e) => setPath(e.target.value)}
                placeholder="D:\Projects\my-laravel-app"
                className="flex-1 px-3 py-2 rounded-lg text-xs font-mono bg-slate-50 dark:bg-slate-900 border border-slate-200 dark:border-slate-700 text-slate-900 dark:text-slate-100 focus:outline-none focus:border-emerald-500"
              />
              <button
                type="button"
                onClick={handleBrowse}
                className="flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-medium bg-slate-100 dark:bg-slate-800 hover:bg-slate-200 dark:hover:bg-slate-700 text-slate-700 dark:text-slate-200 transition cursor-pointer shrink-0"
              >
                <FolderOpen className="w-3.5 h-3.5" />
                Browse
              </button>
            </div>
          </div>

          {/* Custom Local Domain */}
          <div>
            <label className="block text-xs font-medium text-slate-700 dark:text-slate-300 mb-1.5">
              Custom Local Domain
            </label>
            <div className="relative">
              <Globe className="w-3.5 h-3.5 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2" />
              <input
                value={domain}
                onChange={(e) => setDomain(e.target.value)}
                placeholder={`myshop.${suffix}`}
                className="w-full pl-9 pr-3 py-2 rounded-lg text-xs font-mono bg-slate-50 dark:bg-slate-900 border border-slate-200 dark:border-slate-700 text-slate-900 dark:text-slate-100 focus:outline-none focus:border-emerald-500"
              />
            </div>
            <div className="mt-1.5 text-[11px] font-mono text-slate-500">
              Preview:{" "}
              <span className="text-emerald-600 dark:text-emerald-400">
                {sslEnabled ? "https" : "http"}://{previewDomain}
              </span>
            </div>
          </div>

          {/* Optional Document Root */}
          <div>
            <label className="block text-xs font-medium text-slate-700 dark:text-slate-300 mb-1.5">
              Document Root Subfolder{" "}
              <span className="text-slate-400 font-normal">(optional — auto-detects public/ for Laravel & Symfony)</span>
            </label>
            <input
              value={docRoot}
              onChange={(e) => setDocRoot(e.target.value)}
              placeholder="Leave empty for auto-detect (or enter e.g. public, dist, web)"
              className="w-full px-3 py-2 rounded-lg text-xs font-mono bg-slate-50 dark:bg-slate-900 border border-slate-200 dark:border-slate-700 text-slate-900 dark:text-slate-100 focus:outline-none focus:border-emerald-500"
            />
          </div>

          {/* Toggles */}
          <div className="space-y-2 pt-1">
            <label className="flex items-center justify-between text-xs text-slate-700 dark:text-slate-300 cursor-pointer">
              <span>Enable Local HTTPS SSL Certificate</span>
              <input
                type="checkbox"
                checked={sslEnabled}
                onChange={(e) => setSslEnabled(e.target.checked)}
                className="w-4 h-4 accent-emerald-500 cursor-pointer"
              />
            </label>
            <label className="flex items-center justify-between text-xs text-slate-700 dark:text-slate-300 cursor-pointer">
              <span>Sync to Windows hosts file immediately</span>
              <input
                type="checkbox"
                checked={syncHosts}
                onChange={(e) => setSyncHosts(e.target.checked)}
                className="w-4 h-4 accent-emerald-500 cursor-pointer"
              />
            </label>
          </div>
        </div>

        <div className="px-5 py-3.5 bg-slate-50 dark:bg-slate-900/60 border-t border-slate-200 dark:border-slate-800 flex items-center justify-end gap-2">
          <button
            type="button"
            disabled={submitting}
            onClick={onClose}
            className="px-3.5 py-2 rounded-lg text-xs font-medium text-slate-600 dark:text-slate-300 hover:bg-slate-200/70 dark:hover:bg-slate-800 transition cursor-pointer"
          >
            Cancel
          </button>
          <button
            type="submit"
            disabled={!path.trim() || submitting}
            className="flex items-center gap-2 px-4 py-2 rounded-lg text-xs font-semibold bg-emerald-500 hover:bg-emerald-400 text-slate-950 disabled:opacity-50 transition cursor-pointer"
          >
            {submitting && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
            {submitting ? "Linking..." : "Link & Create VHost"}
          </button>
        </div>
      </form>
    </div>
  );
}
