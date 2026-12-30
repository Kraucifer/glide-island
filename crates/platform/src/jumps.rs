//! What Windows keeps for the menu of a program on the taskbar: the files last opened in it, and what the program
//! itself put there, such as a new private window.
use crate::util::take;
use std::path::Path;
use windows::core::*;
use windows::Win32::Storage::EnhancedStorage::PKEY_Title;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::Common::IObjectArray;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::*;

/// Something a program offers to do.
#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub name: String,
    pub exe: String,
    pub args: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Jumps {
    /// Name and full path, the last one first.
    pub files: Vec<(String, String)>,
    /// Lists of the program's own, with the names it gave them.
    pub groups: Vec<(String, Vec<Task>)>,
    pub tasks: Vec<Task>,
}
impl Jumps {
    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.groups.is_empty() && self.tasks.is_empty()
    }
}

/// The name of the file with the list of a program: a checksum of its id in capitals.
fn file_of(id: &str) -> String {
    let mut sum = u64::MAX;
    for b in id.to_uppercase().encode_utf16().flat_map(u16::to_le_bytes) {
        sum ^= b as u64;
        for _ in 0..8 {
            sum = if sum & 1 == 1 { sum >> 1 ^ 0x92C6_4265_D321_39A4 } else { sum >> 1 };
        }
    }
    format!("{sum:x}.customDestinations-ms")
}

/// One list of the file: its name, or none for the tasks; and its links, each as the bytes of a shortcut.
type Part<'a> = (Option<String>, Vec<&'a [u8]>);
/// The lists in such a file. Anything not as expected ends it, with what was found so far.
fn parts(b: &[u8]) -> Vec<Part<'_>> {
    const LINK: [u8; 16] = [1, 0x14, 2, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46];
    const END: [u8; 4] = [0xAB, 0xFB, 0xBF, 0xBA];
    let number = |at: usize| Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?));
    let find = |from: usize, what: &[u8]| b.get(from..)?.windows(what.len()).position(|w| w == what).map(|p| from + p);
    // Every link comes after its class, which it has in its own head once more.
    let mut head = LINK.to_vec();
    head.extend([0x4C, 0, 0, 0]);
    head.extend(LINK);
    let (mut out, mut at) = (vec![], 12);
    let mut one = |at: usize| -> Option<usize> {
        let (name, count, mut at) = match number(at)? {
            0 => {
                let n = u16::from_le_bytes(b.get(at + 4..at + 6)?.try_into().ok()?) as usize;
                let s: Vec<u16> = b.get(at + 6..at + 6 + n * 2)?.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
                (Some(String::from_utf16_lossy(&s)), number(at + 6 + n * 2)?, at + 10 + n * 2)
            }
            // Recent or frequent files: Windows fills them in itself.
            1 => (None, 0, at + 8),
            2 => (None, number(at + 4)?, at + 8),
            _ => return None,
        };
        let mut links = vec![];
        for _ in 0..count.min(64) {
            let from = find(at, &head)? + LINK.len();
            let end = find(from, &END).unwrap_or(b.len());
            let next = find(from + head.len() - LINK.len(), &head).unwrap_or(end).min(end);
            links.push(&b[from..next]);
            at = next;
        }
        if !links.is_empty() {
            out.push((name, links));
        }
        Some(find(at, &END)? + END.len())
    };
    while let Some(next) = one(at) {
        at = next;
    }
    out
}

/// What a link in such a file starts, and what it is called.
fn task(link: &[u8]) -> Option<Task> {
    unsafe {
        let s = SHCreateMemStream(Some(link))?;
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistStream>().ok()?.Load(&s).ok()?;
        let mut b = [0u16; 2048];
        l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        let exe = crate::util::text(&b);
        b = [0; 2048];
        l.GetArguments(&mut b).ok()?;
        let args = crate::util::text(&b);
        let title = l.cast::<IPropertyStore>().ok().and_then(|p| p.GetValue(&PKEY_Title).ok()).and_then(|v| PropVariantToStringAlloc(&v).ok()).map(take);
        let mut name = title.unwrap_or_default();
        if name.starts_with('@') {
            // The name is kept in a file of the program, in every language.
            b = [0; 2048];
            name = SHLoadIndirectString(&HSTRING::from(&name), &mut b, None).ok().map(|_| crate::util::text(&b)).unwrap_or_default();
        }
        if name.is_empty() {
            b = [0; 2048];
            let _ = l.GetDescription(&mut b);
            name = crate::util::text(&b);
        }
        (!exe.is_empty() && !name.trim().is_empty()).then(|| Task { name: name.trim().into(), exe, args })
    }
}

