//! The heart in the window of a player. Windows has no word for liking a song, and the services want an account for it;
//! but the button is there in the player's own window, for screen readers as well. This presses it.
use crate::util::{hwnd, thread};
use crate::Post;
use std::sync::mpsc::{channel, Sender};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::RECT;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsIconic};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Service {
    Spotify,
    Yandex,
}
impl Service {
    pub fn of(exe: &str) -> Option<Service> {
        let exe = exe.to_lowercase();
        match exe.rsplit('\\').next()? {
            "spotify.exe" => Some(Service::Spotify),
            "яндекс музыка.exe" | "yandex music.exe" | "yandexmusic.exe" => Some(Service::Yandex),
            _ => None,
        }
    }
    /// What the button is called while the song is not liked, or whatever it is where the button does not change its name.
    fn like(self) -> &'static [&'static str] {
        match self {
            Service::Yandex => &["Нравится", "Like", "Ұнайды", "Yoqadi"],
            Service::Spotify => &[
                "Добавить в любимые треки",
                "Add to Liked Songs",
                "Додати до пісень, що сподобалися",
                "Dodaj do Polubionych utworów",
                "Añadir a Canciones que te gustan",
                "Zu Lieblingssongs hinzufügen",
                "Ajouter aux Titres likés",
                "Adicionar a Músicas Curtidas",
                "Adicionar às Músicas apreciadas",
                "Aggiungi a Brani che ti piacciono",
                "Beğenilen Şarkılar'a ekle",
                "Přidat k oblíbeným skladbám",
                "Hozzáadás a Kedvelt dalokhoz",
                "Thêm vào Bài hát đã thích",
                "お気に入りの曲に追加",
                "좋아요 표시한 곡에 추가",
                "添加至已点赞的歌曲",
                "新增至「已按讚的歌曲」",
            ],
        }
    }
    /// The same button of Spotify once the song is liked: it opens the list of playlists then, so it is never pressed.
    fn liked(self) -> &'static [&'static str] {
        match self {
            Service::Yandex => &[],
            Service::Spotify => &[
                "Добавить в плейлист",
                "Add to playlist",
                "Додати до плейліста",
                "Dodaj do playlisty",
                "Añadir a lista",
                "Zur Playlist hinzufügen",
                "Ajouter à la playlist",
                "Adicionar à playlist",
                "Aggiungi alla playlist",
                "Çalma listesine ekle",
                "Přidat do playlistu",
                "Felvétel műsorlistára",
                "Thêm vào danh sách phát",
                "プレイリストに追加",
                "플레이리스트에 추가",
                "加入歌单",
                "新增至播放清單",
            ],
        }
    }
    /// A second press takes the heart back.
    pub fn both_ways(self) -> bool {
        self == Service::Yandex
    }
}

pub struct Ask {
    pub service: Service,
    pub windows: Vec<isize>,
    /// To make it so, instead of only looking.
    pub want: Option<bool>,
}

/// The bar of the player is at the bottom of its window. The same button beside a song in a list is another song.
fn on_the_bar(b: RECT, w: RECT, dpi: u32) -> bool {
    let bar = 120 * dpi.max(96) as i32 / 96;
    b.right > b.left && b.bottom > b.top && b.left >= w.left && b.right <= w.right && b.bottom <= w.bottom && b.top >= w.bottom - bar
}

