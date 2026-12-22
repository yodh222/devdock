import { useState } from "react";
import { Loader2, Sparkles, X } from "lucide-react";

interface QuickCreateModalProps {
  open: boolean;
  domainSuffix: string;
  onClose: () => void;
  onCreate: (name: string, template: string) => Promise<void>;
}

const TEMPLATES = [
  {
    id: "blank-php",
    name: "Blank PHP Starter",
    desc: "Instant index.php ready to code offline",
    req: "Instant",
  },
  {
    id: "laravel",
    name: "Laravel",
    desc: "Latest Laravel app via Composer",
    req: "PHP + Composer",
  },
  {
    id: "wordpress",
    name: "WordPress",
    desc: "Downloads & extracts latest wordpress.org",
    req: "PHP + MariaDB",
  },
  {
    id: "vite-react",
    name: "Vite + React TS",
    desc: "Modern React TypeScript frontend",
    req: "Node.js",
  },
  {
    id: "nextjs",
    name: "Next.js App Router",
    desc: "TypeScript + Tailwind + ESLint",
    req: "Node.js",
  },
  {
    id: "symfony",
    name: "Symfony Skeleton",
    desc: "Lightweight Symfony PHP project",
    req: "PHP + Composer",
  },
];

export function QuickCreateModal({
  open,
  domainSuffix,
  onClose,
  onCreate,
}: QuickCreateModalProps) {
  const [name, setName] = useState("");
  const [template, setTemplate] = useState("blank-php");
  const [creating, setCreating] = useState(false);

  if (!open) return null;

  const cleanSlug = name
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9-_]/g, "-")
    .replace(/^-+|-+$/g, "");

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!cleanSlug || creating) return;
    setCreating(true);
    try {
      await onCreate(cleanSlug, template);
      setName("");
      onClose();
    } catch {
      // Parent handler displays toast notification; keep modal open for correction
    } finally {
      setCreating(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-slate-950/65 backdrop-blur-xs flex items-center justify-center p-4"
      onClick={() => !creating && onClose()}
    >
      <form
        onSubmit={handleSubmit}
        onClick={(e) => e.stopPropagation()}
        className="w-full max-w-lg rounded-2xl bg-white dark:bg-[#0F172A] border border-slate-200 dark:border-slate-700/80 shadow-2xl overflow-hidden"
      >
        <div className="px-5 py-4 border-b border-slate-200 dark:border-slate-800 flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Sparkles className="w-4 h-4 text-emerald-500" />
            <h2 className="text-[15px] font-semibold text-slate-900 dark:text-slate-100">
              Quick Create App
            </h2>
          </div>
          <button
            type="button"
            disabled={creating}
            onClick={onClose}
            className="p-1 rounded-md text-slate-400 hover:text-slate-600 dark:hover:text-slate-200 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 space-y-4">
          <div>
            <label className="block text-xs font-medium text-slate-600 dark:text-slate-300 mb-1.5">
              Project Name
            </label>
            <input
              autoFocus
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="my-awesome-app"
              className="w-full px-3 py-2 rounded-lg text-sm bg-slate-50 dark:bg-slate-900 border border-slate-200 dark:border-slate-700 text-slate-900 dark:text-slate-100 font-mono focus:outline-none focus:border-emerald-500"
            />
            <div className="mt-1.5 text-[11px] font-mono text-slate-500">
              Auto URL:{" "}
              <span className="text-emerald-600 dark:text-emerald-400">
                https://{cleanSlug || "project"}.{domainSuffix.replace(/^\./, "")}
              </span>
            </div>
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-600 dark:text-slate-300 mb-2">
              Starter Template
            </label>
            <div className="grid grid-cols-2 gap-2">
              {TEMPLATES.map((t) => {
                const selected = template === t.id;
                return (
                  <button
                    key={t.id}
                    type="button"
                    onClick={() => setTemplate(t.id)}
                    className={`p-3 rounded-xl text-left border transition cursor-pointer ${
                      selected
                        ? "border-emerald-500 bg-emerald-500/10"
                        : "border-slate-200 dark:border-slate-800 bg-slate-50/50 dark:bg-slate-900/50 hover:border-slate-300 dark:hover:border-slate-700"
                    }`}
                  >
                    <div className="flex items-center justify-between">
                      <span className="text-xs font-semibold text-slate-900 dark:text-slate-100">
                        {t.name}
                      </span>
                      <span className="text-[10px] font-mono text-slate-500">
                        {t.req}
                      </span>
                    </div>
                    <p className="mt-1 text-[11px] text-slate-500 dark:text-slate-400 leading-snug">
                      {t.desc}
                    </p>
                  </button>
                );
              })}
            </div>
          </div>
        </div>

        <div className="px-5 py-3.5 bg-slate-50 dark:bg-slate-900/60 border-t border-slate-200 dark:border-slate-800 flex items-center justify-end gap-2">
          <button
            type="button"
            disabled={creating}
            onClick={onClose}
            className="px-3.5 py-2 rounded-lg text-xs font-medium text-slate-600 dark:text-slate-300 hover:bg-slate-200/70 dark:hover:bg-slate-800 transition cursor-pointer"
          >
            Cancel
          </button>
          <button
            type="submit"
            disabled={!cleanSlug || creating}
            className="flex items-center gap-2 px-4 py-2 rounded-lg text-xs font-semibold bg-emerald-500 hover:bg-emerald-400 text-slate-950 disabled:opacity-50 transition cursor-pointer"
          >
            {creating && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
            {creating ? "Scaffolding..." : "Create Project"}
          </button>
        </div>
      </form>
    </div>
  );
}
