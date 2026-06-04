use std::sync::{Arc, Mutex};

use bytes::{Buf, BufMut};
use dfu_core::{
    DfuIo, DfuProtocol, State, Status, functional_descriptor::FunctionalDescriptor,
    memory_layout::MemoryLayout,
};
use dfu_webusb::Error;

#[allow(non_camel_case_types)]
#[derive(Clone, Debug, Eq, PartialEq)]
enum Request {
    DFU_DETACH,
    DFU_DNLOAD,
    DFU_UPLOAD,
    DFU_GETSTATUS,
    DFU_CLRSTATUS,
    DFU_GETSTATE,
    DFU_ABORT,
}

fn request_from_u8(v: u8) -> Option<Request> {
    match v {
        0 => Some(Request::DFU_DETACH),
        1 => Some(Request::DFU_DNLOAD),
        2 => Some(Request::DFU_UPLOAD),
        3 => Some(Request::DFU_GETSTATUS),
        4 => Some(Request::DFU_CLRSTATUS),
        5 => Some(Request::DFU_GETSTATE),
        6 => Some(Request::DFU_ABORT),
        _ => None,
    }
}

// All requests for DFU are for request type class and recipient interface
// dfu-core does not set the direction so read/write aren't distinguished
const REQUEST_TYPE: u8 = 0b00100001;

#[derive(Debug, Clone, Default)]
pub struct MockIOBuilder {
    manifestation_tolerant: bool,
    will_detach: bool,
    dfuse: bool,
    address: Option<u32>,
}

impl MockIOBuilder {
    pub fn manifestation_tolerant(mut self, tolerant: bool) -> Self {
        self.manifestation_tolerant = tolerant;
        self
    }

    pub fn will_detach(mut self, will_detach: bool) -> Self {
        self.will_detach = will_detach;
        self
    }

    pub fn dfuse(mut self, dfuse: bool) -> Self {
        self.dfuse = dfuse;
        self
    }

    pub fn address(mut self, address: u32) -> Self {
        self.address = Some(address);
        self
    }

    pub fn build(self) -> MockIO {
        let (dfu_version, protocol) = if !self.dfuse {
            ((0x1, 0x10), DfuProtocol::Dfu)
        } else {
            (
                (0x1, 0x1a),
                DfuProtocol::Dfuse {
                    address: 0x0,
                    // 16 pages of 4 bytes; 8 pages of 8 bytes
                    memory_layout: MemoryLayout::try_from("16*4 g,8*8 g").unwrap(),
                },
            )
        };

        let functional_descriptor = FunctionalDescriptor {
            can_download: true,
            can_upload: false,
            manifestation_tolerant: self.manifestation_tolerant,
            will_detach: self.will_detach,
            detach_timeout: 8,
            transfer_size: 6,
            dfu_version,
        };

        let inner = Arc::new(Mutex::new(MockIOInner {
            state: State::DfuIdle,
            status: Status::Ok,
            download: Vec::new(),
            writes: 0,
            erased: Vec::new(),
            busy: 0,
            was_reset: false,
            saw_incomplete_write: false,
        }));

        let address = self.address;

        MockIO {
            functional_descriptor,
            protocol: Arc::new(protocol),
            inner,
            address,
        }
    }
}

struct MockIOInner {
    state: State,
    status: Status,
    download: Vec<u8>,
    writes: u16,
    erased: Vec<(u32, u32)>,
    busy: u16,
    was_reset: bool,
    saw_incomplete_write: bool,
}

pub struct MockIO {
    functional_descriptor: FunctionalDescriptor,
    protocol: Arc<DfuProtocol<MemoryLayout>>,
    inner: Arc<Mutex<MockIOInner>>,
    address: Option<u32>,
}

impl Clone for MockIO {
    fn clone(&self) -> Self {
        Self {
            functional_descriptor: self.functional_descriptor,
            protocol: Arc::clone(&self.protocol),
            inner: Arc::clone(&self.inner),
            address: self.address,
        }
    }
}

impl MockIO {
    pub fn size(&self) -> u32 {
        match self.protocol.as_ref() {
            DfuProtocol::Dfu => 128,
            DfuProtocol::Dfuse { memory_layout, .. } => memory_layout.iter().sum(),
        }
    }

    pub fn address(&self) -> Option<u32> {
        self.address
    }

