import "./styles.css";
import {
  init,
  isWebUsbSupported,
  requestAndConnect,
} from "@averyanalex/dfu-webusb";

const app = document.getElementById("app")!;
const status = document.querySelector<HTMLParagraphElement>(
  '[data-testid="status"]',
)!;
const connectBtn = document.querySelector<HTMLButtonElement>(
  '[data-testid="connect-button"]',
)!;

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

  status.textContent = "Ready. Connect a DFU device to get started.";
  connectBtn.disabled = false;
}

connectBtn.addEventListener("click", async () => {
  connectBtn.disabled = true;
  status.textContent = "Requesting device\u2026";

  try {
    const session = await requestAndConnect({
      filters: [{ vendorId: 0x0483 }],
      interfaceNumber: 0,
      alternateSetting: 0,
      descriptor: {
        canDownload: true,
        canUpload: false,
        manifestationTolerant: false,
        willDetach: true,
        detachTimeout: 255,
        transferSize: 1024,
        dfuVersion: [1, 16],
      },
    });

    status.textContent = "Connected! Session ready.";
    void session;
  } catch (err) {
    status.textContent = `Error: ${err instanceof Error ? err.message : err}`;
  } finally {
    connectBtn.disabled = false;
  }
});

bootstrap();
