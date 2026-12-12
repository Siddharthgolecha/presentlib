// Replace the layout below with a call to any local library and translate its result to
// the provider protocol. Write logs to stderr so stdout remains one JSON response.
import { readFileSync } from "node:fs";

const request = JSON.parse(readFileSync(0, "utf8"));
if (request.version !== 1) throw new Error("Unsupported provider version");
const labels = request.source.split("→").map((label) => label.trim()).filter(Boolean);
if (labels.length === 0) throw new Error("At least one step is required");

const width = 140;
const gap = 36;
const height = 54;
const elements = labels.flatMap((label, index) => {
  const x = index * (width + gap);
  const shape = {type: "shape", shape: "rounded", rect: [x, 0, width, height], label,
    stroke: request.theme.colors.primary};
  if (index === 0) return [shape];
  const line = {type: "connector", points: [[x - gap, height / 2], [x, height / 2]]};
  return [line, shape];
});

console.log(JSON.stringify({
  version: 1, type: "native", width_pt: labels.length * (width + gap) - gap,
  height_pt: height, elements,
}));
