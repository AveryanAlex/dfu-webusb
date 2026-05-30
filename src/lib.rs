#![doc = include_str!("../README.md")]

#[cfg(target_arch = "wasm32")]
mod js_api;

/// Async DFU type alias for the WebUSB backend.
pub type DfuASync = dfu_core::asynchronous::DfuAsync<DfuWebUsb, Error>;

const STM32_DFUSE_FLASH_BASE: u32 = 0x0800_0000;
const STM32_DFUSE_ERASE_GRANULARITY: u32 = 16 * 1024;
const STM32_DFUSE_FLASH_SIZE_2MB: u32 = 2 * 1024 * 1024;
const STM32_DFUSE_TRANSFER_SIZE: u16 = 2048;

/// How [`DfuWebUsb`] should derive the DFU protocol descriptor.
pub enum DfuWebUsbProtocol {
    /// Parse the active alternate interface string exposed by WebUSB.
    ///
    /// This is suitable for standards-compliant DfuSe devices that expose a
    /// memory-layout string such as `@Internal Flash/0x08000000/...`.
    InterfaceString,
    /// Use an explicit protocol descriptor supplied by the caller.
    ///
    /// This is useful for browser/device combinations that expose a generic
    /// interface string such as `STM32 BOOTLOADER` instead of the DfuSe memory
    /// layout expected by `dfu-core`'s parser.
    Explicit(dfu_core::DfuProtocol<dfu_core::memory_layout::MemoryLayout>),
}

impl DfuWebUsbProtocol {
    fn resolve(
        self,
        interface_name: Option<&str>,
        descriptor: &dfu_core::functional_descriptor::FunctionalDescriptor,
    ) -> Result<dfu_core::DfuProtocol<dfu_core::memory_layout::MemoryLayout>, Error> {
        match self {
            Self::InterfaceString => build_protocol(interface_name, descriptor),
            Self::Explicit(protocol) => Ok(protocol),
        }
    }
}

/// Options for constructing a [`DfuWebUsb`] backend.
pub struct DfuWebUsbOptions {
    /// USB interface number to use for DFU operations.
    pub interface_number: u8,
    /// Alternate setting within the DFU interface.
    pub alternate_setting: u8,
    /// DFU functional descriptor provided by the caller.
    pub descriptor: dfu_core::functional_descriptor::FunctionalDescriptor,
    protocol: DfuWebUsbProtocol,
}

impl DfuWebUsbOptions {
    /// Creates a new set of DFU options.
    pub const fn new(
        interface_number: u8,
        alternate_setting: u8,
        descriptor: dfu_core::functional_descriptor::FunctionalDescriptor,
    ) -> Self {
        Self {
            interface_number,
            alternate_setting,
            descriptor,
            protocol: DfuWebUsbProtocol::InterfaceString,
        }
    }

    /// Uses an explicit DFU protocol descriptor instead of parsing the WebUSB
    /// alternate-interface string.
    pub fn with_protocol(
        mut self,
        protocol: dfu_core::DfuProtocol<dfu_core::memory_layout::MemoryLayout>,
    ) -> Self {
        self.protocol = DfuWebUsbProtocol::Explicit(protocol);
        self
    }

    /// Uses the built-in STM32 DfuSe memory layout.
    pub fn with_stm32_dfuse_protocol(self) -> Self {
        self.with_protocol(stm32_dfuse_protocol())
    }

    /// Creates options for STM32 ROM bootloader DfuSe flashing.
    ///
    /// STM32 WebUSB devices commonly expose the interface name as
    /// `STM32 BOOTLOADER` instead of a DfuSe memory-layout string. These
    /// options therefore use an explicit 2 MiB STM32 flash layout rather than
    /// relying on interface-string parsing.
    pub fn stm32_dfuse(interface_number: u8, alternate_setting: u8) -> Self {
        Self::new(
            interface_number,
            alternate_setting,
            stm32_dfuse_functional_descriptor(),
        )
        .with_stm32_dfuse_protocol()
    }
}

