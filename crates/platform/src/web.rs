//! Fetching documents, and new versions of the program.
use std::ffi::c_void;
use windows::core::*;
use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);
impl Handle {
    fn new(p: *mut c_void) -> Result<Handle> {
        if p.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Handle(p))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

const LIMIT: usize = 8 << 20;

pub fn get(url: &str) -> Result<String> {
    fetch(url, LIMIT, |_| {}).map(|b| String::from_utf8_lossy(&b).into_owned())
}
/// The server has answered that there is no such thing.
pub fn missing(e: &Error) -> bool {
    e.code() == status(404)
}
/// What the server answered instead of the document, if it answered at all.
pub fn refused(e: &Error) -> Option<u16> {
    (e.code().0 as u32 & 0xFFFF_0000 == 0x8019_0000).then_some(e.code().0 as u16)
}
fn status(code: u32) -> HRESULT {
    HRESULT(0x8019_0000u32 as i32 | code as i32)
}

/// Not more than about `limit` bytes. `so_far` hears how many there are.
pub fn fetch(url: &str, limit: usize, so_far: impl FnMut(usize)) -> Result<Vec<u8>> {
    ask(url, None, limit, so_far)
}
/// Hand a file over as a form on a page would, in the field `field`, and hear the answer.
pub fn send_file(url: &str, field: &str, name: &str, kind: &str, file: &[u8]) -> Result<String> {
    // Nothing in a picture says this by chance.
    let mark: String = "smooth".chars().chain(crate::util::sha256(file).chars().take(40)).collect();
    let mut body = format!("--{mark}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{name}\"\r\nContent-Type: {kind}\r\n\r\n").into_bytes();
    body.extend_from_slice(file);
    body.extend_from_slice(format!("\r\n--{mark}--\r\n").as_bytes());
    ask(url, Some((&format!("Content-Type: multipart/form-data; boundary={mark}"), &body)), LIMIT, |_| {}).map(|b| String::from_utf8_lossy(&b).into_owned())
}
/// A small document from a thing on the local network, which speaks without encryption. Any other address is refused.
pub fn at_home(ip: std::net::Ipv4Addr, port: u16, path: &str) -> Result<String> {
    if !crate::elgato::near(&ip) {
        return Err(E_INVALIDARG.into());
    }
    unsafe {
        let s = Handle::new(WinHttpOpen(w!("GlideIsland"), WINHTTP_ACCESS_TYPE_NO_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(s.0, 2000, 2000, 2000, 2000)?;
        let c = Handle::new(WinHttpConnect(s.0, &HSTRING::from(ip.to_string()), port, 0))?;
        let r = Handle::new(WinHttpOpenRequest(c.0, w!("GET"), &HSTRING::from(path), None, None, std::ptr::null(), WINHTTP_OPEN_REQUEST_FLAGS(0)))?;
        // A thing at home has no business sending us elsewhere.
        WinHttpSetOption(Some(r.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&WINHTTP_DISABLE_REDIRECTS.to_ne_bytes()))?;
        WinHttpSendRequest(r.0, None, None, 0, 0, 0)?;
        body(&r, 64 << 10, |_| {}).map(|b| String::from_utf8_lossy(&b).into_owned())
    }
}
/// With a header and a body it sends them, otherwise it only fetches.
fn ask(url: &str, send: Option<(&str, &[u8])>, limit: usize, mut so_far: impl FnMut(usize)) -> Result<Vec<u8>> {
    unsafe {
        let wide: Vec<u16> = url.encode_utf16().collect();
        let mut u = URL_COMPONENTS { dwStructSize: size_of::<URL_COMPONENTS>() as u32, dwHostNameLength: u32::MAX, dwUrlPathLength: u32::MAX, ..Default::default() };
        WinHttpCrackUrl(&wide, 0, &mut u)?;
        // Nothing the shell fetches has a reason to travel unencrypted.
        if u.nScheme != WINHTTP_INTERNET_SCHEME_HTTPS {
            return Err(E_INVALIDARG.into());
        }
        let host = HSTRING::from_wide(std::slice::from_raw_parts(u.lpszHostName.0, u.dwHostNameLength as usize));
        let path = HSTRING::from_wide(std::slice::from_raw_parts(u.lpszUrlPath.0, wide.as_ptr_range().end.offset_from(u.lpszUrlPath.0) as usize));
        let agent = HSTRING::from(concat!("GlideIsland/", env!("CARGO_PKG_VERSION")));
        let s = Handle::new(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(s.0, 5000, 5000, 5000, 10000)?;
        // No compression: with it, reading fails on some machines, and the documents are small.
        let c = Handle::new(WinHttpConnect(s.0, &host, u.nPort, 0))?;
        let verb = if send.is_some() { w!("POST") } else { w!("GET") };
        let r = Handle::new(WinHttpOpenRequest(c.0, verb, &path, None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        match send {
            None => WinHttpSendRequest(r.0, None, None, 0, 0, 0)?,
            Some((header, body)) => {
                let header: Vec<u16> = header.encode_utf16().collect();
                WinHttpSendRequest(r.0, Some(&header), Some(body.as_ptr() as _), body.len() as u32, body.len() as u32, 0)?
            }
        }
        body(&r, limit, &mut so_far)
    }
}
/// The answer to a request that is on its way.
fn body(r: &Handle, limit: usize, mut so_far: impl FnMut(usize)) -> Result<Vec<u8>> {
    unsafe {
        WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
        if code != 200 {
            return Err(Error::new(status(code), format!("HTTP {code}")));
        }
        let mut out = vec![];
        let mut b = [0u8; 16384];
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)?;
            if n == 0 || out.len() > limit {
                break;
            }
            out.extend_from_slice(&b[..n as usize]);
            so_far(out.len());
        }
        Ok(out)
    }
}
