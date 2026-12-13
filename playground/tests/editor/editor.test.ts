// @vitest-environment jsdom
import { describe, it, expect, vi } from "vitest";
import { createEditor } from "../../src/editor";

describe("createEditor Handle", () => {
  it("initializes with doc content and exposes getDoc/setDoc", () => {
    const parent = document.createElement("div");
    document.body.appendChild(parent);

    const initialDoc = "<deck>\n  <slide>\n    <h1>Hello</h1>\n  </slide>\n</deck>";
    let changedDoc = "";

    const handle = createEditor({
      parent,
      doc: initialDoc,
      language: "html",
      onChange: (doc) => {
        changedDoc = doc;
      },
    });

    expect(handle.getDoc()).toBe(initialDoc);

    const newDoc = "<deck>\n  <slide>\n    <h1>Updated</h1>\n  </slide>\n</deck>";
    handle.setDoc(newDoc);

    expect(handle.getDoc()).toBe(newDoc);
    expect(changedDoc).toBe(newDoc);

    handle.destroy();
    parent.remove();
  });

  it("handles setTheme without throwing", () => {
    const parent = document.createElement("div");
    document.body.appendChild(parent);

    const handle = createEditor({
      parent,
      doc: "/* CSS */\nbody { color: red; }",
      language: "css",
      onChange: () => {},
    });

    expect(() => {
      handle.setTheme("dark");
      handle.setTheme("light");
    }).not.toThrow();

    handle.destroy();
    parent.remove();
  });

  it("handles revealLine and focus", () => {
    const parent = document.createElement("div");
    document.body.appendChild(parent);

    const doc = "Line 1\nLine 2\nLine 3\nLine 4\nLine 5";
    const handle = createEditor({
      parent,
      doc,
      language: "html",
      onChange: () => {},
    });

    expect(() => {
      handle.revealLine(3, 4);
      handle.revealLine(100); // clamps safely
      handle.focus();
    }).not.toThrow();

    handle.destroy();
    parent.remove();
  });

  it("fires onSave callback on saveCommand if provided", () => {
    const parent = document.createElement("div");
    document.body.appendChild(parent);

    const onSave = vi.fn();
    const handle = createEditor({
      parent,
      doc: "test",
      language: "html",
      onChange: () => {},
      onSave,
    });

    // Simulate Mod-s key event on view DOM
    const event = new KeyboardEvent("keydown", {
      key: "s",
      ctrlKey: true,
      bubbles: true,
      cancelable: true,
    });
    handle.view.contentDOM.dispatchEvent(event);

    expect(onSave).toHaveBeenCalled();

    handle.destroy();
    parent.remove();
  });

  it("supports accessible escape via Escape then Tab", () => {
    const parent = document.createElement("div");
    document.body.appendChild(parent);

    const handle = createEditor({
      parent,
      doc: "test",
      language: "html",
      onChange: () => {},
    });

    // Press Escape
    const escEvent = new KeyboardEvent("keydown", {
      key: "Escape",
      bubbles: true,
      cancelable: true,
    });
    handle.view.contentDOM.dispatchEvent(escEvent);

    // Next Tab should not be consumed / trapped by indent
    const tabEvent = new KeyboardEvent("keydown", {
      key: "Tab",
      bubbles: true,
      cancelable: true,
    });
    const dispatched = handle.view.contentDOM.dispatchEvent(tabEvent);
    // Since tab command returned false (not handled), event was not prevented by CodeMirror
    expect(dispatched).toBe(true);

    handle.destroy();
    parent.remove();
  });
});