/// WebUSB DFU backend for use with [`dfu_core::asynchronous::DfuAsync`].
pub struct DfuWebUsb {
    device: webusb_web::OpenUsbDevice,
    interface_number: u8,
    #[allow(dead_code)]
    alternate_setting: u8,
    descriptor: dfu_core::functional_descriptor::FunctionalDescriptor,
    protocol: dfu_core::DfuProtocol<dfu_core::memory_layout::MemoryLayout>,
}

impl DfuWebUsb {
    /// Constructs a new WebUSB DFU backend from an already-opened device.
    ///
    /// Claims the requested interface, selects the alternate setting, inspects
    /// the active USB configuration to resolve the interface name, and builds
    /// the DFU protocol descriptor.
    ///
    /// The caller is responsible for opening the device and supplying the
    /// correct [`DfuWebUsbOptions`] (including the functional descriptor).
    pub async fn new(
        device: webusb_web::OpenUsbDevice,
        options: DfuWebUsbOptions,
    ) -> Result<Self, Error> {
        device.claim_interface(options.interface_number).await?;
        device
            .select_alternate_interface(options.interface_number, options.alternate_setting)
            .await?;

        let interface_name = resolve_alternate_interface_name(
            device.device(),
            options.interface_number,
            options.alternate_setting,
        )?;
        let protocol = options
            .protocol
            .resolve(interface_name.as_deref(), &options.descriptor)?;

        Ok(Self {
            device,
            interface_number: options.interface_number,
            alternate_setting: options.alternate_setting,
            descriptor: options.descriptor,
            protocol,
        })
    }

    /// Converts this backend into an async DFU controller.
    pub fn into_async_dfu(self) -> DfuASync {
        dfu_core::asynchronous::DfuAsync::new(self)
    }

    /// Opens a browser [`web_sys::UsbDevice`] and constructs the WebUSB DFU
    /// backend.
    #[cfg(target_arch = "wasm32")]
    pub async fn from_web_sys_device(
        device: web_sys::UsbDevice,
        options: DfuWebUsbOptions,
    ) -> Result<Self, Error> {
        let device: webusb_web::UsbDevice = device.into();
        let open_device = device.open().await?;
        Self::new(open_device, options).await
    }
}

/// Returns the explicit STM32 DfuSe protocol used by STM32 ROM bootloaders.
pub fn stm32_dfuse_protocol() -> dfu_core::DfuProtocol<dfu_core::memory_layout::MemoryLayout> {
    dfuse_protocol(
        STM32_DFUSE_FLASH_BASE,
        STM32_DFUSE_FLASH_SIZE_2MB,
        STM32_DFUSE_ERASE_GRANULARITY,
    )
}

/// Builds an explicit DfuSe protocol from flash geometry.
pub fn dfuse_protocol(
    address: u32,
    flash_size: u32,
    erase_granularity: u32,
) -> dfu_core::DfuProtocol<dfu_core::memory_layout::MemoryLayout> {
    let page_count = (flash_size / erase_granularity) as usize;
    let pages: Vec<dfu_core::memory_layout::MemoryPage> =
        (0..page_count).map(|_| erase_granularity).collect();

    dfu_core::DfuProtocol::Dfuse {
        address,
        memory_layout: dfu_core::memory_layout::MemoryLayout::from(pages),
    }
}

/// Functional descriptor used by STM32 ROM bootloader DfuSe flashing.
pub const fn stm32_dfuse_functional_descriptor()
-> dfu_core::functional_descriptor::FunctionalDescriptor {
    dfu_core::functional_descriptor::FunctionalDescriptor {
        can_download: true,
        can_upload: false,
        manifestation_tolerant: false,
        will_detach: true,
        detach_timeout: 5000,
        transfer_size: STM32_DFUSE_TRANSFER_SIZE,
        // The explicit protocol above provides the DfuSe memory layout. Keep
        // descriptor version at DFU 1.1 so callers never need a parseable DfuSe
        // interface string for protocol construction.
        dfu_version: (0x01, 0x01),
    }
}