    fn erase_page(&self, address: u32) {
        let m = match self.protocol.as_ref() {
            DfuProtocol::Dfu => unreachable!(),
            DfuProtocol::Dfuse { memory_layout, .. } => memory_layout,
        };

        let mut offset = address;
        let page_size = m
            .iter()
            .copied()
            .find(|&page| match offset {
                0 => true,
                _ if offset >= page => {
                    offset -= page;
                    false
                }
                _ => panic!("erase not at page boundary, address: {}", address),
            })
            .expect("Trying to erase after flash");

        let mut inner = self.inner.lock().unwrap();
        inner.erased.push((address, page_size));
    }

    fn state(&self) -> State {
        self.inner.lock().unwrap().state
    }

    fn update_state(&self, state: State) {
        self.inner.lock().unwrap().state = state;
    }

    pub fn status(&self) -> Status {
        self.inner.lock().unwrap().status
    }

    fn translate_address(&self, address: u32) -> u32 {
        if let Some(start) = self.address {
            address.checked_sub(start).expect("Invalid address")
        } else {
            address
        }
    }

    fn status_request(&self, buffer: &mut [u8], state: State) -> Result<usize, Error> {
        buffer[0] = self.status().into();
        (&mut buffer[1..]).put_uint_le(10, 3);
        buffer[4] = state.into();
        buffer[5] = 0; // iString descriptor
        Ok(6)
    }

    fn download_request_dfu(&self, blocknum: u16, buffer: &[u8]) {
        let mut inner = self.inner.lock().unwrap();
        assert_eq!(inner.writes, blocknum);
        inner.busy = inner.writes % 4;
        inner.writes += 1;
        assert!(
            !inner.saw_incomplete_write,
            "Seen incomplete write before final write",
        );
        if buffer.len() != self.functional_descriptor.transfer_size as usize {
            inner.saw_incomplete_write = true;
        }
        inner.download.extend_from_slice(buffer);
    }

    fn check_erasures(&self, buffer: &[u8]) {
        let inner = self.inner.lock().unwrap();
        let mut start = inner.download.len() as u32;
        let end = start + buffer.len() as u32;
        'l: loop {
            for e in &inner.erased {
                if e.0 <= start && e.0 + e.1 > start {
                    start = e.0 + e.1;
                    if start >= end {
                        break 'l;
                    } else {
                        continue 'l;
                    }
                }
            }

            panic!("Unerased section: {} - {}", start, end);
        }
    }

    fn download_request_dfuse(&self, blocknum: u16, buffer: &[u8]) {
        match blocknum {
            0 => match buffer[0] {
                0x21 => {
                    // set address
                    let addr = buffer[1..].as_ref().get_u32_le();
                    let addr = self.translate_address(addr);
                    assert_eq!(addr, self.inner.lock().unwrap().download.len() as u32);
                }
                0x41 => {
                    // erase page
                    let addr = buffer[1..].as_ref().get_u32_le();
                    let addr = self.translate_address(addr);
                    self.erase_page(addr);
                }
                cmd => panic!("unsupported DfuSe command: 0x{:02x}", cmd),
            },
            1 => panic!("STM reserved block"),
            _ => {
                self.check_erasures(buffer);
                self.download_request_dfu(blocknum - 2, buffer);
            }
        }
    }

    fn download_request(&self, blocknum: u16, buffer: &[u8]) {
        match self.protocol.as_ref() {
            DfuProtocol::Dfu => self.download_request_dfu(blocknum, buffer),
            DfuProtocol::Dfuse { .. } => self.download_request_dfuse(blocknum, buffer),
        }
    }

    pub fn downloaded(&self) -> Vec<u8> {
        self.inner.lock().unwrap().download.clone()
    }

    pub fn completed(&self) -> bool {
        matches!(self.state(), State::DfuManifestWaitReset | State::DfuIdle)
    }

    pub fn was_reset(&self) -> bool {
        self.inner.lock().unwrap().was_reset
    }

    pub fn busy_cycles(&self, cycles: u16) {
        self.inner.lock().unwrap().busy = cycles;
    }

    pub fn still_busy(&self) -> bool {
        let mut inner = self.inner.lock().unwrap();
        if inner.busy > 0 {
            inner.busy -= 1;
            true
        } else {
            false
        }
    }
}

