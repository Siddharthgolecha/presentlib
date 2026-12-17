// Curated example projects for the playground. Each example lives in its own folder
// (src/examples/<id>/) as real HTML/CSS files that are imported as raw text, so the sources stay
// readable in diffs. See README.md for the folder convention shared with
// scripts/check-examples-native.mjs.

import type { ExampleProject } from "../sdk/types";

import welcomeDeck from "./welcome/deck.html?raw";
import welcomeCss from "./welcome/styles.css?raw";
import titleSlideDeck from "./title-slide/deck.html?raw";
import flexboxDeck from "./flexbox/deck.html?raw";
import gridDeck from "./grid/deck.html?raw";
import chartsDeck from "./charts/deck.html?raw";
import tablesDeck from "./tables/deck.html?raw";
import shapesDiagramsDeck from "./shapes-diagrams/deck.html?raw";
import mathDeck from "./math/deck.html?raw";
import multiSlideDeck from "./multi-slide-deck/deck.html?raw";
import multiSlideCss from "./multi-slide-deck/styles.css?raw";
import shuttleRehearsalDeck from "./shuttle-rehearsal/deck.html?raw";
import morphTabsDeck from "./morph-tabs/deck.html?raw";
import morphTabsCss from "./morph-tabs/styles.css?raw";
import cinematicTimelineDeck from "./cinematic-timeline/deck.html?raw";
import cinematicTimelineCss from "./cinematic-timeline/styles.css?raw";
import trailerDeck from "./presentlib-trailer/deck.html?raw";
import trailerCss from "./presentlib-trailer/styles.css?raw";
import corporateDeck from "./corporate/deck.html?raw";
import corporateCss from "./corporate/styles.css?raw";
import researchDeck from "./research/deck.html?raw";
import researchCss from "./research/styles.css?raw";
import codeBlocksDeck from "./code-blocks/deck.html?raw";
import darkThemeDeck from "./dark-theme/deck.html?raw";
import darkThemeCss from "./dark-theme/styles.css?raw";

export const defaultExampleId = "welcome";

export const examples: ExampleProject[] = [
  {
    id: "welcome",
    title: "Welcome to presentlib",
    summary: "Presentations as code. Create. Compose. Compile. A three slide tour in the presentlib palette.",
    category: "Basics",
    entry: "deck.html",
    files: { "deck.html": welcomeDeck, "styles.css": welcomeCss },
  },
  {
    id: "title-slide",
    title: "Title slide",
    summary: "A single title slide with an accent rule, a subtitle and a byline.",
    category: "Basics",
    entry: "deck.html",
    files: { "deck.html": titleSlideDeck },
  },
  {
    id: "flexbox",
    title: "Flexbox layout",
    summary: "Rows, columns, flex-grow, spacers, justify and align.",
    category: "Layout",
    entry: "deck.html",
    files: { "deck.html": flexboxDeck },
  },
  {
    id: "grid",
    title: "Grid layout",
    summary: "Column counts, weights, spans and CSS grid-template-columns.",
    category: "Layout",
    entry: "deck.html",
    files: { "deck.html": gridDeck },
  },
  {
    id: "charts",
    title: "Native charts",
    summary: "Column, line, pie, doughnut, stacked bar, combo, scatter and area charts.",
    category: "Data",
    entry: "deck.html",
    files: { "deck.html": chartsDeck },
  },
  {
    id: "tables",
    title: "Native tables",
    summary: "Striped and bordered tables, merged cells, data bars and sparklines.",
    category: "Data",
    entry: "deck.html",
    files: { "deck.html": tablesDeck },
  },
  {
    id: "shapes-diagrams",
    title: "Shapes and diagrams",
    summary: "Native shapes, connectors and text-defined flowchart and sequence diagrams.",
    category: "Diagrams",
    entry: "deck.html",
    files: { "deck.html": shapesDiagramsDeck },
  },
  {
    id: "math",
    title: "Math and equations",
    summary: "Display and inline LaTeX equations: fractions, sums, limits and matrices.",
    category: "Math",
    entry: "deck.html",
    files: { "deck.html": mathDeck },
  },
  {
    id: "multi-slide-deck",
    title: "Launch talk (7 slides)",
    summary: "A complete talk with sections, speaker notes, transitions, a chart and a roadmap.",
    category: "Decks",
    entry: "deck.html",
    files: { "deck.html": multiSlideDeck, "styles.css": multiSlideCss },
  },
  {
    id: "shuttle-rehearsal",
    title: "Harbor shuttle rehearsal",
    summary: "Reveal crew checks, Morph between routes, click to move the shuttle, and watch a timed handoff.",
    category: "Motion",
    entry: "deck.html",
    files: { "deck.html": shuttleRehearsalDeck },
  },
  {
    id: "morph-tabs",
    title: "Interactive 5-tab deck",
    summary: "Jump between five parts of a deck design system and watch the active tab and progress bar move.",
    category: "Motion",
    entry: "deck.html",
    files: { "deck.html": morphTabsDeck, "styles.css": morphTabsCss },
  },
  {
    id: "cinematic-timeline",
    title: "Escape Velocity: a self-running film",
    summary: "Watch seventy years of spaceflight play as a film, with narration, diagrams, motion paths and data in every scene.",
    category: "Motion",
    entry: "deck.html",
    files: { "deck.html": cinematicTimelineDeck, "styles.css": cinematicTimelineCss },
  },
  {
    id: "presentlib-trailer",
    title: "presentlib: the launch film",
    summary: "A self-running trailer in native objects: a showcase, the reveal that every frame is editable PowerPoint, live preview, data, templates, AI agents and helpers to build on.",
    category: "Motion",
    entry: "deck.html",
    files: { "deck.html": trailerDeck, "styles.css": trailerCss },
  },
  {
    id: "corporate",
    title: "Corporate layouts",
    summary: "Branded cover, content and section layouts built with HTML layout and slot elements.",
    category: "Decks",
    entry: "deck.html",
    files: { "deck.html": corporateDeck, "styles.css": corporateCss },
  },
  {
    id: "research",
    title: "Research talk",
    summary: "Title, abstract, equations, inline SVG figures, a results table and references.",
    category: "Decks",
    entry: "deck.html",
    files: { "deck.html": researchDeck, "styles.css": researchCss },
  },
  {
    id: "code-blocks",
    title: "Code blocks",
    summary: "Syntax-highlighted code with line numbers, highlights and light or dark themes.",
    category: "Basics",
    entry: "deck.html",
    files: { "deck.html": codeBlocksDeck },
  },
  {
    id: "dark-theme",
    title: "Dark theme",
    summary: "A dark deck with theme variables, metric cards, a line chart and a table.",
    category: "Decks",
    entry: "deck.html",
    files: { "deck.html": darkThemeDeck, "styles.css": darkThemeCss },
  },
];
