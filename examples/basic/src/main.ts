import "./styles.css";
import init, {
  connectUsbDevice,
  isStm32DfuDevice,
  stm32DfuDeviceFilter,
  stm32DfuseConnectOptions,
} from "@averyanalex/dfu-webusb";

const app = document.getElementById("app")!;
const status = document.querySelector<HTMLParagraphElement>(
  '[data-testid="status"]',
)!;
const connectBtn = document.querySelector<HTMLButtonElement>(
  '[data-testid="connect-button"]',
)!;

function isWebUsbSupported(): boolean {
  return (
    typeof navigator !== "undefined" &&
    navigator.usb !== undefined &&
    navigator.usb !== null
  );
}

async function bootstrap(): Promise<void> {
  try {
    await init();
  } catch (err) {
    status.textContent = `WASM init failed: ${err}`;
    return;
  }

  // Signal readiness to smoke tests
  app.setAttribute("data-testid", "app-root");
  app.dataset.ready = "";
  const readyMarker = document.createElement("span");
  readyMarker.setAttribute("data-testid", "app-ready");
  readyMarker.hidden = true;
  app.appendChild(readyMarker);

  if (!isWebUsbSupported()) {
    status.textContent = "WebUSB is not supported in this browser.";
    connectBtn.disabled = true;
    return;
  }

  status.textContent = "Ready. Put an STM32 board in DFU mode and connect it.";
  connectBtn.disabled = false;
}

connectBtn.addEventListener("click", async () => {
  connectBtn.disabled = true;
  status.textContent = "Requesting device\u2026";

  try {
    const device = await navigator.usb.requestDevice({
      filters: [stm32DfuDeviceFilter()],
    });
    if (!isStm32DfuDevice(device)) {
      throw new Error("Selected device is not the STM32 DFU bootloader (0483:df11)");
    }

    // IronWing uses these STM32 DfuSe defaults for the ROM bootloader:
    // interface 0, alternate 0, 2048-byte transfers, and an explicit 2 MiB
    // DfuSe flash layout because WebUSB often exposes only "STM32 BOOTLOADER"
    // instead of a parseable DfuSe memory-layout string.
    const options = stm32DfuseConnectOptions(0, 0);

    const session = await connectUsbDevice(device, options);

    status.textContent = "Connected to STM32 DFU bootloader. Session ready.";
    void session;
  } catch (err) {
    status.textContent = `Error: ${err instanceof Error ? err.message : err}`;
  } finally {
    connectBtn.disabled = false;
  }
});

bootstrap();
