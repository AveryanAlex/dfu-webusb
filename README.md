# dfu-webusb

[![Crates.io](https://img.shields.io/crates/v/dfu-webusb)](https://crates.io/crates/dfu-webusb)
[![docs.rs](https://img.shields.io/docsrs/dfu-webusb)](https://docs.rs/dfu-webusb)
[![CI](https://github.com/AveryanAlex/dfu-webusb/actions/workflows/ci.yml/badge.svg)](https://github.com/AveryanAlex/dfu-webusb/actions/workflows/ci.yml)
[![codecov](https://codecov.io/gh/AveryanAlex/dfu-webusb/branch/main/graph/badge.svg)](https://codecov.io/gh/AveryanAlex/dfu-webusb)
[![License: MIT OR Apache-2.0](https://img.shields.io/crates/l/dfu-webusb)](https://github.com/AveryanAlex/dfu-webusb/blob/main/LICENSE-MIT)

Async WebUSB transport for [`dfu-core`](https://crates.io/crates/dfu-core), targeting `wasm32-unknown-unknown`.

## Usage

```toml
[dependencies]
dfu-webusb = "0.1"
```

This crate depends on unstable `web_sys` APIs. Add the following to your
`.cargo/config.toml`:

```toml
[build]
rustflags = ["--cfg=web_sys_unstable_apis"]
```

### Download firmware to a DFU device

Device selection and permission prompts happen through
[`webusb_web::Usb`](https://docs.rs/webusb-web) before this crate gets
involved. You also supply the DFU
[`FunctionalDescriptor`](https://docs.rs/dfu-core/0.10.0/dfu_core/functional_descriptor/struct.FunctionalDescriptor.html)
yourself, since WebUSB does not expose it reliably.

```rust,no_run
# async fn flash_firmware() -> Result<(), Box<dyn std::error::Error>> {
use dfu_core::functional_descriptor::FunctionalDescriptor;

// 1. Obtain a device (outside dfu-webusb).
let usb = webusb_web::Usb::new().expect("WebUSB not available");
let device = usb
    .request_device([webusb_web::UsbDeviceFilter::new().with_vendor_id(0x0483)])
    .await
    .expect("no device selected");
let open_device = device.open().await.expect("failed to open device");

// 2. Build the functional descriptor from your device's known parameters.
let descriptor = FunctionalDescriptor {
    can_download: true,
    can_upload: false,
    manifestation_tolerant: false,
    will_detach: true,
    detach_timeout: 255,
    transfer_size: 1024,
    dfu_version: (0x01, 0x10),
};

// 3. Configure and create the DFU backend.
let options = dfu_webusb::DfuWebUsbOptions::new(0, 0, descriptor);
let backend = dfu_webusb::DfuWebUsb::new(open_device, options)
    .await
    .expect("DFU setup failed");

// 4. Convert to a dfu-core async controller and flash.
let firmware: &[u8] = &[/* your firmware bytes */];
let mut dfu = backend.into_async_dfu();
dfu.download_from_slice(firmware).await.expect("download failed");
# Ok(())
# }
```

## Design

- **Async-only API.** The browser's WebUSB interface is inherently asynchronous. There's no sync wrapper because `wasm32-unknown-unknown` has no way to block.
- **Caller-owned permission and configuration flow.** Device selection (`request_device`), opening, and permission prompts all live outside this crate. `DfuWebUsb` accepts an already-opened `webusb_web::OpenUsbDevice`, keeping the transport layer free of UI concerns.
- **Explicit DFU descriptor input.** WebUSB does not reliably expose the DFU functional descriptor from the device's configuration. The caller must supply a `FunctionalDescriptor` directly, typically from known device documentation or a prior out-of-band read.

## TypeScript / Browser

A publish-ready browser package is available in [`packages/dfu-webusb`](packages/dfu-webusb). Its JavaScript and TypeScript declarations are generated directly by `wasm-pack`, which enables the crate's `js-api` feature for the wasm-bindgen export layer. The package includes STM32 ROM DfuSe helpers for the common `0483:df11` / `STM32 BOOTLOADER` recovery flow.

A working Vite example app lives in [`examples/basic`](examples/basic).

See the [package README](packages/dfu-webusb/README.md) for setup instructions, API reference, and build commands.

## License

MIT OR Apache-2.0
