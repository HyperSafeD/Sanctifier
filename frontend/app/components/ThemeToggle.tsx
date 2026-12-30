"use client";

import { Contrast, Monitor, Moon, Sun, type LucideIcon } from "lucide-react";
import { useTheme } from "../providers/theme-provider";
import type { Theme } from "../providers/theme-provider";

const OPTIONS: { value: Theme; label: string; Icon: LucideIcon }[] = [
  { value: "light",         label: "Light",         Icon: Sun },
  { value: "dark",          label: "Dark",          Icon: Moon },
  { value: "system",        label: "System",        Icon: Monitor },
  { value: "high-contrast", label: "High Contrast", Icon: Contrast },
];

/**
 * Compact icon switch. Each button keeps its full text name for screen readers
 * (and a tooltip), so it fits in the nav bar at every width.
 * `showLabels` adds the visible text, for roomy places like the mobile menu.
 */
export function ThemeToggle({ showLabels = false }: { showLabels?: boolean }) {
  const { theme, setTheme } = useTheme();

  return (
    <div
      role="group"
      aria-label="Theme selector"
      className={[
        showLabels
          ? "grid w-full max-w-sm grid-cols-2 gap-1 rounded-xl p-1"
          : "inline-flex shrink-0 items-center gap-0.5 rounded-full p-0.5",
        "border border-zinc-300 bg-white/60 text-sm dark:border-zinc-700 dark:bg-zinc-900/60 theme-high-contrast:border-white theme-high-contrast:bg-black",
      ].join(" ")}
    >
      {OPTIONS.map(({ value, label, Icon }) => {
        const active = theme === value;
        return (
          <button
            key={value}
            type="button"
            onClick={() => setTheme(value)}
            aria-pressed={active}
            aria-label={label}
            title={label}
            className={[
              "inline-flex items-center justify-center gap-1.5 transition-colors focus:outline-none focus-visible:ring-2 focus-visible:ring-zinc-400 focus-visible:ring-offset-1",
              showLabels ? "h-10 rounded-lg px-3" : "h-8 w-8 rounded-full",
              active
                ? "bg-zinc-900 text-white dark:bg-zinc-100 dark:text-zinc-900 theme-high-contrast:bg-yellow-300 theme-high-contrast:text-black"
                : "text-zinc-600 hover:bg-zinc-100 hover:text-zinc-900 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-100 theme-high-contrast:text-white",
            ].join(" ")}
          >
            <Icon aria-hidden="true" className="h-4 w-4" strokeWidth={2} />
            {showLabels && <span aria-hidden="true">{label}</span>}
          </button>
        );
      })}
    </div>
  );
}
