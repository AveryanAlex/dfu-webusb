import type { DfuWebUsbSession as GeneratedSession } from "./generated/dfu_webusb.js";

export class DfuSession {
  #inner: GeneratedSession | null;

  /** @internal — use `connect()` to obtain a session. */
  constructor(inner: GeneratedSession) {
    this.#inner = inner;
  }

  async download(firmware: Uint8Array): Promise<void> {
    if (!this.#inner) {
      throw new Error("DfuSession has already been disposed");
    }
    await this.#inner.download(firmware);
  }

  dispose(): void {
    if (this.#inner) {
      this.#inner.free();
      this.#inner = null;
    }
  }
}
