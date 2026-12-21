/**
 * playground/src/ui/notice-banner.ts
 *
 * One quiet, dismissible line that says what the browser build cannot do.
 */

import { AppStore } from "./state";
import { saveMeta } from "./lib/persistence";
import { icon } from "./icons";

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
    const text = document.createElement("p");
    text.className = "notice-banner-text";

    const strong = document.createElement("strong");
    strong.textContent = "Experimental.";

    const learnMore = document.createElement("a");
    learnMore.href = "../dev/playground.html";
    learnMore.target = "_blank";
    learnMore.rel = "noopener";
    learnMore.textContent = "Learn more";

    text.append(
      strong,
      " Browser build: no scripts, no file system, bundled fonts only. Check exports in PowerPoint. ",
      learnMore,
    );

    const closeBtn = document.createElement("button");
    closeBtn.className = "notice-dismiss-btn";
    closeBtn.setAttribute("aria-label", "Dismiss notice");
    closeBtn.title = "Dismiss notice";
    closeBtn.appendChild(icon("x", 14));

    closeBtn.addEventListener("click", () => {
      this.store.setState({ noticeDismissed: true });
      void saveMeta("notice-dismissed", "true");
      this.element.style.display = "none";
    });

    this.element.append(icon("info", 14), text, closeBtn);

    // Bootstrap reads the stored dismissal after the banner is built, so follow the state.
    this.store.subscribe((state) => {
      if (state.noticeDismissed) this.element.style.display = "none";
    });
  }
}
