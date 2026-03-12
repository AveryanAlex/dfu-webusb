import { connectUsbDevice } from "./generated/dfu_webusb.js";
import { init } from "./init.js";
import { DfuSession } from "./session.js";
import type { DfuConnectOptions } from "./types.js";

export async function connect(
  device: USBDevice,
  options: DfuConnectOptions,
): Promise<DfuSession> {
  await init();
  const raw = await connectUsbDevice(device, options);
  return new DfuSession(raw);
}
