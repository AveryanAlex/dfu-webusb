import { connect } from "./core.js";
import { init } from "./init.js";
import type { DfuConnectOptions } from "./types.js";
import type { DfuSession } from "./session.js";

export function isWebUsbSupported(): boolean {
  return (
    typeof navigator !== "undefined" &&
    navigator.usb !== undefined &&
    navigator.usb !== null
  );
}

/**
 * @see https://developer.mozilla.org/en-US/docs/Web/API/USB/requestDevice
 */
export async function requestDevice(
  filters: USBDeviceFilter[],
): Promise<USBDevice> {
  if (!isWebUsbSupported()) {
    throw new Error("WebUSB is not supported in this browser");
  }
  return navigator.usb.requestDevice({ filters });
}

export interface RequestAndConnectOptions extends DfuConnectOptions {
  filters: USBDeviceFilter[];
}

/**
 * Prompts for a device, initializes WASM, and connects in one call.
 */
export async function requestAndConnect(
  options: RequestAndConnectOptions,
): Promise<DfuSession> {
  const { filters, ...connectOptions } = options;
  const device = await requestDevice(filters);
  await init();
  return connect(device, connectOptions);
}
