//! HID devices and their collections: the vendor channels wireless dongles answer battery questions on.
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

/// One top-level collection of a HID device, as Windows lists it.
#[derive(Clone, Debug, Default)]
pub struct Coll {
    pub path: String,
    pub vid: u16,
    pub pid: u16,
    /// The USB interface, when the path tells it (`&mi_05`).
    pub iface: Option<u8>,
    pub page: u16,
    pub usage: u16,
    /// Report lengths in bytes, the report id included; 0 when there is none.
    pub input: u16,
    pub output: u16,
    pub feature: u16,
    pub product: String,
}

/// Every HID collection there is. Opening one only to read its description needs no access rights,
/// so devices that others hold open, keyboards and mice included, are listed as well.
pub fn list() -> Vec<Coll> {
    let mut out = vec![];
    unsafe {
        let guid = HidD_GetHidGuid();
        let Ok(set) = SetupDiGetClassDevsW(Some(&guid), PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE) else { return out };
        let mut i = 0;
        loop {
            let mut data = SP_DEVICE_INTERFACE_DATA { cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInterfaces(set, None, &guid, i, &mut data).is_err() {
                break;
            }
            i += 1;
            let mut need = 0u32;
            let _ = SetupDiGetDeviceInterfaceDetailW(set, &data, None, 0, Some(&mut need), None);
            if need < 8 {
                continue;
            }
            // The detail is a size followed by the path; u32 words keep it aligned.
            let mut buf = vec![0u32; need as usize / 4 + 1];
            let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(set, &data, Some(detail), need, None, None).is_err() {
                continue;
            }
            let p = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
            let path = PCWSTR(p).to_string().unwrap_or_default();
            if let Some(c) = describe(&path) {
                out.push(c);
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    out
}

fn describe(path: &str) -> Option<Coll> {
    unsafe {
        let wide = HSTRING::from(path);
        let h = CreateFileW(&wide, 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?;
        let mut a = HIDD_ATTRIBUTES { Size: size_of::<HIDD_ATTRIBUTES>() as u32, ..Default::default() };
        let mut c = Coll { path: path.to_string(), ..Default::default() };
        let mut ok = HidD_GetAttributes(h, &mut a);
        if ok {
            (c.vid, c.pid) = (a.VendorID, a.ProductID);
            let mut pp = PHIDP_PREPARSED_DATA::default();
            ok = HidD_GetPreparsedData(h, &mut pp);
            if ok {
                let mut caps = HIDP_CAPS::default();
                ok = HidP_GetCaps(pp, &mut caps).0 == 0x0011_0000;
                (c.page, c.usage) = (caps.UsagePage, caps.Usage);
                (c.input, c.output, c.feature) = (caps.InputReportByteLength, caps.OutputReportByteLength, caps.FeatureReportByteLength);
                let _ = HidD_FreePreparsedData(pp);
            }
            let mut name = [0u16; 128];
            if HidD_GetProductString(h, name.as_mut_ptr() as _, 256) {
                let n = name.iter().position(|&x| x == 0).unwrap_or(name.len());
                c.product = String::from_utf16_lossy(&name[..n]).trim().to_string();
            }
        }
        let _ = CloseHandle(h);
        let lower = path.to_lowercase();
        c.iface = lower.find("&mi_").and_then(|i| u8::from_str_radix(lower.get(i + 4..i + 6)?, 16).ok());
        ok.then_some(c)
    }
}

/// A collection opened to talk to it.
pub struct Dev {
    h: HANDLE,
    input: usize,
    output: usize,
    feature: usize,
}

impl Dev {
    pub fn open(c: &Coll) -> Option<Dev> {
        let wide = HSTRING::from(c.path.as_str());
        let h = unsafe { CreateFileW(&wide, (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None).ok()? };
        Some(Dev { h, input: c.input as usize, output: c.output as usize, feature: c.feature as usize })
    }
    /// A mouse or a keyboard Windows reads itself: nobody else may, but feature reports still go through.
    pub fn beside(c: &Coll) -> Option<Dev> {
        let wide = HSTRING::from(c.path.as_str());
        let h = unsafe { CreateFileW(&wide, 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()? };
        Some(Dev { h, input: 0, output: 0, feature: c.feature as usize })
    }
    /// One feature report, its number first, padded to its length.
    pub fn set_feature(&self, data: &[u8]) -> bool {
        let mut buf = vec![0u8; self.feature];
        let n = data.len().min(buf.len());
        buf[..n].copy_from_slice(&data[..n]);
        n > 0 && unsafe { HidD_SetFeature(self.h, buf.as_ptr() as _, buf.len() as u32) }
    }
    /// The feature report of this number as it stands now.
    pub fn feature(&self, number: u8) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; self.feature];
        *buf.first_mut()? = number;
        unsafe { HidD_GetFeature(self.h, buf.as_mut_ptr() as _, buf.len() as u32) }.then_some(buf)
    }
    /// Forgets the reports that came in before.
    pub fn flush(&self) {
        unsafe {
            let _ = HidD_FlushQueue(self.h);
        }
    }
    /// One output report, padded to its length.
    pub fn write(&self, data: &[u8]) -> bool {
        if self.output == 0 {
            return false;
        }
        let mut buf = vec![0u8; self.output];
        let n = data.len().min(buf.len());
        buf[..n].copy_from_slice(&data[..n]);
        self.io(|ov| unsafe { WriteFile(self.h, Some(&buf), None, Some(ov)) }, Duration::from_millis(1000)).is_some()
    }
    /// The next input report, or nothing within `wait`.
    pub fn read(&self, wait: Duration) -> Option<Vec<u8>> {
        if self.input == 0 {
            return None;
        }
        let mut buf = vec![0u8; self.input];
        let p = buf.as_mut_ptr();
        let len = buf.len();
        let got = self.io(|ov| unsafe { ReadFile(self.h, Some(std::slice::from_raw_parts_mut(p, len)), None, Some(ov)) }, wait)?;
        buf.truncate(got);
        Some(buf)
    }
    /// Reads until `f` accepts a report or `wait` is over.
    pub fn read_until(&self, wait: Duration, f: impl Fn(&[u8]) -> bool) -> Option<Vec<u8>> {
        let end = Instant::now() + wait;
        loop {
            let left = end.checked_duration_since(Instant::now())?;
            let r = self.read(left)?;
            if f(&r) {
                return Some(r);
            }
        }
    }
    fn io(&self, start: impl FnOnce(*mut OVERLAPPED) -> Result<()>, wait: Duration) -> Option<usize> {
        unsafe {
            let event = CreateEventW(None, true, false, PCWSTR::null()).ok()?;
            let mut ov = OVERLAPPED { hEvent: event, ..Default::default() };
            let begun = match start(&mut ov) {
                Ok(()) => true,
                Err(e) => e.code() == ERROR_IO_PENDING.to_hresult(),
            };
            let mut n = 0u32;
            let done = begun && {
                if WaitForSingleObject(event, wait.as_millis().min(u32::MAX as u128) as u32) != WAIT_OBJECT_0 {
                    let _ = CancelIoEx(self.h, Some(&ov));
                }
                GetOverlappedResult(self.h, &ov, &mut n, true).is_ok()
            };
            let _ = CloseHandle(event);
            done.then_some(n as usize)
        }
    }
}

impl Drop for Dev {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.h);
        }
    }
}
