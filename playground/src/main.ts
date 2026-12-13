/**
 * playground/src/main.ts
 *
 * Application entry point for the presentlib browser playground.
 */

import "./styles/main.css";
import "./styles/fonts.generated.css";
import { PlaygroundApp } from "./ui/app";

function mount(): void {
  const root = document.getElementById("app");
  if (!root) {
    throw new Error("Could not find root #app element");
  }

  new PlaygroundApp(root);
}

if (document.readyState === "loading") {
  document.addEventListener("DOMContentLoaded", mount);
} else {
  mount();
}
