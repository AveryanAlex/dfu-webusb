import __wbg_init from "./generated/dfu_webusb.js";

let initialized = false;
let initPromise: Promise<void> | null = null;

/**
 * Initialize the WASM module. Must be called (and awaited) before
 * `connect()`. Safe to call multiple times — subsequent calls are
 * no-ops. Pass a custom URL/Response to override the default
 * `.wasm` location derived from `import.meta.url`.
 */
export async function init(
  input?: RequestInfo | URL,
): Promise<void> {
  if (initialized) return;
  if (!initPromise) {
    initPromise = __wbg_init(input).then(() => {
      initialized = true;
    });
  }
  return initPromise;
}
