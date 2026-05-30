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
export interface DfuConnectOptions {
  interfaceNumber: number;
  alternateSetting: number;
  descriptor: DfuDescriptor;
  protocol?: { kind: "interface-string" } | { kind: "stm32-dfuse" };
}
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

fn parse_options(options_value: &JsValue) -> Result<crate::DfuWebUsbOptions, JsValue> {
    let interface_number = get_f64(options_value, "interfaceNumber")? as u8;
    let alternate_setting = get_f64(options_value, "alternateSetting")? as u8;

    let desc_val = js_sys::Reflect::get(options_value, &JsValue::from_str("descriptor"))
        .map_err(|_| to_js_err("failed to read field 'descriptor'"))?;
    if desc_val.is_undefined() || desc_val.is_null() {
        return Err(to_js_err("field 'descriptor' is required"));
    }

    let can_download = get_bool(&desc_val, "canDownload")?;
    let can_upload = get_bool(&desc_val, "canUpload")?;
    let manifestation_tolerant = get_bool(&desc_val, "manifestationTolerant")?;
    let will_detach = get_bool(&desc_val, "willDetach")?;
    let detach_timeout = get_f64(&desc_val, "detachTimeout")? as u16;
    let transfer_size = get_f64(&desc_val, "transferSize")? as u16;

    let dfu_version_val = js_sys::Reflect::get(&desc_val, &JsValue::from_str("dfuVersion"))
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

    let descriptor = dfu_core::functional_descriptor::FunctionalDescriptor {
        can_download,
        can_upload,
        manifestation_tolerant,
        will_detach,
        detach_timeout,
        transfer_size,
        dfu_version: (dfu_major, dfu_minor),
    };

    let mut options = crate::DfuWebUsbOptions::new(interface_number, alternate_setting, descriptor);

    let protocol = js_sys::Reflect::get(options_value, &JsValue::from_str("protocol"))
        .map_err(|_| to_js_err("failed to read field 'protocol'"))?;
    if !protocol.is_undefined() && !protocol.is_null() {
        match get_string(&protocol, "kind")?.as_str() {
            "interface-string" => {}
            "stm32-dfuse" => options = options.with_stm32_dfuse_protocol(),
            other => return Err(to_js_err(format!("unsupported protocol kind '{other}'"))),
        }
    }

    Ok(options)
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
    let wb_device: webusb_web::UsbDevice = device.into();
    let open_device = wb_device.open().await.map_err(to_js_err)?;

    let opts = parse_options(&options)?;
    let backend = crate::DfuWebUsb::new(open_device, opts)
        .await
        .map_err(to_js_err)?;

    let dfu = backend.into_async_dfu();
    Ok(DfuWebUsbSession { inner: Some(dfu) })
}
