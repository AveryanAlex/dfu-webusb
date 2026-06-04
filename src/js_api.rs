use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const TS_DESCRIPTOR: &'static str = r#"
export interface DfuDescriptor {
  canDownload: boolean;
  canUpload: boolean;
  manifestationTolerant: boolean;
  willDetach: boolean;
  detachTimeout: number;
  transferSize: number;
  dfuVersion: [number, number];
}
"#;

#[wasm_bindgen(typescript_custom_section)]
const TS_CONNECT_OPTIONS: &'static str = r#"
export type DfuConnectOptions = {
  interfaceNumber: number;
  alternateSetting: number;
  descriptor: DfuDescriptor;
  protocol?: { kind: "interface-string" } | { kind: "stm32-dfuse" };
} | {
  interfaceNumber: number;
  alternateSetting: number;
  descriptor?: DfuDescriptor;
  protocol: { kind: "stm32-dfuse" };
};

export function stm32DfuVendorId(): number;
export function stm32DfuProductId(): number;
export function stm32DfuDeviceFilter(): USBDeviceFilter;
export function isStm32DfuDevice(device: USBDevice): boolean;
export function stm32DfuseDescriptor(): DfuDescriptor;
export function stm32DfuseConnectOptions(interfaceNumber: number, alternateSetting: number): DfuConnectOptions;
export function connectUsbDevice(device: USBDevice, options: DfuConnectOptions): Promise<DfuWebUsbSession>;
export function connectStm32DfuseDevice(device: USBDevice, interfaceNumber: number, alternateSetting: number): Promise<DfuWebUsbSession>;
"#;

fn to_js_err(e: impl core::fmt::Display) -> JsValue {
    js_sys::Error::new(&e.to_string()).into()
}

fn get_f64(obj: &JsValue, key: &str) -> Result<f64, JsValue> {
    let val = js_sys::Reflect::get(obj, &JsValue::from_str(key))
        .map_err(|_| to_js_err(format!("failed to read field '{key}'")))?;
    val.as_f64()
        .ok_or_else(|| to_js_err(format!("field '{key}' must be a number")))
}

fn get_bool(obj: &JsValue, key: &str) -> Result<bool, JsValue> {
    let val = js_sys::Reflect::get(obj, &JsValue::from_str(key))
        .map_err(|_| to_js_err(format!("failed to read field '{key}'")))?;
    val.as_bool()
        .ok_or_else(|| to_js_err(format!("field '{key}' must be a boolean")))
}

fn get_string(obj: &JsValue, key: &str) -> Result<String, JsValue> {
    let val = js_sys::Reflect::get(obj, &JsValue::from_str(key))
        .map_err(|_| to_js_err(format!("failed to read field '{key}'")))?;
    val.as_string()
        .ok_or_else(|| to_js_err(format!("field '{key}' must be a string")))
}

fn set_js_field(obj: &js_sys::Object, key: &str, value: &JsValue) {
    js_sys::Reflect::set(obj, &JsValue::from_str(key), value)
        .expect("setting a plain object field should not fail");
}

fn functional_descriptor_to_js(
    descriptor: &dfu_core::functional_descriptor::FunctionalDescriptor,
) -> JsValue {
    let obj = js_sys::Object::new();
    set_js_field(
        &obj,
        "canDownload",
        &JsValue::from_bool(descriptor.can_download),
    );
    set_js_field(
        &obj,
        "canUpload",
        &JsValue::from_bool(descriptor.can_upload),
    );
    set_js_field(
        &obj,
        "manifestationTolerant",
        &JsValue::from_bool(descriptor.manifestation_tolerant),
    );
    set_js_field(
        &obj,
        "willDetach",
        &JsValue::from_bool(descriptor.will_detach),
    );
    set_js_field(
        &obj,
        "detachTimeout",
        &JsValue::from_f64(descriptor.detach_timeout.into()),
    );
    set_js_field(
        &obj,
        "transferSize",
        &JsValue::from_f64(descriptor.transfer_size.into()),
    );

    let version = js_sys::Array::new();
    version.push(&JsValue::from_f64(descriptor.dfu_version.0.into()));
    version.push(&JsValue::from_f64(descriptor.dfu_version.1.into()));
    set_js_field(&obj, "dfuVersion", &version.into());

    obj.into()
}

