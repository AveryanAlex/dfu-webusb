# @averyanalex/dfu-webusb

TypeScript wrapper for the Rust [`dfu-webusb`](https://crates.io/crates/dfu-webusb) crate, compiled to WebAssembly via `wasm-bindgen`. Provides a typed browser API for DFU firmware downloads over WebUSB.

## Prerequisites

- [pnpm](https://pnpm.io/) (v10+)
- Rust toolchain with the `wasm32-unknown-unknown` target:
  ```sh
  rustup target add wasm32-unknown-unknown
  ```
- `wasm-bindgen-cli` pinned to **0.2.114** (must match the `wasm-bindgen` version in `Cargo.lock`):
  ```sh
  cargo install wasm-bindgen-cli --version 0.2.114 --locked
  ```

## Building from source

From the repository root:

```sh
pnpm install --frozen-lockfile
pnpm build
```

This runs the full pipeline: Rust compilation to wasm, `wasm-bindgen --target web` code generation, TypeScript compilation, and asset copying.

To build only this package:

```sh
pnpm --filter @averyanalex/dfu-webusb build
```

## API

The package exports two layers: a core wrapper and convenience helpers.

### WASM initialization

You **must** call and await `init()` before using any other function. Both `connect()` and `requestAndConnect()` call `init()` internally, so explicit initialization is only needed if you want to control timing (e.g., during app startup).

```typescript
import { init } from "@averyanalex/dfu-webusb";

await init();
```

Pass a custom URL or `Response` to override where the `.wasm` binary is loaded from:

```typescript
await init(new URL("./dfu_webusb_bg.wasm", import.meta.url));
```

### Core: `connect`

Accepts an already-selected `USBDevice` and connection options. Returns a `DfuSession`.

```typescript
import { connect } from "@averyanalex/dfu-webusb";
import type { DfuConnectOptions } from "@averyanalex/dfu-webusb";

const options: DfuConnectOptions = {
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
};

const session = await connect(device, options);
```

### Convenience: `requestAndConnect`

Combines device selection, WASM initialization, and connection into a single call. Triggers the browser's USB permission prompt.

```typescript
import { requestAndConnect } from "@averyanalex/dfu-webusb";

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
```

### `DfuSession`

The session object returned by `connect` or `requestAndConnect`.

```typescript
// Download firmware to the device
await session.download(new Uint8Array(firmwareBuffer));

// Release the underlying WASM resources when done
session.dispose();
```

Call `dispose()` when you're finished with the session. After disposal, calling `download()` throws.

### Helpers

```typescript
import { isWebUsbSupported, requestDevice } from "@averyanalex/dfu-webusb";

// Check browser support before showing UI
if (isWebUsbSupported()) {
  const device = await requestDevice([{ vendorId: 0x0483 }]);
  // ...
}
```

### Exported symbols

| Export | Kind | Description |
|---|---|---|
| `init` | function | Initialize the WASM module |
| `connect` | function | Connect to an already-selected `USBDevice` |
| `requestAndConnect` | function | Prompt, init, and connect in one call |
| `requestDevice` | function | Thin wrapper around `navigator.usb.requestDevice` |
| `isWebUsbSupported` | function | Returns `true` if WebUSB is available |
| `DfuSession` | class | Firmware download session |
| `DfuDescriptor` | type | DFU functional descriptor fields |
| `DfuConnectOptions` | type | Options for `connect()` |
| `RequestAndConnectOptions` | type | Options for `requestAndConnect()` |

## Example app

A working Vite app lives in [`examples/basic`](../../examples/basic). It demonstrates the `init()` + `requestAndConnect()` flow with a connect button and status display.

To run it locally:

```sh
pnpm build
pnpm --filter @averyanalex/dfu-webusb-example dev
```

Then open `http://localhost:5173` in a Chromium-based browser (WebUSB requires Chromium).

## Testing

### Smoke tests

The repository includes Playwright smoke tests that verify the example app boots and the WASM module initializes without errors. These tests run in headless Chromium.

```sh
pnpm build
pnpm smoke:test
```

**Important**: The smoke tests validate application startup only. They do not perform actual DFU firmware transfers and do not interact with real USB hardware. Full device-level DFU testing requires physical hardware and is not covered by the automated test suite.

### Rust tests

The underlying Rust crate has its own test suite:

```sh
cargo test
```

## Packaging

The package is structured for npm publishing but publish automation is not included. To produce a tarball:

```sh
pnpm --filter @averyanalex/dfu-webusb pack
```

The tarball contains `dist/` (compiled JS, TypeScript declarations, WASM binary) and this README.

## License

MIT OR Apache-2.0
