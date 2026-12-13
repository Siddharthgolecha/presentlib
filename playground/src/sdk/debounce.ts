export interface DebouncedFunction<T extends (...args: any[]) => any> {
  (...args: Parameters<T>): void;
  /** Cancel any pending invocation. */
  cancel(): void;
  /** Immediately invoke any pending call with the most recent arguments. */
  flush(): void;
  /** Returns true if an invocation is currently queued. */
  pending(): boolean;
}

/**
 * Creates a trailing debounced version of `fn` that delays invoking `fn` until
 * `delayMs` milliseconds have elapsed since the last time the debounced function was called.
 */
export function debounce<T extends (...args: any[]) => any>(
  fn: T,
  delayMs: number
): DebouncedFunction<T> {
  let timer: ReturnType<typeof setTimeout> | null = null;
  let lastArgs: Parameters<T> | null = null;
  let lastThis: unknown = null;

  function debounced(this: unknown, ...args: Parameters<T>): void {
    lastArgs = args;
    lastThis = this;
    if (timer !== null) {
      clearTimeout(timer);
    }
    timer = setTimeout(() => {
      const argsToCall = lastArgs;
      const thisToCall = lastThis;
      timer = null;
      lastArgs = null;
      lastThis = null;
      if (argsToCall !== null) {
        fn.apply(thisToCall, argsToCall);
      }
    }, delayMs);
  }

  debounced.cancel = function cancel(): void {
    if (timer !== null) {
      clearTimeout(timer);
      timer = null;
    }
    lastArgs = null;
    lastThis = null;
  };

  debounced.flush = function flush(): void {
    if (timer !== null) {
      clearTimeout(timer);
      timer = null;
      const argsToCall = lastArgs;
      const thisToCall = lastThis;
      lastArgs = null;
      lastThis = null;
      if (argsToCall !== null) {
        fn.apply(thisToCall, argsToCall);
      }
    }
  };

  debounced.pending = function pending(): boolean {
    return timer !== null;
  };

  return debounced;
}
