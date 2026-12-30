import rows from "./visits.js";

export default loadJSON("data/metadata.json").title;
export const visits = rows;
export const total = rows.reduce((sum, row) => sum + row.visits, 0);
