// Pure helpers for the Problems panel.

import type { Diagnostic, Severity } from "../../sdk/types";

export const SEVERITY_ORDER: readonly Severity[] = ["error", "warning", "info"];

export interface SeverityCounts {
  error: number;
  warning: number;
  info: number;
  total: number;
}

export interface DiagnosticGroup {
  /** Project file path, or null for diagnostics without a file. */
  file: string | null;
  diagnostics: Diagnostic[];
  counts: SeverityCounts;
}

function rank(s: Severity): number {
  const i = SEVERITY_ORDER.indexOf(s);
  return i < 0 ? SEVERITY_ORDER.length : i;
}

const num = (n: number | null): number => (n === null ? Number.MAX_SAFE_INTEGER : n);

/** Severity (errors first), then file, line, column, code, message. Does not mutate the input. */
export function compareDiagnostics(a: Diagnostic, b: Diagnostic): number {
  return (
    rank(a.severity) - rank(b.severity) ||
    (a.file ?? "￿").localeCompare(b.file ?? "￿") ||
    num(a.line) - num(b.line) ||
    num(a.column) - num(b.column) ||
    a.code.localeCompare(b.code) ||
    a.message.localeCompare(b.message)
  );
}

export function sortDiagnostics(diags: readonly Diagnostic[]): Diagnostic[] {
  return [...diags].sort(compareDiagnostics);
}

export function countBySeverity(diags: readonly Diagnostic[]): SeverityCounts {
  const counts: SeverityCounts = { error: 0, warning: 0, info: 0, total: 0 };
  for (const d of diags) {
    if (d.severity in counts) {
      counts[d.severity]++;
    }
    counts.total++;
  }
  return counts;
}

/** One line, no newlines: `file:line:col message` (location parts omitted when unknown). */
export function diagnosticLabel(d: Diagnostic, maxLength = 200): string {
  let loc = d.file ?? "";
  if (d.line !== null) {
    loc += `${loc ? ":" : ""}${d.line}`;
    if (d.column !== null) {
      loc += `:${d.column}`;
    }
  }
  const message = d.message.replace(/\s+/g, " ").trim();
  const text = loc ? `${loc} ${message}` : message;
  return text.length > maxLength ? `${text.slice(0, Math.max(1, maxLength - 1))}…` : text;
}

/**
 * Group by file, files with errors first, then by name; the "no file" group sorts last. Within a group
 * diagnostics are sorted by severity then position.
 */
export function groupDiagnostics(diags: readonly Diagnostic[]): DiagnosticGroup[] {
  const byFile = new Map<string | null, Diagnostic[]>();
  for (const d of sortDiagnostics(diags)) {
    const list = byFile.get(d.file);
    if (list) {
      list.push(d);
    } else {
      byFile.set(d.file, [d]);
    }
  }
  const groups: DiagnosticGroup[] = [...byFile].map(([file, list]) => ({
    file,
    diagnostics: list,
    counts: countBySeverity(list),
  }));
  groups.sort(
    (a, b) =>
      (a.file === null ? 1 : 0) - (b.file === null ? 1 : 0) ||
      b.counts.error - a.counts.error ||
      b.counts.warning - a.counts.warning ||
      (a.file ?? "").localeCompare(b.file ?? ""),
  );
  return groups;
}

/** Short summary for a badge/tooltip, e.g. `2 errors, 1 warning`; `No problems` when empty. */
export function summarizeCounts(c: SeverityCounts): string {
  const parts: string[] = [];
  if (c.error) parts.push(`${c.error} ${c.error === 1 ? "error" : "errors"}`);
  if (c.warning) parts.push(`${c.warning} ${c.warning === 1 ? "warning" : "warnings"}`);
  if (c.info) parts.push(`${c.info} info`);
  return parts.length > 0 ? parts.join(", ") : "No problems";
}
