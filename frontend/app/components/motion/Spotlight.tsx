"use client";

import { useRef, type ReactNode, type PointerEvent } from "react";

interface SpotlightProps {
  children: ReactNode;
  className?: string;
  /** Tilt the element towards the pointer, in degrees (0 disables). */
  tilt?: number;
}

/**
 * Tracks the pointer inside the element and exposes it as `--mx` / `--my`
 * (pixels) and `--rx` / `--ry` (tilt degrees). CSS in globals.css
 * (`.spotlight`, `.tilt`) draws the glow and applies the tilt, and turns both
 * off for reduced-motion users.
 */
export function Spotlight({ children, className = "", tilt = 0 }: SpotlightProps) {
  const ref = useRef<HTMLDivElement>(null);
  const frame = useRef<number | null>(null);

  const onMove = (e: PointerEvent<HTMLDivElement>) => {
    const el = ref.current;
    if (!el || e.pointerType === "touch") return;
    const rect = el.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    if (frame.current !== null) cancelAnimationFrame(frame.current);
    frame.current = requestAnimationFrame(() => {
      el.style.setProperty("--mx", `${x}px`);
      el.style.setProperty("--my", `${y}px`);
      if (tilt) {
        el.style.setProperty("--ry", `${((x / rect.width) * 2 - 1) * tilt}deg`);
        el.style.setProperty("--rx", `${-((y / rect.height) * 2 - 1) * tilt}deg`);
      }
    });
  };

  const onLeave = () => {
    const el = ref.current;
    if (!el) return;
    el.style.setProperty("--rx", "0deg");
    el.style.setProperty("--ry", "0deg");
  };

  return (
    <div
      ref={ref}
      onPointerMove={onMove}
      onPointerLeave={onLeave}
      className={`spotlight ${tilt ? "tilt" : ""} ${className}`}
    >
      {children}
    </div>
  );
}
