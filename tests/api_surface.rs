use dfu_core::functional_descriptor::FunctionalDescriptor;
use dfu_webusb::{DfuWebUsbOptions, Error};

fn dfu_1_1_descriptor() -> FunctionalDescriptor {
    FunctionalDescriptor {
        can_download: true,
        can_upload: false,
        manifestation_tolerant: false,
        will_detach: false,
        detach_timeout: 255,
        transfer_size: 1024,
        dfu_version: (0x01, 0x10),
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
        dfu_version: (0x01, 0x1a),
    }
}

#[test]
fn options_new_preserves_interface_number() {
    let opts = DfuWebUsbOptions::new(7, 0, dfu_1_1_descriptor());
    assert_eq!(opts.interface_number, 7);
}

#[test]
fn options_new_preserves_alternate_setting() {
    let opts = DfuWebUsbOptions::new(0, 3, dfu_1_1_descriptor());
    assert_eq!(opts.alternate_setting, 3);
}

#[test]
fn options_new_preserves_descriptor_fields() {
    let desc = FunctionalDescriptor {
        can_download: true,
        can_upload: true,
        manifestation_tolerant: true,
        will_detach: false,
        detach_timeout: 500,
        transfer_size: 4096,
        dfu_version: (0x01, 0x1a),
    };
    let opts = DfuWebUsbOptions::new(2, 1, desc);

    assert!(opts.descriptor.can_download);
    assert!(opts.descriptor.can_upload);
    assert!(opts.descriptor.manifestation_tolerant);
    assert!(!opts.descriptor.will_detach);
    assert_eq!(opts.descriptor.detach_timeout, 500);
    assert_eq!(opts.descriptor.transfer_size, 4096);
    assert_eq!(opts.descriptor.dfu_version, (0x01, 0x1a));
}

#[test]
fn options_new_boundary_values() {
    let opts = DfuWebUsbOptions::new(255, 255, dfu_1_1_descriptor());
    assert_eq!(opts.interface_number, 255);
    assert_eq!(opts.alternate_setting, 255);
}

#[test]
fn options_new_zero_values() {
    let opts = DfuWebUsbOptions::new(0, 0, dfu_1_1_descriptor());
    assert_eq!(opts.interface_number, 0);
    assert_eq!(opts.alternate_setting, 0);
}

#[test]
fn options_new_dfuse_descriptor_preserved() {
    let desc = dfuse_descriptor();
    let opts = DfuWebUsbOptions::new(0, 0, desc);
    assert_eq!(opts.descriptor.dfu_version, (0x01, 0x1a));
    assert!(opts.descriptor.can_upload);
    assert!(opts.descriptor.manifestation_tolerant);
    assert!(opts.descriptor.will_detach);
}

#[test]
fn options_stm32_dfuse_uses_stm32_transfer_defaults() {
    let opts = DfuWebUsbOptions::stm32_dfuse(0, 0);

    assert_eq!(opts.interface_number, 0);
    assert_eq!(opts.alternate_setting, 0);
    assert_eq!(opts.descriptor.transfer_size, 2048);
    assert_eq!(opts.descriptor.detach_timeout, 5000);
    assert!(opts.descriptor.can_download);
}

#[test]
fn error_from_io_error_not_found() {
    let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "device gone");
    let err: Error = io_err.into();
    let msg = err.to_string();
    assert!(msg.contains("device gone"), "unexpected message: {msg}");
}

#[test]
fn error_from_io_error_permission_denied() {
    let io_err = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "access denied");
    let err: Error = io_err.into();
    let msg = err.to_string();
    assert!(msg.contains("access denied"), "unexpected message: {msg}");
}

#[test]
fn error_from_io_error_preserves_kind_through_debug() {
    let io_err = std::io::Error::new(std::io::ErrorKind::TimedOut, "timeout");
    let err: Error = io_err.into();
    let debug = format!("{err:?}");
    assert!(debug.contains("Io"), "unexpected debug: {debug}");
}

#[test]
fn error_from_dfu_core_unknown_protocol() {
    let core_err = dfu_core::Error::UnknownProtocol;
    let err: Error = core_err.into();
    let msg = err.to_string();
    assert!(!msg.is_empty(), "error message should not be empty");
}

#[test]
fn error_from_dfu_core_preserves_variant_through_debug() {
    let core_err = dfu_core::Error::UnknownProtocol;
    let err: Error = core_err.into();
    let debug = format!("{err:?}");
    assert!(debug.contains("Dfu"), "unexpected debug: {debug}");
}

#[test]
fn error_from_functional_descriptor_error() {
    // Descriptor type 0x21 (DFU) with length byte 0x05 but only 5 bytes total → too short.
    let short_bytes: [u8; 5] = [0x05, 0x21, 0x00, 0x00, 0x00];
    let result = FunctionalDescriptor::from_bytes(&short_bytes);
    if let Some(Err(fd_err)) = result {
        let err: Error = fd_err.into();
        let debug = format!("{err:?}");
        assert!(
            debug.contains("FunctionalDescriptor"),
            "unexpected debug: {debug}"
        );
    } else {
        panic!("expected Some(Err(..)) from short descriptor bytes");
    }
}

#[test]
fn error_display_io_message_passthrough() {
    let io_err = std::io::Error::other("no active USB configuration");
    let err: Error = io_err.into();
    assert!(err.to_string().contains("no active USB configuration"));
}

#[test]
fn error_is_send_and_sync() {
    fn assert_send<T: Send>() {}
    fn assert_sync<T: Sync>() {}
    assert_send::<Error>();
    assert_sync::<Error>();
}

#[test]
fn error_implements_std_error() {
    fn assert_std_error<T: std::error::Error>() {}
    assert_std_error::<Error>();
}

#[test]
fn options_const_constructible() {
    const OPTS: DfuWebUsbOptions = DfuWebUsbOptions::new(
        0,
        0,
        FunctionalDescriptor {
            can_download: true,
            can_upload: false,
            manifestation_tolerant: false,
            will_detach: false,
            detach_timeout: 255,
            transfer_size: 1024,
            dfu_version: (0x01, 0x10),
        },
    );
    assert_eq!(OPTS.interface_number, 0);
    assert_eq!(OPTS.alternate_setting, 0);
    assert_eq!(OPTS.descriptor.transfer_size, 1024);
}

#[test]
fn dfu_async_type_alias_exists() {
    fn _accepts_dfu_async(_dfu: dfu_webusb::DfuASync) {}
}

fn _rust_api_exposes_webusb_device_types(
    _usb: dfu_webusb::Usb,
    device: dfu_webusb::UsbDevice,
    _open_device: dfu_webusb::OpenUsbDevice,
    _filter: dfu_webusb::UsbDeviceFilter,
) {
    let options = DfuWebUsbOptions::new(0, 0, dfu_1_1_descriptor());
    std::mem::drop(dfu_webusb::DfuWebUsb::from_usb_device(device, options));
}

#[test]
fn error_conversions_are_distinct() {
    let io_err: Error = std::io::Error::other("io").into();
    let core_err: Error = dfu_core::Error::UnknownProtocol.into();

    let io_debug = format!("{io_err:?}");
    let core_debug = format!("{core_err:?}");

    assert!(io_debug.contains("Io"));
    assert!(core_debug.contains("Dfu"));
    assert_ne!(io_debug, core_debug);
}