impl DfuIo for MockIO {
    type Read = usize;
    type Write = usize;
    type Reset = ();
    type Error = Error;
    type MemoryLayout = MemoryLayout;

    fn read_control(
        &self,
        request_type: u8,
        request: u8,
        value: u16,
        buffer: &mut [u8],
    ) -> Result<Self::Read, Self::Error> {
        assert_eq!(request_type, REQUEST_TYPE);
        let request = request_from_u8(request).expect("Unknown request");
        match (request, self.state()) {
            (Request::DFU_GETSTATUS, State::DfuDnloadSync) => {
                if self.still_busy() {
                    self.status_request(buffer, State::DfuDnbusy)
                } else {
                    self.update_state(State::DfuDnloadIdle);
                    self.status_request(buffer, State::DfuDnloadIdle)
                }
            }
            (Request::DFU_GETSTATUS, State::DfuManifestSync) => {
                if !self.functional_descriptor.manifestation_tolerant {
                    self.update_state(State::DfuManifestWaitReset);
                    self.status_request(buffer, State::DfuManifest)
                } else if self.still_busy() {
                    self.status_request(buffer, State::DfuManifest)
                } else {
                    self.update_state(State::DfuIdle);
                    self.status_request(buffer, State::DfuIdle)
                }
            }
            (Request::DFU_GETSTATUS, _) => {
                assert_eq!(value, 0);
                self.status_request(buffer, self.state())
            }
            (request, state) => panic!(
                "Unexpected read request: {:?} in state {:?}",
                request, state
            ),
        }
    }

    fn write_control(
        &self,
        request_type: u8,
        request: u8,
        value: u16,
        buffer: &[u8],
    ) -> Result<Self::Write, Self::Error> {
        assert_eq!(request_type, REQUEST_TYPE);
        let request = request_from_u8(request).expect("Unknown request");
        match (request, self.state()) {
            (Request::DFU_DNLOAD, State::DfuIdle | State::DfuDnloadIdle) => {
                if buffer.is_empty() {
                    assert_eq!(self.state(), State::DfuDnloadIdle);
                    self.busy_cycles(3);
                    self.update_state(State::DfuManifestSync);
                } else {
                    self.update_state(State::DfuDnloadSync);
                    self.download_request(value, buffer);
                }
                Ok(buffer.len())
            }
            (request, state) => panic!(
                "Unexpected write request: {:?} in state {:?}",
                request, state
            ),
        }
    }

    fn usb_reset(self) -> Result<Self::Reset, Self::Error> {
        self.inner.lock().unwrap().was_reset = true;
        assert_eq!(
            self.state(),
            State::DfuManifestWaitReset,
            "Wrong state for reset: {:?}",
            self.state()
        );
        assert!(!self.functional_descriptor.will_detach, "Unexpected Reset");
        Ok(())
    }

    fn functional_descriptor(&self) -> &dfu_core::functional_descriptor::FunctionalDescriptor {
        &self.functional_descriptor
    }

    fn protocol(&self) -> &dfu_core::DfuProtocol<Self::MemoryLayout> {
        self.protocol.as_ref()
    }
}

impl dfu_core::asynchronous::DfuAsyncIo for MockIO {
    type Read = usize;
    type Write = usize;
    type Reset = ();
    type Error = Error;
    type MemoryLayout = MemoryLayout;

    async fn read_control(
        &self,
        request_type: u8,
        request: u8,
        value: u16,
        buffer: &mut [u8],
    ) -> Result<Self::Read, Self::Error> {
        DfuIo::read_control(self, request_type, request, value, buffer)
    }

    async fn write_control(
        &self,
        request_type: u8,
        request: u8,
        value: u16,
        buffer: &[u8],
    ) -> Result<Self::Write, Self::Error> {
        DfuIo::write_control(self, request_type, request, value, buffer)
    }

    async fn usb_reset(self) -> Result<Self::Reset, Self::Error> {
        DfuIo::usb_reset(self)
    }

    async fn sleep(&self, _: std::time::Duration) {}

    fn functional_descriptor(&self) -> &dfu_core::functional_descriptor::FunctionalDescriptor {
        DfuIo::functional_descriptor(self)
    }

    fn protocol(&self) -> &dfu_core::DfuProtocol<Self::MemoryLayout> {
        DfuIo::protocol(self)
    }
}
