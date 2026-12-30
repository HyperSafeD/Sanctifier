import { describe, expect, it } from "vitest";
import { findingLine, HERO_CONTRACT, RECORDED_FINDINGS, toHeroFindings } from "./hero-scan";
import type { Finding } from "../types";

const lines = HERO_CONTRACT.split("\n");
const f = (p: Partial<Finding>): Finding => ({
  id: p.code ?? "x",
  code: "S001",
  severity: "medium",
  category: "",
  title: "t",
  location: "",
  raw: null,
  ...p,
});

describe("hero sample", () => {
  it("recorded findings point at the lines they describe", () => {
    expect(lines[10 - 1]).toMatch(/pub fn withdraw/);
    expect(lines[12 - 1]).toMatch(/balance - amount/);
    for (const r of RECORDED_FINDINGS) expect(r.line).toBeLessThanOrEqual(lines.length);
  });
});

describe("findingLine", () => {
  it("prefers the engine line, then name:line, then the fn declaration", () => {
    expect(findingLine(f({ line: 11, location: "withdraw:12" }))).toBe(11);
    expect(findingLine(f({ location: "withdraw:12" }))).toBe(12);
    expect(findingLine(f({ location: "withdraw" }))).toBe(10);
    expect(findingLine(f({ location: "" }))).toBe(1);
    expect(findingLine(f({ location: "x:999" }))).toBe(lines.length);
  });
});

describe("toHeroFindings", () => {
  it("dedupes by code and line and sorts by severity then line", () => {
    const out = toHeroFindings([
      f({ code: "S026", location: "withdraw:12" }),
      f({ code: "S026", location: "withdraw:12" }),
      f({ code: "S002", location: "withdraw", line: 11 }),
      f({ code: "S001", severity: "critical", location: "withdraw:10" }),
    ]);
    expect(out.map((o) => `${o.code}@${o.line}`)).toEqual(["S001@10", "S002@11", "S026@12"]);
  });
});
