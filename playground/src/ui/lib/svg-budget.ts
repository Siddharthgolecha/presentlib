/** Maximum estimated SVG element count after resolving same-document references. */
export const MAX_SVG_RENDERED_ELEMENTS = 300_000;

export interface SvgReferenceTarget {
  elements: number;
  referenceStart: number;
  referenceEnd: number;
}

export type SvgReferenceBudgetResult = "within-budget" | "cycle" | "over-budget";

/**
 * Estimate copied/rendered nodes for all retained local href and CSS url references.
 * Reference ranges index the shared source-order reference list and avoid copying descendant edges.
 */
export function checkSvgReferenceBudget(
  elementCount: number,
  references: readonly string[],
  targets: ReadonlyMap<string, SvgReferenceTarget>,
): SvgReferenceBudgetResult {
  if (!Number.isSafeInteger(elementCount) || elementCount < 0 || elementCount > MAX_SVG_RENDERED_ELEMENTS) {
    return "over-budget";
  }

  const state = new Map<string, "visiting" | "complete">();
  const costs = new Map<string, number>();
  let estimatedTotal = elementCount;

  for (const rootReference of references) {
    const root = targets.get(rootReference);
    if (!root) continue;

    if (!costs.has(rootReference)) {
      if (state.get(rootReference) === "visiting") return "cycle";
      const stack: Array<{ id: string; nextReference: number; cost: number }> = [];
      const push = (id: string, target: SvgReferenceTarget): void => {
        state.set(id, "visiting");
        stack.push({ id, nextReference: target.referenceStart, cost: target.elements });
      };
      push(rootReference, root);

      while (stack.length > 0) {
        const current = stack[stack.length - 1]!;
        const target = targets.get(current.id)!;
        if (!Number.isSafeInteger(target.elements) || target.elements < 0
          || !Number.isSafeInteger(target.referenceStart) || !Number.isSafeInteger(target.referenceEnd)
          || target.referenceStart < 0 || target.referenceEnd < target.referenceStart
          || target.referenceEnd > references.length) return "over-budget";
        if (current.cost > MAX_SVG_RENDERED_ELEMENTS) return "over-budget";

        if (current.nextReference < target.referenceEnd) {
          const dependencyId = references[current.nextReference++]!;
          const dependency = targets.get(dependencyId);
          if (!dependency) continue;
          const dependencyState = state.get(dependencyId);
          if (dependencyState === "visiting") return "cycle";
          if (dependencyState === "complete") {
            current.cost += costs.get(dependencyId)!;
            if (!Number.isSafeInteger(current.cost) || current.cost > MAX_SVG_RENDERED_ELEMENTS) {
              return "over-budget";
            }
          } else {
            push(dependencyId, dependency);
          }
          continue;
        }

        costs.set(current.id, current.cost);
        state.set(current.id, "complete");
        stack.pop();
        const parent = stack[stack.length - 1];
        if (parent) {
          parent.cost += current.cost;
          if (!Number.isSafeInteger(parent.cost) || parent.cost > MAX_SVG_RENDERED_ELEMENTS) {
            return "over-budget";
          }
        }
      }
    }

    estimatedTotal += costs.get(rootReference)!;
    if (!Number.isSafeInteger(estimatedTotal) || estimatedTotal > MAX_SVG_RENDERED_ELEMENTS) {
      return "over-budget";
    }
  }

  return "within-budget";
}
