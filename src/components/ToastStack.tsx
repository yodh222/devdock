import { AlertCircle, CheckCircle2, Info, X } from "lucide-react";
import type { ToastItem } from "../types";

interface ToastStackProps {
  toasts: ToastItem[];
  onDismiss: (id: string) => void;
}

export function ToastStack({ toasts, onDismiss }: ToastStackProps) {
  if (toasts.length === 0) return null;

  return (
    <div className="fixed bottom-10 right-4 z-50 flex flex-col gap-2 max-w-sm w-full pointer-events-none">
      {toasts.map((t) => (
        <div
          key={t.id}
          className="pointer-events-auto flex items-start gap-2.5 p-3 rounded-xl bg-white dark:bg-[#111827] border border-slate-200 dark:border-slate-700/80 shadow-xl text-xs"
        >
          {t.type === "success" ? (
            <CheckCircle2 className="w-4 h-4 text-emerald-500 shrink-0 mt-0.5" />
          ) : t.type === "error" ? (
            <AlertCircle className="w-4 h-4 text-red-500 shrink-0 mt-0.5" />
          ) : (
            <Info className="w-4 h-4 text-sky-500 shrink-0 mt-0.5" />
          )}
          <div className="flex-1 min-w-0">
            <div className="font-semibold text-slate-900 dark:text-slate-100">
              {t.title}
            </div>
            {t.detail && (
              <div className="text-slate-500 dark:text-slate-400 mt-0.5 break-words">
                {t.detail}
              </div>
            )}
          </div>
          <button
            onClick={() => onDismiss(t.id)}
            className="text-slate-400 hover:text-slate-600 dark:hover:text-slate-200 cursor-pointer"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      ))}
    </div>
  );
}
