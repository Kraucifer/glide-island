//! Finding files through the index Windows already keeps. Nothing is indexed here.
use windows::core::*;
use windows::Storage::Search::*;
use windows::Storage::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub name: String,
    pub path: String,
    pub folder: bool,
}

/// What a search is narrowed to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Only {
    #[default]
    All,
    Apps,
    Files,
    Folders,
    Documents,
    Pictures,
    Videos,
    Music,
}
impl Only {
    pub const ALL: [Only; 8] = [Only::All, Only::Apps, Only::Files, Only::Folders, Only::Documents, Only::Pictures, Only::Videos, Only::Music];

    /// The endings of the names of such files, where that is what tells them.
    fn endings(self) -> &'static [&'static str] {
        match self {
            Only::Documents => {
                &["pdf", "doc", "docx", "docm", "odt", "rtf", "txt", "md", "xls", "xlsx", "xlsm", "ods", "csv", "ppt", "pptx", "odp", "pages", "numbers", "key", "epub", "fb2", "djvu", "xps"]
            }
            Only::Pictures => &["jpg", "jpeg", "png", "gif", "webp", "bmp", "tif", "tiff", "heic", "heif", "avif", "jxl", "svg", "ico", "psd", "ai", "raw", "dng", "cr2", "cr3", "nef", "arw"],
            Only::Videos => &["mp4", "mkv", "mov", "avi", "webm", "wmv", "m4v", "mpg", "mpeg", "flv", "3gp", "mts", "m2ts"],
            Only::Music => &["mp3", "flac", "wav", "m4a", "aac", "ogg", "opus", "wma", "aif", "aiff", "ape", "alac", "mid", "midi"],
            _ => &[],
        }
    }
    /// Whether a file or folder of this name is meant.
    pub fn takes(self, name: &str, folder: bool) -> bool {
        match self {
            Only::All => true,
            Only::Apps => false,
            Only::Folders => folder,
            Only::Files => !folder,
            _ => !folder && name.rsplit_once('.').is_some_and(|(_, e)| self.endings().contains(&e.to_lowercase().as_str())),
        }
    }
    /// The same as a question to the index.
    fn filter(self) -> String {
        match self {
            Only::All | Only::Apps => String::new(),
            Only::Folders => " AND System.ItemType:=\"Directory\"".into(),
            Only::Files => " AND NOT System.ItemType:=\"Directory\"".into(),
            _ => format!(" AND ({})", self.endings().iter().map(|e| format!("System.FileExtension:=\".{e}\"")).collect::<Vec<_>>().join(" OR ")),
        }
    }
}

/// Files and folders under the user's profile whose name contains every word of `query`.
pub fn search(query: &str, only: Only, max: usize) -> Result<Vec<Hit>> {
    let Some((home, names)) = home().zip(names(query)) else { return Ok(vec![]) };
    find(&home, &format!("{names}{}", only.filter()), only, max)
}
/// The same everywhere else, for those who let Windows index more than their own folders. A disk it does not index has
/// nothing to say, and says so at once.
pub fn elsewhere(query: &str, only: Only, max: usize) -> Vec<Hit> {
    let Some((home, names)) = home().zip(names(query)) else { return vec![] };
    let filter = format!("{names}{} AND NOT System.ItemPathDisplay:~<\"{home}\\\"", only.filter());
    let mut out = vec![];
    for disk in crate::stats::fixed() {
        if out.len() < max {
            out.extend(find(&format!("{disk}:\\"), &filter, only, max - out.len()).unwrap_or_default());
        }
    }
    out
}

/// What programs keep for themselves, and shortcuts to apps, which are found as apps.
const OF_NO_USE: [&str; 2] = [r"\AppData\", r"\Start Menu\"];

fn home() -> Option<String> {
    std::env::var("USERPROFILE").ok().filter(|h| !h.is_empty())
}
/// The question to the index: every word somewhere in the name.
fn names(query: &str) -> Option<String> {
    let words: Vec<String> = query.split_whitespace().map(|w| w.replace(['"', '*', '(', ')', ':'], "")).filter(|w| !w.is_empty()).collect();
    (!words.is_empty()).then(|| words.iter().map(|w| format!("System.FileName:~=\"{w}\"")).collect::<Vec<_>>().join(" AND "))
}
fn find(dir: &str, filter: &str, only: Only, max: usize) -> Result<Vec<Hit>> {
    let o = QueryOptions::new()?;
    o.SetFolderDepth(FolderDepth::Deep)?;
    o.SetIndexerOption(IndexerOption::OnlyUseIndexer)?;
    o.SetUserSearchFilter(&HSTRING::from(filter))?;
    let sort = o.SortOrder()?;
    sort.Clear()?;
    sort.Append(&SortEntry { PropertyName: h!("System.DateModified").clone(), AscendingOrder: false })?;
    let dir = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(dir))?.join()?;
    let items = dir.CreateItemQueryWithOptions(&o)?.GetItemsAsync(0, max as u32)?.join()?;
    Ok(items
        .into_iter()
        .filter_map(|i| Some(Hit { name: i.Name().ok()?.to_string(), path: i.Path().ok()?.to_string(), folder: i.IsOfType(StorageItemTypes::Folder).unwrap_or(false) }))
        .filter(|h| !h.path.is_empty() && only.takes(&h.name, h.folder) && !OF_NO_USE.iter().any(|p| h.path.contains(p)))
        .collect())
}

/// How much all files below a folder take, without following links out of it.
pub fn weight(dir: &std::path::Path) -> u64 {
    let (mut all, mut to_do) = (0, vec![dir.to_path_buf()]);
    while let Some(d) = to_do.pop() {
        for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let Ok(m) = f.metadata() else { continue };
            if m.is_dir() {
                to_do.push(f.path());
            } else if m.is_file() {
                all += m.len();
            }
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_of_one_kind() {
        let of = |name: &str, folder: bool| Only::ALL.into_iter().filter(|o| o.takes(name, folder)).collect::<Vec<_>>();
        assert_eq!(of("Beach.JPG", false), [Only::All, Only::Files, Only::Pictures]);
        assert_eq!(of("film.part1.mkv", false), [Only::All, Only::Files, Only::Videos]);
        assert_eq!(of("song.flac", false), [Only::All, Only::Files, Only::Music]);
        assert_eq!(of("отчёт.docx", false), [Only::All, Only::Files, Only::Documents]);
        assert_eq!(of("setup.exe", false), [Only::All, Only::Files]);
        assert_eq!(of("png", false), [Only::All, Only::Files]);
        // A folder stays one, whatever its name looks like.
        assert_eq!(of("old.png", true), [Only::All, Only::Folders]);
    }
    #[test]
    fn no_ending_belongs_to_two_kinds() {
        let mut all: Vec<_> = Only::ALL.iter().flat_map(|o| o.endings()).collect();
        let n = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), n);
    }
    /// Asks the index of this machine, and says only how many it found.
    #[test]
    #[ignore = "depends on what is indexed here"]
    fn the_index_understands_the_question() {
        let home = home().unwrap();
        for only in Only::ALL {
            let filter = format!("System.FileName:~=\"a\"{}", only.filter());
            let raw = find(&home, &filter, Only::All, 50).unwrap();
            println!("{only:?}: {} of {}", raw.iter().filter(|h| only.takes(&h.name, h.folder)).count(), raw.len());
        }
    }
}
