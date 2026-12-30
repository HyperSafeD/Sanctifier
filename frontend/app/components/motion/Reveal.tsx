"use client";

import { useEffect, useRef, type CSSProperties, type ReactNode } from "react";

interface RevealProps {
  children: ReactNode;
  /** Delay in milliseconds, for staggering siblings. */
  delay?: number;
  className?: string;
  as?: "div" | "section" | "li";
}

/**
 * Fades and lifts its children in the first time they scroll into view.
 * The animation lives in globals.css (`.reveal`), so reduced-motion users get
 * the final state with no movement.
 */
export function Reveal({ children, delay = 0, className = "", as = "div" }: RevealProps) {
  const ref = useRef<HTMLElement | null>(null);

  // Flips data-shown on the element itself: no React state, no re-render.
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const show = () => el.setAttribute("data-shown", "true");
    if (typeof IntersectionObserver === "undefined") {
      show();
      return;
    }
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          show();
          observer.disconnect();
        }
      },
      { rootMargin: "0px 0px -10% 0px", threshold: 0.15 },
    );
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const Tag = as;
  const style = { "--reveal-delay": `${delay}ms` } as CSSProperties;
  return (
    <Tag
      ref={ref as never}
      data-shown="false"
      className={`reveal ${className}`}
      style={style}
    >
      {children}
    </Tag>
  );
}
