/**
 * Mirrors the Rust `FunctionalDescriptor` fields exposed via
 * `#[wasm_bindgen(typescript_custom_section)]` in `js_api.rs`.
 */
export interface DfuDescriptor {
  canDownload: boolean;
  canUpload: boolean;
  manifestationTolerant: boolean;
  willDetach: boolean;
  detachTimeout: number;
  transferSize: number;
  dfuVersion: [number, number];
}

/**
 * Options passed to `connect()` — mirrors the Rust-side
 * `DfuConnectOptions` custom section.
 */
export interface DfuConnectOptions {
  interfaceNumber: number;
  alternateSetting: number;
  descriptor: DfuDescriptor;
  protocol?: { kind: "interface-string" } | { kind: "stm32-dfuse" };
}