/// Wrapper that asserts a future is `Send`.
///
/// On `wasm32-unknown-unknown` there is only a single thread, so all futures
/// are trivially safe to mark `Send`. The upstream `DfuAsyncIo` trait requires
/// `+ Send` on every returned future, but the JS-backed futures from
/// `webusb-web` are `!Send` because they contain `Rc`-based internals.
///
/// # Safety
///
/// The caller must ensure this is only used on single-threaded wasm targets.
struct AssertSend<F>(F);

// SAFETY: wasm32-unknown-unknown is single-threaded; the wrapped future will
// never be sent to another thread.
unsafe impl<F> Send for AssertSend<F> {}

impl<F> AssertSend<F> {
    /// # Safety
    ///
    /// Must only be used on single-threaded targets (wasm32-unknown-unknown).
    unsafe fn new(f: F) -> Self {
        Self(f)
    }
}

impl<F: core::future::Future> core::future::Future for AssertSend<F> {
    type Output = F::Output;

    fn poll(
        self: core::pin::Pin<&mut Self>,
        cx: &mut core::task::Context<'_>,
    ) -> core::task::Poll<Self::Output> {
        // SAFETY: pinning is structural — if `self` is pinned, so is `self.0`.
        let inner = unsafe { self.map_unchecked_mut(|s| &mut s.0) };
        inner.poll(cx)
    }
}

impl dfu_core::asynchronous::DfuAsyncIo for DfuWebUsb {
    type Read = usize;
    type Write = usize;
    type Reset = ();
    type Error = Error;
    type MemoryLayout = dfu_core::memory_layout::MemoryLayout;

    fn read_control(
        &self,
        request_type: u8,
        request: u8,
        value: u16,
        buffer: &mut [u8],
    ) -> impl core::future::Future<Output = Result<usize, Error>> + Send {
        let req = build_control_request(request_type, request, value, self.interface_number);
        let len = buffer.len();
        let device = &self.device;
        // SAFETY: wasm32-unknown-unknown is single-threaded; the `!Send` JS
        // futures will never actually cross a thread boundary.
        unsafe {
            AssertSend::new(async move {
                let data = device.control_transfer_in(&req, len as u16).await?;
                let data = data.to_vec();
                let copy_len = len.min(data.len());
                buffer[..copy_len].copy_from_slice(&data[..copy_len]);
                Ok(copy_len)
            })
        }
    }

    fn write_control(
        &self,
        request_type: u8,
        request: u8,
        value: u16,
        buffer: &[u8],
    ) -> impl core::future::Future<Output = Result<usize, Error>> + Send {
        let req = build_control_request(request_type, request, value, self.interface_number);
        let device = &self.device;
        // SAFETY: wasm32-unknown-unknown is single-threaded.
        unsafe {
            AssertSend::new(async move {
                let n = device.control_transfer_out(&req, buffer).await?;
                Ok(n as usize)
            })
        }
    }

    fn usb_reset(self) -> impl core::future::Future<Output = Result<(), Error>> + Send {
        let device = self.device;
        // SAFETY: wasm32-unknown-unknown is single-threaded.
        unsafe {
            AssertSend::new(async move {
                device.reset().await?;
                Ok(())
            })
        }
    }

    fn sleep(
        &self,
        duration: std::time::Duration,
    ) -> impl core::future::Future<Output = ()> + Send {
        // SAFETY: wasm32-unknown-unknown is single-threaded.
        unsafe { AssertSend::new(wasm_sleep(duration)) }
    }

    fn protocol(&self) -> &dfu_core::DfuProtocol<Self::MemoryLayout> {
        &self.protocol
    }

    fn functional_descriptor(&self) -> &dfu_core::functional_descriptor::FunctionalDescriptor {
        &self.descriptor
    }
}