fn stm32_dfuse_protocol_to_js() -> JsValue {
    let obj = js_sys::Object::new();
    set_js_field(&obj, "kind", &JsValue::from_str("stm32-dfuse"));
    obj.into()
}

fn parse_descriptor(
    desc_val: &JsValue,
) -> Result<dfu_core::functional_descriptor::FunctionalDescriptor, JsValue> {
    let can_download = get_bool(desc_val, "canDownload")?;
    let can_upload = get_bool(desc_val, "canUpload")?;
    let manifestation_tolerant = get_bool(desc_val, "manifestationTolerant")?;
    let will_detach = get_bool(desc_val, "willDetach")?;
    let detach_timeout = get_f64(desc_val, "detachTimeout")? as u16;
    let transfer_size = get_f64(desc_val, "transferSize")? as u16;

    let dfu_version_val = js_sys::Reflect::get(desc_val, &JsValue::from_str("dfuVersion"))
        .map_err(|_| to_js_err("failed to read field 'dfuVersion'"))?;
    let dfu_version_arr: &js_sys::Array = dfu_version_val
        .dyn_ref::<js_sys::Array>()
        .ok_or_else(|| to_js_err("field 'dfuVersion' must be an array"))?;
    if dfu_version_arr.length() != 2 {
        return Err(to_js_err("field 'dfuVersion' must have exactly 2 elements"));
    }
    let dfu_major = dfu_version_arr
        .get(0)
        .as_f64()
        .ok_or_else(|| to_js_err("dfuVersion[0] must be a number"))? as u8;
    let dfu_minor = dfu_version_arr
        .get(1)
        .as_f64()
        .ok_or_else(|| to_js_err("dfuVersion[1] must be a number"))? as u8;

    Ok(dfu_core::functional_descriptor::FunctionalDescriptor {
        can_download,
        can_upload,
        manifestation_tolerant,
        will_detach,
        detach_timeout,
        transfer_size,
        dfu_version: (dfu_major, dfu_minor),
    })
}

fn parse_options(options_value: &JsValue) -> Result<crate::DfuWebUsbOptions, JsValue> {
    let interface_number = get_f64(options_value, "interfaceNumber")? as u8;
    let alternate_setting = get_f64(options_value, "alternateSetting")? as u8;

    let protocol = js_sys::Reflect::get(options_value, &JsValue::from_str("protocol"))
        .map_err(|_| to_js_err("failed to read field 'protocol'"))?;
    let protocol_kind = if protocol.is_undefined() || protocol.is_null() {
        None
    } else {
        Some(get_string(&protocol, "kind")?)
    };

    let desc_val = js_sys::Reflect::get(options_value, &JsValue::from_str("descriptor"))
        .map_err(|_| to_js_err("failed to read field 'descriptor'"))?;
    let descriptor = if desc_val.is_undefined() || desc_val.is_null() {
        if protocol_kind.as_deref() == Some("stm32-dfuse") {
            crate::stm32_dfuse_functional_descriptor()
        } else {
            return Err(to_js_err(
                "field 'descriptor' is required unless protocol.kind is 'stm32-dfuse'",
            ));
        }
    } else {
        parse_descriptor(&desc_val)?
    };

    let mut options = crate::DfuWebUsbOptions::new(interface_number, alternate_setting, descriptor);

    match protocol_kind.as_deref() {
        None | Some("interface-string") => {}
        Some("stm32-dfuse") => options = options.with_stm32_dfuse_protocol(),
        Some(other) => return Err(to_js_err(format!("unsupported protocol kind '{other}'"))),
    }

    Ok(options)
}

