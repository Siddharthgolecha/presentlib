import { DeckBase, chart, text, row, Transition, tableFromRecords } from "./author";
import type { ChartTrendlineSpec } from "./spec";

const trend: ChartTrendlineSpec = {kind:"linear", order:null, period:2};
const deck = new DeckBase("Sales");
const slide = deck.addSlide("sales", {transition: Transition.fade({duration:400})});
slide.add(row({gap:10}, text("Paris"), chart({
  categories: ["A","B"] as const,
  series: [{name:"Cities", values:new Float64Array([1,2]), trendlines:[trend]}],
})), tableFromRecords([{city:"Paris", count:1}], ["city","count"]));
// @ts-expect-error readonly snapshots cannot mutate authored state
deck.snapshot().slides.push(slide);
// @ts-expect-error bad trendline order
const invalid: ChartTrendlineSpec = {kind:"linear",order:"one"};
// @ts-expect-error series values must be numeric
chart({categories:["A"],series:[{name:"X",values:["1"]}]});
// @ts-expect-error attributes are generated from the schema
text("Bad", {attrs:{forged:"yes"}});


import {extendedChart, icon, svg} from "./author";
slide.add(icon("check", {size: 48, alt: "Done"}));
slide.add(svg('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"/>'));
slide.add(extendedChart("waterfall", [{label:"Opening",value:12,total:true}]));
// @ts-expect-error ChartEx requires one of the supported extended chart kinds
extendedChart("combo", [{label:"Revenue",value:10}]);
// @ts-expect-error Authored icons take a name
icon({name:"check"});