/// The files last opened in a program.
fn files(id: &str, max: usize) -> Vec<(String, String)> {
    let list = || unsafe {
        let l: IApplicationDocumentLists = CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER)?;
        l.SetAppID(&HSTRING::from(id))?;
        let all: IObjectArray = l.GetList(ADLT_RECENT, max as u32 * 3)?;
        let mut v: Vec<(String, String)> = vec![];
        for n in 0..all.GetCount()? {
            let Ok(i) = all.GetAt::<IShellItem>(n) else { continue };
            let Ok(path) = i.GetDisplayName(SIGDN_FILESYSPATH).map(take) else { continue };
            // A sleeping network share is not woken just to list it.
            if !path.starts_with("\\\\") && Path::new(&path).exists() {
                let name = Path::new(&path).file_name().map_or(path.clone(), |n| n.to_string_lossy().into_owned());
                v.push((name, path));
            }
            if v.len() == max {
                break;
            }
        }
        Ok::<_, Error>(v)
    };
    list().unwrap_or_default()
}

/// Everything for the menu of a program, by its id and the ids of its open windows, for some programs have others
/// there. The first one Windows knows anything of counts. Reads files, so not on the thread that draws.
pub fn of(ids: &[String]) -> Jumps {
    let mut best = Jumps::default();
    for j in ids.iter().map(|id| all(id)) {
        if best.files.is_empty() {
            best.files = j.files;
        }
        if best.groups.is_empty() && best.tasks.is_empty() {
            (best.groups, best.tasks) = (j.groups, j.tasks);
        }
    }
    if best.groups.is_empty() && best.tasks.is_empty() {
        if let Some(j) = ids.first().and_then(|id| profile(id)).map(|id| all(&id)) {
            (best.groups, best.tasks) = (j.groups, j.tasks);
        }
    }
    best
}
/// A browser has a list for each of its profiles, under an id of its own that only its open windows tell. The one
/// written last is that of the profile used last.
fn profile(id: &str) -> Option<String> {
    let dir = lists()?;
    let names = std::iter::once(format!("{id}.UserData.Default")).chain((1..=30).map(|n| format!("{id}.UserData.Profile{n}")));
    names.filter_map(|n| Some((std::fs::metadata(dir.join(file_of(&n))).ok()?.modified().ok()?, n))).max().map(|x| x.1)
}
fn lists() -> Option<std::path::PathBuf> {
    Some(Path::new(&std::env::var_os("APPDATA")?).join(r"Microsoft\Windows\Recent\CustomDestinations"))
}
fn all(id: &str) -> Jumps {
    const MOST: usize = 5;
    let mut j = Jumps { files: files(id, MOST), ..Default::default() };
    let kept = lists().and_then(|d| std::fs::read(d.join(file_of(id))).ok());
    for (name, links) in parts(kept.as_deref().unwrap_or_default()) {
        let v: Vec<Task> = links.into_iter().filter_map(task).take(MOST).collect();
        match name {
            _ if v.is_empty() => {}
            Some(n) if j.groups.len() < 2 => j.groups.push((n, v)),
            Some(_) => {}
            None => j.tasks.extend(v),
        }
    }
    j
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_of_a_program_is_named_by_its_id() {
        // As known for Notepad of old and the Explorer of Windows 7.
        assert_eq!(file_of(r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\notepad.exe"), "9b9cdc69c1c24e2b.customDestinations-ms");
        assert_eq!(file_of("Microsoft.Windows.Explorer"), "f01b4d95cf55d32a.customDestinations-ms");
    }
    #[test]
    fn lists_are_told_apart_and_a_broken_file_does_no_harm() {
        const LINK: [u8; 16] = [1, 0x14, 2, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46];
        let link = |tail: &[u8]| [&LINK[..], &[0x4C, 0, 0, 0], &LINK, tail].concat();
        let end = [0xAB, 0xFB, 0xBF, 0xBA];
        let mut b = [2u32, 3, 0].map(u32::to_le_bytes).concat();
        b.extend(0u32.to_le_bytes());
        b.extend(6u16.to_le_bytes());
        b.extend("Closed".encode_utf16().flat_map(u16::to_le_bytes));
        b.extend(2u32.to_le_bytes());
        b.extend([link(b"one"), link(b"second"), end.to_vec()].concat());
        b.extend([1u32, 2].map(u32::to_le_bytes).concat());
        b.extend(end);
        b.extend([2u32, 1].map(u32::to_le_bytes).concat());
        b.extend([link(b"new window"), end.to_vec()].concat());
        let v = parts(&b);
        assert_eq!(v.len(), 2);
        assert_eq!((v[0].0.as_deref(), v[0].1.len()), (Some("Closed"), 2));
        assert!(v[0].1[0].ends_with(b"one") && v[0].1[1].ends_with(b"second"));
        assert!(v[1].0.is_none() && v[1].1[0].ends_with(b"new window"));
        for n in 0..b.len() {
            parts(&b[..n]);
        }
        parts(&vec![0xFF; 400]);
        assert!(parts(&[]).is_empty());
    }
    /// How much there is for a program here: `ID=Chrome cargo test -p smooth-platform here -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn here() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        for id in std::env::var("ID").unwrap_or_default().split(';') {
            let j = of(&[id.to_string()]);
            let same = files("Microsoft.Windows.Explorer", 5) == j.files;
            println!("{id} {}: same as Explorer {same}, files {}, tasks {}, lists {:?}", file_of(id), j.files.len(), j.tasks.len(), j.groups.iter().map(|g| g.1.len()).collect::<Vec<_>>());
        }
    }
}