#[wasm_bindgen(js_name = stm32DfuVendorId)]
pub fn stm32_dfu_vendor_id() -> u16 {
    crate::STM32_DFU_VENDOR_ID
}

#[wasm_bindgen(js_name = stm32DfuProductId)]
pub fn stm32_dfu_product_id() -> u16 {
    crate::STM32_DFU_PRODUCT_ID
}

#[wasm_bindgen(js_name = stm32DfuDeviceFilter)]
pub fn stm32_dfu_device_filter() -> JsValue {
    let filter = js_sys::Object::new();
    set_js_field(
        &filter,
        "vendorId",
        &JsValue::from_f64(crate::STM32_DFU_VENDOR_ID.into()),
    );
    set_js_field(
        &filter,
        "productId",
        &JsValue::from_f64(crate::STM32_DFU_PRODUCT_ID.into()),
    );
    filter.into()
}

#[wasm_bindgen(js_name = isStm32DfuDevice)]
pub fn is_stm32_dfu_device(device: &web_sys::UsbDevice) -> bool {
    device.vendor_id() == crate::STM32_DFU_VENDOR_ID
        && device.product_id() == crate::STM32_DFU_PRODUCT_ID
}

#[wasm_bindgen(js_name = stm32DfuseDescriptor)]
pub fn stm32_dfuse_descriptor() -> JsValue {
    functional_descriptor_to_js(&crate::stm32_dfuse_functional_descriptor())
}

#[wasm_bindgen(js_name = stm32DfuseConnectOptions)]
pub fn stm32_dfuse_connect_options(interface_number: u8, alternate_setting: u8) -> JsValue {
    let options = js_sys::Object::new();
    set_js_field(
        &options,
        "interfaceNumber",
        &JsValue::from_f64(interface_number.into()),
    );
    set_js_field(
        &options,
        "alternateSetting",
        &JsValue::from_f64(alternate_setting.into()),
    );
    set_js_field(&options, "descriptor", &stm32_dfuse_descriptor());
    set_js_field(&options, "protocol", &stm32_dfuse_protocol_to_js());
    options.into()
}

#[wasm_bindgen]
pub struct DfuWebUsbSession {
    inner: Option<crate::DfuASync>,
}

#[wasm_bindgen]
impl DfuWebUsbSession {
    pub async fn download(&mut self, firmware: Vec<u8>) -> Result<(), JsValue> {
        let dfu = self
            .inner
            .take()
            .ok_or_else(|| to_js_err("session has already been consumed"))?;
        self.inner = dfu
            .download_from_slice(&firmware)
            .await
            .map_err(to_js_err)?;
        Ok(())
    }
}

#[wasm_bindgen(js_name = connectUsbDevice)]
pub async fn connect_usb_device(
    device: web_sys::UsbDevice,
    options: JsValue,
) -> Result<DfuWebUsbSession, JsValue> {
    connect_usb_device_with_options(device, parse_options(&options)?).await
}

#[wasm_bindgen(js_name = connectStm32DfuseDevice)]
pub async fn connect_stm32_dfuse_device(
    device: web_sys::UsbDevice,
    interface_number: u8,
    alternate_setting: u8,
) -> Result<DfuWebUsbSession, JsValue> {
    connect_usb_device_with_options(
        device,
        crate::DfuWebUsbOptions::stm32_dfuse(interface_number, alternate_setting),
    )
    .await
}

async fn connect_usb_device_with_options(
    device: web_sys::UsbDevice,
    options: crate::DfuWebUsbOptions,
) -> Result<DfuWebUsbSession, JsValue> {
    let wb_device: webusb_web::UsbDevice = device.into();
    let open_device = wb_device.open().await.map_err(to_js_err)?;

    let backend = crate::DfuWebUsb::new(open_device, options)
        .await
        .map_err(to_js_err)?;

    let dfu = backend.into_async_dfu();
    Ok(DfuWebUsbSession { inner: Some(dfu) })
}
