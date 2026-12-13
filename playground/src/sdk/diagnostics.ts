import type { Diagnostic, Severity } from "./types.js";

const SEVERITY_ORDER: Record<Severity, number> = {
  error: 0,
  warning: 1,
  info: 2,
};

/**
 * Filter diagnostics for a specific project file path.
 */
export function fileDiagnostics(diagnostics: readonly Diagnostic[], file: string): Diagnostic[] {
  return diagnostics.filter((diag) => diag.file === file);
}

/**
 * Sorts diagnostics by severity (error > warning > info), then file, slide, line, and column.
 */
export function sortDiagnostics(diagnostics: readonly Diagnostic[]): Diagnostic[] {
  return [...diagnostics].sort((a, b) => {
    // 1. Severity
    const sevA = SEVERITY_ORDER[a.severity] ?? 99;
    const sevB = SEVERITY_ORDER[b.severity] ?? 99;
    if (sevA !== sevB) {
      return sevA - sevB;
    }

    // 2. File (nulls first, then alphabetical)
    if (a.file !== b.file) {
      if (a.file === null) return -1;
      if (b.file === null) return 1;
      const fileCompare = a.file.localeCompare(b.file);
      if (fileCompare !== 0) return fileCompare;
    }

    // 3. Slide (nulls first, then ascending)
    const slideA = a.slide ?? -1;
    const slideB = b.slide ?? -1;
    if (slideA !== slideB) {
      return slideA - slideB;
    }

    // 4. Line (nulls first, then ascending)
    const lineA = a.line ?? -1;
    const lineB = b.line ?? -1;
    if (lineA !== lineB) {
      return lineA - lineB;
    }

    // 5. Column (nulls first, then ascending)
    const colA = a.column ?? -1;
    const colB = b.column ?? -1;
    if (colA !== colB) {
      return colA - colB;
    }

    // 6. Code
    return a.code.localeCompare(b.code);
  });
}
