import * as sdk from "@presentlib/native";
import { heading, regionalSales } from "./sales.js";

const deck = new sdk.Deck("Report");
deck.addSlide("report").add(sdk.h1(heading, { id: "heading" }), ...regionalSales(sdk));
const result = await deck.compile({ outputs: ["pptx"] });
await result.savePptx("sales-report.pptx");
