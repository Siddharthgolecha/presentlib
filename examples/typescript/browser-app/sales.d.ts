export const categories: string[], values: number[], heading: string;

type SDK = typeof import("@presentlib/browser");
export const records: { Region:string; Revenue:number }[];
export function regionalSales(
  factories: Pick<SDK, "chart" | "chartFromRecords" | "tableFromRecords">,
  data?: typeof records,
): [ReturnType<SDK["chart"]>, ReturnType<SDK["tableFromRecords"]>];
