/**
 * playground/src/ui/toast.ts
 *
 * Toast notification manager with aria-live polite region for screen readers.
 */

export interface ToastOptions {
  message: string;
  type?: "info" | "success" | "warning" | "error";
  durationMs?: number;
}

export class ToastManager {
  private readonly container: HTMLElement;
  private readonly liveRegion: HTMLElement;

  constructor(parent: HTMLElement = document.body) {
    this.container = document.createElement("div");
    this.container.className = "toast-container";

    this.liveRegion = document.createElement("div");
    this.liveRegion.className = "sr-only";
    this.liveRegion.setAttribute("aria-live", "polite");
    this.liveRegion.setAttribute("aria-atomic", "true");

    parent.appendChild(this.container);
    parent.appendChild(this.liveRegion);
  }

  show(opts: ToastOptions): void {
    const { message, type = "info", durationMs = 3500 } = opts;

    // Announce to screen reader
    this.liveRegion.textContent = message;

    // Create toast visual element
    const toast = document.createElement("div");
    toast.className = `toast toast-${type}`;
    toast.setAttribute("role", "status");

    const textSpan = document.createElement("span");
    textSpan.textContent = message;
    toast.appendChild(textSpan);

    this.container.appendChild(toast);

    setTimeout(() => {
      toast.style.opacity = "0";
      toast.style.transition = "opacity 200ms ease";
      setTimeout(() => {
        toast.remove();
      }, 200);
    }, durationMs);
  }

  destroy(): void {
    this.container.remove();
    this.liveRegion.remove();
  }
}
