"use client";

import type { ReactNode } from "react";
import { ScanProvider } from "./ScanContext";

export default function ScanLayout({ children }: { children: ReactNode }) {
  return <ScanProvider>{children}</ScanProvider>;
}
