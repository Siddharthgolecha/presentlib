/**
 * playground/src/ui/notice-banner.ts
 *
 * Slim dismissible experimental notice banner.
 */

import { AppStore } from "./state";
import { saveMeta } from "./lib/persistence";

export class NoticeBanner {
  readonly element: HTMLElement;
  private readonly store: AppStore;

  constructor(store: AppStore) {
    this.store = store;
    this.element = document.createElement("div");
    this.element.className = "notice-banner";
    this.element.setAttribute("data-testid", "experimental-notice");
    this.element.setAttribute("role", "region");
    this.element.setAttribute("aria-label", "Experimental notice");

    this.render();
  }

  private render(): void {
    const textDiv = document.createElement("div");
    textDiv.className = "notice-banner-text";
    textDiv.innerHTML = `
      <span><strong>Experimental:</strong> This is a browser dev build of presentlib (no scripting, no filesystem access, bundled fonts only). Review exported presentations in PowerPoint. <a href="../dev/playground.html" target="_blank" rel="noopener">Learn more</a>.</span>
    `;

    const closeBtn = document.createElement("button");
    closeBtn.className = "notice-dismiss-btn";
    closeBtn.setAttribute("aria-label", "Dismiss notice");
    closeBtn.innerHTML = "&times;";
    closeBtn.title = "Dismiss notice";

    closeBtn.addEventListener("click", () => {
      this.store.setState({ noticeDismissed: true });
      void saveMeta("notice-dismissed", "true");
      this.element.style.display = "none";
    });

    this.element.appendChild(textDiv);
    this.element.appendChild(closeBtn);

    const state = this.store.getState();
    if (state.noticeDismissed) {
      this.element.style.display = "none";
    }
  }
}
