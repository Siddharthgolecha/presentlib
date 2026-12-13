import { describe, expect, it, vi } from "vitest";
import { debounce } from "../../src/sdk/debounce.js";

describe("debounce helper", () => {
  it("delays execution until delayMs has elapsed", () => {
    vi.useFakeTimers();
    const spy = vi.fn();
    const debounced = debounce(spy, 100);

    debounced("first");
    debounced("second");
    debounced("third");

    expect(spy).not.toHaveBeenCalled();
    expect(debounced.pending()).toBe(true);

    vi.advanceTimersByTime(99);
    expect(spy).not.toHaveBeenCalled();

    vi.advanceTimersByTime(1);
    expect(spy).toHaveBeenCalledTimes(1);
    expect(spy).toHaveBeenCalledWith("third");
    expect(debounced.pending()).toBe(false);

    vi.useRealTimers();
  });

  it("cancel() clears the pending invocation", () => {
    vi.useFakeTimers();
    const spy = vi.fn();
    const debounced = debounce(spy, 100);

    debounced("test");
    expect(debounced.pending()).toBe(true);

    debounced.cancel();
    expect(debounced.pending()).toBe(false);

    vi.advanceTimersByTime(200);
    expect(spy).not.toHaveBeenCalled();

    vi.useRealTimers();
  });

  it("flush() immediately executes the pending invocation", () => {
    vi.useFakeTimers();
    const spy = vi.fn();
    const debounced = debounce(spy, 100);

    debounced("flushed-arg");
    expect(debounced.pending()).toBe(true);

    debounced.flush();
    expect(spy).toHaveBeenCalledTimes(1);
    expect(spy).toHaveBeenCalledWith("flushed-arg");
    expect(debounced.pending()).toBe(false);

    // Advancing timers should not call it again
    vi.advanceTimersByTime(200);
    expect(spy).toHaveBeenCalledTimes(1);

    vi.useRealTimers();
  });
});
