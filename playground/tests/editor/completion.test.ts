// @vitest-environment jsdom
import { describe, it, expect } from "vitest";
import { EditorState } from "@codemirror/state";
import { CompletionContext } from "@codemirror/autocomplete";
import { presentlibCompletionSource } from "../../src/editor/completion";

function getCompletions(doc: string, pos: number, mode: "html" | "css" = "html") {
  const state = EditorState.create({ doc });
  const context = new CompletionContext(state, pos, true);
  return presentlibCompletionSource(context, mode);
}

describe("Autocompletion Source", () => {
  it("suggests HTML tag names after '<'", () => {
    const doc = "<";
    const res = getCompletions(doc, 1, "html");
    expect(res).not.toBeNull();
    const labels = res!.options.map((o) => o.label);
    expect(labels).toContain("slide");
    expect(labels).toContain("row");
    expect(labels).toContain("column");
    expect(labels).toContain("grid");
    expect(labels).toContain("chart");
    expect(labels).toContain("table");
    expect(labels).toContain("smartart");
  });

  it("suggests tag names with prefix '<sl'", () => {
    const doc = "<sl";
    const res = getCompletions(doc, 3, "html");
    expect(res).not.toBeNull();
    expect(res!.from).toBe(1);
    const labels = res!.options.map((o) => o.label);
    expect(labels).toContain("slide");
    expect(labels).toContain("slot");
  });

  it("suggests attribute names inside a known tag '<slide '", () => {
    const doc = "<slide ";
    const res = getCompletions(doc, doc.length, "html");
    expect(res).not.toBeNull();
    const labels = res!.options.map((o) => o.label);
    expect(labels).toContain("layout");
    expect(labels).toContain("transition");
    expect(labels).toContain("name");
    expect(labels).toContain("notes");
    expect(labels).toContain("gap");
    expect(labels).toContain("padding");
  });

  it("suggests specific chart attributes inside '<chart '", () => {
    const doc = "<chart ";
    const res = getCompletions(doc, doc.length, "html");
    expect(res).not.toBeNull();
    const labels = res!.options.map((o) => o.label);
    expect(labels).toContain("kind");
    expect(labels).toContain("categories");
    expect(labels).toContain("show-legend");
  });

  it("suggests enumerated attribute values inside layout='...'", () => {
    const doc = '<slide layout="';
    const res = getCompletions(doc, doc.length, "html");
    expect(res).not.toBeNull();
    const labels = res!.options.map((o) => o.label);
    expect(labels).toContain("column");
    expect(labels).toContain("row");
    expect(labels).toContain("grid");
    expect(labels).toContain("stack");
  });

  it("suggests transition values inside transition='...'", () => {
    const doc = '<slide transition="';
    const res = getCompletions(doc, doc.length, "html");
    expect(res).not.toBeNull();
    const labels = res!.options.map((o) => o.label);
    expect(labels).toContain("fade");
    expect(labels).toContain("wipe");
    expect(labels).toContain("push");
    expect(labels).toContain("zoom");
  });

  it("suggests theme colors inside color attributes bg='...'", () => {
    const doc = '<box bg="';
    const res = getCompletions(doc, doc.length, "html");
    expect(res).not.toBeNull();
    const labels = res!.options.map((o) => o.label);
    expect(labels).toContain("primary");
    expect(labels).toContain("teal");
    expect(labels).toContain("surface");
    expect(labels).toContain("background");
  });

  it("suggests CSS properties in a CSS file", () => {
    const doc = "slide { ";
    const res = getCompletions(doc, doc.length, "css");
    expect(res).not.toBeNull();
    const labels = res!.options.map((o) => o.label);
    expect(labels).toContain("display");
    expect(labels).toContain("flex-direction");
    expect(labels).toContain("font-family");
    expect(labels).toContain("color");
    expect(labels).toContain("border-radius");
  });

  it("suggests CSS property values after 'display:'", () => {
    const doc = "slide { display: ";
    const res = getCompletions(doc, doc.length, "css");
    expect(res).not.toBeNull();
    const labels = res!.options.map((o) => o.label);
    expect(labels).toContain("flex");
    expect(labels).toContain("grid");
    expect(labels).toContain("stack");
    expect(labels).toContain("block");
    expect(labels).toContain("none");
  });

  it("suggests theme colors and functions after 'color:'", () => {
    const doc = "p { color: ";
    const res = getCompletions(doc, doc.length, "css");
    expect(res).not.toBeNull();
    const labels = res!.options.map((o) => o.label);
    expect(labels).toContain("primary");
    expect(labels).toContain("navy");
    expect(labels).toContain("muted");
    expect(labels).toContain("var()");
    expect(labels).toContain("rgb()");
  });

  it("suggests CSS inside HTML <style> block", () => {
    const doc = "<deck>\n<style>\n  .card { ";
    const res = getCompletions(doc, doc.length, "html");
    expect(res).not.toBeNull();
    const labels = res!.options.map((o) => o.label);
    expect(labels).toContain("background");
    expect(labels).toContain("gap");
    expect(labels).toContain("padding");
  });

  it("suggests CSS inside HTML inline style='...'", () => {
    const doc = '<p style="font-weight: ';
    const res = getCompletions(doc, doc.length, "html");
    expect(res).not.toBeNull();
    const labels = res!.options.map((o) => o.label);
    expect(labels).toContain("bold");
    expect(labels).toContain("normal");
    expect(labels).toContain("semibold");
  });
});