struct Eye(IUIAutomation);
impl Eye {
    fn button(&self, s: Service, h: isize) -> Result<Option<(IUIAutomationElement, bool)>> {
        unsafe {
            let h = hwnd(h);
            let mut w = RECT::default();
            GetWindowRect(h, &mut w)?;
            if IsIconic(h).as_bool() {
                return Ok(None);
            }
            let dpi = GetDpiForWindow(h);
            let mut any: Option<IUIAutomationCondition> = None;
            for n in s.like().iter().chain(s.liked()) {
                let one = self.0.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(BSTR::from(*n)))?;
                any = Some(match any {
                    Some(a) => self.0.CreateOrCondition(&a, &one)?,
                    None => one,
                });
            }
            let Some(any) = any else { return Ok(None) };
            let all = self.0.ElementFromHandle(h)?.FindAll(TreeScope_Descendants, &any)?;
            let mut found = vec![];
            for i in 0..all.Length()? {
                let e = all.GetElement(i)?;
                let kind = e.CurrentControlType()?;
                if (kind == UIA_ButtonControlTypeId || kind == UIA_CheckBoxControlTypeId) && !e.CurrentIsOffscreen()?.as_bool() && on_the_bar(e.CurrentBoundingRectangle()?, w, dpi) {
                    let name = e.CurrentName()?.to_string();
                    let on = match e.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId).and_then(|t| t.CurrentToggleState()) {
                        Ok(t) => t == ToggleState_On,
                        Err(_) => s.liked().contains(&name.as_str()),
                    };
                    found.push((e, on));
                }
            }
            // Two of them there, and nobody can tell which is meant.
            Ok(if found.len() == 1 { found.pop() } else { None })
        }
    }
    fn find(&self, a: &Ask) -> Option<(IUIAutomationElement, bool)> {
        a.windows.iter().find_map(|h| self.button(a.service, *h).ok().flatten())
    }
}
fn press(e: &IUIAutomationElement) -> Result<()> {
    unsafe {
        match e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
            Ok(i) => i.Invoke(),
            Err(_) => e.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)?.Toggle(),
        }
    }
}

/// Answers whether the song is liked, or `None` when the button is not to be seen.
pub fn start(post: Post<Option<bool>>) -> Sender<Ask> {
    let (tx, rx) = channel::<Ask>();
    thread("heart", move || {
        let mut eye = None;
        while let Ok(mut a) = rx.recv() {
            // Only the last question counts, but nothing that is to be pressed is left out.
            while a.want.is_none() {
                match rx.try_recv() {
                    Ok(b) => a = b,
                    Err(_) => break,
                }
            }
            if eye.is_none() {
                eye = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok().map(Eye);
            }
            let Some(eye) = &eye else { continue };
            // A player puts its buttons up for others only once somebody has asked.
            let mut seen = eye.find(&a);
            if seen.is_none() && a.want.is_none() && !a.windows.is_empty() {
                std::thread::sleep(Duration::from_millis(800));
                seen = eye.find(&a);
            }
            if let (Some((e, on)), Some(want)) = (&seen, a.want) {
                if *on != want && (want || a.service.both_ways()) && press(e).is_ok() {
                    std::thread::sleep(Duration::from_millis(500));
                    seen = eye.find(&a);
                }
            }
            post(seen.map(|s| s.1));
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_button_of_the_player_counts() {
        let w = RECT { left: 100, top: 100, right: 1300, bottom: 900 };
        let at = |x, y| RECT { left: x, top: y, right: x + 32, bottom: y + 32 };
        assert!(on_the_bar(at(400, 840), w, 96));
        assert!(!on_the_bar(at(400, 500), w, 96), "a song in a list");
        assert!(!on_the_bar(at(400, 1200), w, 96), "below the window");
        assert!(!on_the_bar(RECT::default(), w, 96));
        assert!(on_the_bar(at(400, 740), w, 144) && !on_the_bar(at(400, 740), w, 96));
    }
    #[test]
    fn players_are_known_by_their_file() {
        assert_eq!(Service::of(r"C:\Users\a\AppData\Roaming\Spotify\Spotify.exe"), Some(Service::Spotify));
        assert_eq!(Service::of(r"C:\Programs\YandexMusic\Яндекс Музыка.exe"), Some(Service::Yandex));
        assert_eq!((Service::of(r"C:\Spotify\other.exe"), Service::of("")), (None, None));
    }
}