/// Errors that can occur during WebUSB DFU operations.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Dfu(#[from] dfu_core::Error),

    #[error(transparent)]
    FunctionalDescriptor(#[from] dfu_core::functional_descriptor::Error),

    #[error(transparent)]
    Io(#[from] std::io::Error),

    #[error(transparent)]
    WebUsb(#[from] webusb_web::Error),

    #[error("no active USB configuration")]
    MissingConfiguration,

    #[error("no interface with number {0}")]
    MissingInterface(u8),

    #[error("no alternate setting {alternate_setting} on interface {interface_number}")]
    MissingAlternateSetting {
        interface_number: u8,
        alternate_setting: u8,
    },
}

/// Decodes the USB `request_type` bitfield into `webusb_web` request-type and
/// recipient enums.
///
/// Bit layout of `request_type`:
/// - Bits 6–5: request type (0 = Standard, 1 = Class, 2 = Vendor)
/// - Bits 4–0: recipient (0 = Device, 1 = Interface, 2 = Endpoint, 3 = Other)
///
/// Unknown values fall back to `Standard` / `Device` respectively.
fn split_request_type(request_type: u8) -> (webusb_web::UsbRequestType, webusb_web::UsbRecipient) {
    let usb_request_type = match request_type >> 5 & 0x03 {
        0 => webusb_web::UsbRequestType::Standard,
        1 => webusb_web::UsbRequestType::Class,
        2 => webusb_web::UsbRequestType::Vendor,
        _ => webusb_web::UsbRequestType::Standard,
    };
    let recipient = match request_type & 0x1f {
        0 => webusb_web::UsbRecipient::Device,
        1 => webusb_web::UsbRecipient::Interface,
        2 => webusb_web::UsbRecipient::Endpoint,
        3 => webusb_web::UsbRecipient::Other,
        _ => webusb_web::UsbRecipient::Device,
    };
    (usb_request_type, recipient)
}

/// Builds a [`webusb_web::UsbControlRequest`] from the raw DFU control-transfer
/// parameters and the device's interface number.
///
/// This is the single shared entry point for constructing control requests used
/// by both `read_control` and `write_control` in the `DfuAsyncIo` implementation.
fn build_control_request(
    request_type: u8,
    request: u8,
    value: u16,
    interface_number: u8,
) -> webusb_web::UsbControlRequest {
    let (rt, recipient) = split_request_type(request_type);
    webusb_web::UsbControlRequest::new(rt, recipient, request, value, interface_number as u16)
}

/// Resolves the interface name from the currently active USB configuration.
///
/// Traverses `device.configuration()` → interface lookup → alternate lookup
/// and returns the `interface_name` of the matching alternate setting.
///
/// Returns the appropriate `Error` variant when the selected topology is absent.
fn resolve_alternate_interface_name(
    device: &webusb_web::UsbDevice,
    interface_number: u8,
    alternate_setting: u8,
) -> Result<Option<String>, Error> {
    let cfg = device.configuration().ok_or(Error::MissingConfiguration)?;
    let iface = cfg
        .interfaces
        .iter()
        .find(|i| i.interface_number == interface_number)
        .ok_or(Error::MissingInterface(interface_number))?;
    let alt = iface
        .alternates
        .iter()
        .find(|a| a.alternate_setting == alternate_setting)
        .ok_or(Error::MissingAlternateSetting {
            interface_number,
            alternate_setting,
        })?;
    Ok(alt.interface_name.clone())
}

/// Sleeps for the given duration using the browser's `setTimeout`.
///
/// Detects the current global scope (`Window` or `WorkerGlobalScope`) and
/// constructs a [`js_sys::Promise`] that resolves after the specified delay.
/// The delay is clamped to [`i32::MAX`] milliseconds before passing to JS.
///
/// This helper exists solely to satisfy [`dfu_core::asynchronous::DfuAsyncIo::sleep`]
/// and must not become a public API.
async fn wasm_sleep(duration: std::time::Duration) {
    use wasm_bindgen::JsCast;

    let millis = duration.as_millis().min(i32::MAX as u128) as i32;

    let promise = js_sys::Promise::new(&mut |resolve, _reject| {
        let global = js_sys::global();

        if let Some(window) = global.dyn_ref::<web_sys::Window>() {
            window
                .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, millis)
                .expect("setTimeout failed on Window");
        } else if let Some(worker) = global.dyn_ref::<web_sys::WorkerGlobalScope>() {
            worker
                .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, millis)
                .expect("setTimeout failed on WorkerGlobalScope");
        } else {
            // Resolve immediately in unsupported environments.
            resolve.call0(&wasm_bindgen::JsValue::NULL).ok();
        }
    });

    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

/// Builds a [`dfu_core::DfuProtocol`] from an optional interface name and a
/// caller-supplied [`dfu_core::functional_descriptor::FunctionalDescriptor`].
///
/// Uses `interface_name.unwrap_or_default()` so devices without a USB interface
/// string still work for plain DFU 1.1.
fn build_protocol(
    interface_name: Option<&str>,
    descriptor: &dfu_core::functional_descriptor::FunctionalDescriptor,
) -> Result<dfu_core::DfuProtocol<dfu_core::memory_layout::MemoryLayout>, Error> {
    let name = interface_name.unwrap_or_default();
    let protocol = dfu_core::DfuProtocol::new(name, descriptor.dfu_version)?;
    Ok(protocol)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dfu_core::functional_descriptor::FunctionalDescriptor;

    fn dfu_1_1_descriptor() -> FunctionalDescriptor {
        FunctionalDescriptor {
            can_download: true,
            can_upload: false,
            manifestation_tolerant: false,
            will_detach: false,
            detach_timeout: 255,
            transfer_size: 1024,
            dfu_version: (0x1, 0x10),
        }
    }

    fn dfuse_descriptor() -> FunctionalDescriptor {
        FunctionalDescriptor {
            can_download: true,
            can_upload: true,
            manifestation_tolerant: true,
            will_detach: true,
            detach_timeout: 255,
            transfer_size: 2048,
            dfu_version: (0x1, 0x1a),
        }
    }

    #[test]
    fn protocol_helper_dfu_1_1_with_none_interface_name() {
        // Plain DFU 1.1 devices may not provide an interface string.
        // unwrap_or_default() yields "" which DfuProtocol::new ignores for (0x1, 0x10).
        let desc = dfu_1_1_descriptor();
        let result = build_protocol(None, &desc);
        assert!(
            result.is_ok(),
            "DFU 1.1 with None interface name should succeed"
        );
        assert!(
            matches!(result.unwrap(), dfu_core::DfuProtocol::Dfu),
            "DFU 1.1 should produce DfuProtocol::Dfu"
        );
    }

    #[test]
    fn protocol_helper_dfu_1_1_with_empty_interface_name() {
        // Explicit empty string should also work for DFU 1.1.
        let desc = dfu_1_1_descriptor();
        let result = build_protocol(Some(""), &desc);
        assert!(result.is_ok());
        assert!(matches!(result.unwrap(), dfu_core::DfuProtocol::Dfu));
    }

    #[test]
    fn protocol_helper_dfu_1_1_with_some_interface_name() {
        // DFU 1.1 ignores the interface string entirely.
        let desc = dfu_1_1_descriptor();
        let result = build_protocol(Some("@Internal Flash"), &desc);
        assert!(result.is_ok());
        assert!(matches!(result.unwrap(), dfu_core::DfuProtocol::Dfu));
    }

    #[test]
    fn protocol_helper_dfuse_with_valid_interface_string() {
        let desc = dfuse_descriptor();
        let result = build_protocol(Some("@Internal Flash/0x08000000/16*4Kg,8*8Kg"), &desc);
        assert!(
            result.is_ok(),
            "DfuSe with valid interface string should succeed"
        );
        assert!(
            matches!(
                result.as_ref().unwrap(),
                dfu_core::DfuProtocol::Dfuse { .. }
            ),
            "DfuSe should produce DfuProtocol::Dfuse"
        );
    }

    #[test]
    fn protocol_helper_dfuse_with_bootloader_interface_name_fails_when_parsed() {
        let desc = dfuse_descriptor();
        let result = build_protocol(Some("STM32 BOOTLOADER"), &desc);
        assert!(
            result.is_err(),
            "generic STM32 bootloader names are not DfuSe memory-layout strings"
        );
    }

    #[test]
    fn stm32_dfuse_options_use_explicit_protocol_for_bootloader_interface_name() {
        let opts = DfuWebUsbOptions::stm32_dfuse(0, 0);
        let DfuWebUsbOptions {
            descriptor,
            protocol,
            ..
        } = opts;
        let result = protocol.resolve(Some("STM32 BOOTLOADER"), &descriptor);

        assert!(
            matches!(
                result,
                Ok(dfu_core::DfuProtocol::Dfuse {
                    address: 0x0800_0000,
                    ..
                })
            ),
            "explicit STM32 DfuSe protocol should not parse the WebUSB interface name"
        );
    }

    #[test]
    fn protocol_helper_dfuse_with_none_interface_name_fails() {
        // DfuSe requires a valid interface string; None → "" → parse failure.
        let desc = dfuse_descriptor();
        let result = build_protocol(None, &desc);
        assert!(
            result.is_err(),
            "DfuSe with None interface name should fail"
        );
    }

    #[test]
    fn protocol_helper_dfuse_with_empty_interface_name_fails() {
        // DfuSe requires a valid interface string; "" → parse failure.
        let desc = dfuse_descriptor();
        let result = build_protocol(Some(""), &desc);
        assert!(
            result.is_err(),
            "DfuSe with empty interface name should fail"
        );
    }

    #[test]
    fn protocol_helper_unknown_version_fails() {
        let desc = FunctionalDescriptor {
            can_download: true,
            can_upload: false,
            manifestation_tolerant: false,
            will_detach: false,
            detach_timeout: 255,
            transfer_size: 1024,
            dfu_version: (0x2, 0x00),
        };
        let result = build_protocol(Some("anything"), &desc);
        assert!(result.is_err(), "Unknown DFU version should fail");
    }

    // --- split_request_type tests ---

    #[test]
    fn request_type_standard_device() {
        // bits 6-5 = 00 (Standard), bits 4-0 = 00000 (Device)
        let (rt, recip) = split_request_type(0b0000_0000);
        assert!(matches!(rt, webusb_web::UsbRequestType::Standard));
        assert!(matches!(recip, webusb_web::UsbRecipient::Device));
    }

    #[test]
    fn request_type_class_interface() {
        // bits 6-5 = 01 (Class), bits 4-0 = 00001 (Interface)
        let (rt, recip) = split_request_type(0b0010_0001);
        assert!(matches!(rt, webusb_web::UsbRequestType::Class));
        assert!(matches!(recip, webusb_web::UsbRecipient::Interface));
    }

    #[test]
    fn request_type_vendor_endpoint() {
        // bits 6-5 = 10 (Vendor), bits 4-0 = 00010 (Endpoint)
        let (rt, recip) = split_request_type(0b0100_0010);
        assert!(matches!(rt, webusb_web::UsbRequestType::Vendor));
        assert!(matches!(recip, webusb_web::UsbRecipient::Endpoint));
    }

    #[test]
    fn request_type_standard_other() {
        // bits 6-5 = 00 (Standard), bits 4-0 = 00011 (Other)
        let (rt, recip) = split_request_type(0b0000_0011);
        assert!(matches!(rt, webusb_web::UsbRequestType::Standard));
        assert!(matches!(recip, webusb_web::UsbRecipient::Other));
    }

    #[test]
    fn request_type_class_device() {
        // bits 6-5 = 01 (Class), bits 4-0 = 00000 (Device)
        let (rt, recip) = split_request_type(0b0010_0000);
        assert!(matches!(rt, webusb_web::UsbRequestType::Class));
        assert!(matches!(recip, webusb_web::UsbRecipient::Device));
    }

    #[test]
    fn request_type_vendor_interface() {
        // bits 6-5 = 10 (Vendor), bits 4-0 = 00001 (Interface)
        let (rt, recip) = split_request_type(0b0100_0001);
        assert!(matches!(rt, webusb_web::UsbRequestType::Vendor));
        assert!(matches!(recip, webusb_web::UsbRecipient::Interface));
    }

    #[test]
    fn request_type_unknown_type_falls_back_to_standard() {
        // bits 6-5 = 11 (reserved/unknown), bits 4-0 = 00001 (Interface)
        let (rt, recip) = split_request_type(0b0110_0001);
        assert!(matches!(rt, webusb_web::UsbRequestType::Standard));
        assert!(matches!(recip, webusb_web::UsbRecipient::Interface));
    }

    #[test]
    fn request_type_unknown_recipient_falls_back_to_device() {
        // bits 6-5 = 01 (Class), bits 4-0 = 11111 (reserved/unknown)
        let (rt, recip) = split_request_type(0b0011_1111);
        assert!(matches!(rt, webusb_web::UsbRequestType::Class));
        assert!(matches!(recip, webusb_web::UsbRecipient::Device));
    }

    #[test]
    fn request_type_direction_bit_ignored() {
        // bit 7 = 1 (device-to-host), bits 6-5 = 01 (Class), bits 4-0 = 00001 (Interface)
        // 0xA1 = 0b1010_0001 — standard DFU IN request
        let (rt, recip) = split_request_type(0xA1);
        assert!(matches!(rt, webusb_web::UsbRequestType::Class));
        assert!(matches!(recip, webusb_web::UsbRecipient::Interface));
    }

    #[test]
    fn request_type_dfu_out_constant() {
        // 0x21 = 0b0010_0001 — standard DFU OUT request (host-to-device, class, interface)
        let (rt, recip) = split_request_type(0x21);
        assert!(matches!(rt, webusb_web::UsbRequestType::Class));
        assert!(matches!(recip, webusb_web::UsbRecipient::Interface));
    }

    // --- build_control_request tests ---

    #[test]
    fn control_request_dfu_class_interface() {
        // DFU class request to interface 0, request=1 (DFU_DNLOAD), value=0
        let req = build_control_request(0x21, 1, 0, 0);
        assert_eq!(req.request, 1);
        assert_eq!(req.value, 0);
        assert_eq!(req.index, 0);
    }

    #[test]
    fn control_request_index_propagation() {
        // interface_number=4 should appear as index=4
        let req = build_control_request(0x21, 3, 0x0200, 4);
        assert_eq!(req.request, 3);
        assert_eq!(req.value, 0x0200);
        assert_eq!(req.index, 4);
    }

    #[test]
    fn control_request_high_interface_number() {
        // interface_number=255 should propagate as index=255
        let req = build_control_request(0x21, 5, 0, 255);
        assert_eq!(req.index, 255);
    }

    #[test]
    fn control_request_vendor_endpoint() {
        // Vendor request to endpoint, request=0x42, value=0x1234, interface=2
        let req = build_control_request(0b0100_0010, 0x42, 0x1234, 2);
        assert_eq!(req.request, 0x42);
        assert_eq!(req.value, 0x1234);
        assert_eq!(req.index, 2);
    }

    #[test]
    fn control_request_standard_device() {
        // Standard request to device, request=6 (GET_DESCRIPTOR), value=0x0100, interface=0
        let req = build_control_request(0x00, 6, 0x0100, 0);
        assert_eq!(req.request, 6);
        assert_eq!(req.value, 0x0100);
        assert_eq!(req.index, 0);
    }
}
