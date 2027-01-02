export const categories = ["Paris, France", "Tokyo"];
export const values = [112, 106];
export const records = categories.map((Region, index) => ({ Region, Revenue: values[index] }));

// The same function receives the installed Node or browser factories.
export function regionalSales({ chart, chartFromRecords, tableFromRecords }, data = records) {
  return [
    chart(chartFromRecords(data, "Region", ["Revenue"]), { id: "sales", height: 210 }),
    tableFromRecords(data, ["Region", "Revenue"], { id: "figures" }),
  ];
}

export const heading = "Regional sales";
