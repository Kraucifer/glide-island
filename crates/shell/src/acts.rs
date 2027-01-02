//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::jobs;
use crate::loose::page_of;
use crate::overlay::{grows_from, roams, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::settings::MORE;
use crate::views::topic;
use smooth_core::config::Island;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::removal::Remove;
use smooth_core::stash::StashKind;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::{quickadd, Rect};
use smooth_platform::{apps, audio, clipboard, media, net, notify, power, taskbar, tray, util, wallpaper, wins};
use std::time::{Duration, Instant};

/// How long an island that was hidden can be brought back with one click.
pub const HIDDEN: Duration = Duration::from_secs(5);

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

/// How many searches are remembered.
const SEARCHES: usize = 30;
/// The latest comes first, and nothing stands there twice.
fn recall(list: &mut Vec<String>, q: &str) {
    let q = q.trim();
    if q.is_empty() {
        return;
    }
    list.retain(|x| x.to_lowercase() != q.to_lowercase());
    list.insert(0, q.chars().take(200).collect());
    list.truncate(SEARCHES);
}

impl App {
    /// Something found was opened. A program is remembered by its name, for a few letters of it say little later.
    pub fn searched(&mut self, h: &Hit) {
        if !self.st.cfg.search.history {
            return;
        }
        let q = if matches!(h.act, Act::Launch(_)) { h.title.clone() } else { self.st.draft(Field::Search).to_string() };
        recall(&mut self.st.searches, &q);
        self.unsaved.searches = true;
    }
    pub fn act(&mut self, a: Act, at: At) {
        // A menu is gone once something was chosen from it, except a box ticked: there may be more.
        // A second list opens where the first was, and the first where it had been.
        let first = self
            .shown
            .menu
            .as_ref()
            .filter(|p| {
                at.slot == Slot::Menu
                    && matches!((&p.what, &a), (What::Menu(Menu::Part(_) | Menu::Isle(_) | Menu::Charge | Menu::Clip), Act::Open(What::Menu(_))) | (_, Act::Open(What::Menu(Menu::Part(_)))))
            })
            .map(|p| (p.from.x, p.from.y));
        // Its list is beside it already.
        if at.slot == Slot::Menu && self.shown.side.as_ref().is_some_and(|p| matches!(&a, Act::Open(w) if *w == p.what)) {
            return;
        }
        if at.slot == Slot::Menu {
            self.end_beside();
        }
        if matches!(at.slot, Slot::Menu | Slot::Side) && !matches!(a, Act::Island(_)) {
            self.close_menu();
        }
        match a {
            Act::None | Act::Slide(_) | Act::Dial(_) | Act::ResizeStart(_) | Act::MoveSettings | Act::MovePanel | Act::ResizeShelf | Act::ResizeApps(_) => {}
            Act::MoveNotes => self.move_notes(!self.st.notes_aside(), at.monitor),
            // Only from the keyboard: the mouse drags it.
            Act::MoveShelf => self.set(|c| c.library.shelf_left ^= true),
            Act::WelcomeResources => {
                let mut saved = std::mem::take(&mut self.st.hidden_resources);
                self.set(|c| crate::views::welcome::toggle_resources(&mut c.bar, &mut saved));
                self.st.hidden_resources = saved;
            }
            Act::SettingsPart(i) => {
                self.st.settings_part = i;
                self.jump = Some(0.0);
                self.dirty |= topic::VIEW;
            }
            Act::SettingsRow(p, group, part, name) => {
                self.st.settings_folded = false;
                if group == Some(MORE) && !self.st.cfg.general.unfolded.contains(&p.name()) {
                    self.set(move |c| c.general.unfolded.push(p.name()));
                }
                self.open_page(p);
                if group.is_some() {
                    self.st.settings_group = group;
                }
                self.st.settings_part = part;
                self.st.settings_found = Some(name.clone());
                self.seek_row = Some(name);
                self.dirty |= topic::VIEW;
            }
            Act::Group(MORE) => {
                let Some(name) = self.st.settings_at.map(|p| p.name()) else { return };
                self.set(move |c| {
                    let v = &mut c.general.unfolded;
                    match v.iter().position(|x| *x == name) {
                        Some(i) => drop(v.remove(i)),
                        None => v.push(name.clone()),
                    }
                });
                self.dirty |= topic::VIEW;
            }
            Act::Group(n) => {
                self.st.settings_group = if self.st.settings_group == Some(n) { None } else { Some(n) };
                self.dirty |= topic::VIEW;
            }
            Act::Maps(find) => {
                self.expect();
                self.close(false);
                let at = self.st.cfg.weather.town.as_ref().map(|t| (t.lat, t.lon));
                crate::connect::places(self.st.cfg.search.maps.url(&find, at), &find);
            }
            // As a click on their icon would: the icon stays among the apps and brings them back as they were.
            Act::Minimize if self.st.settings_shown => self.act(Act::App(SETTINGS.into()), at),
            Act::Minimize => {}
            Act::Maximize => self.set(|c| c.general.settings_big = !c.general.settings_big),
            Act::Section(p, i, y) => {
                self.st.settings_folded = false;
                if self.panel() == Some(&What::Settings(p)) {
                    self.glide = Some(y);
                } else {
                    self.open_page(p);
                    self.jump = Some(y);
                }
                self.st.settings_section = Some(i);
                self.dirty |= topic::VIEW;
            }
            Act::FoldSettings => {
                self.st.settings_folded ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::Category(p) => self.open_page(p),
            Act::SettingsUp => {
                let keys = self.focus.is_some();
                self.settings_up(keys);
            }
            Act::TurnSettings => {
                self.focus_turn = self.focus.is_some();
                let looked = self.st.drafts.get(&Field::Settings).cloned();
                let (to, page) = self.st.settings_turned();
                self.set(|c| c.general.settings_nav = to);
                if let Some(p) = page {
                    self.open_page(p);
                    // What is looked for is still looked for.
                    if let Some(t) = looked {
                        self.st.drafts.insert(Field::Settings, t);
                    }
                }
                self.dirty |= topic::VIEW;
            }
            Act::Record(a) => self.record(if self.st.recording == a { None } else { a }),
            Act::Hold(exe) => {
                match self.st.held.iter().position(|e| *e == exe) {
                    Some(i) => {
                        self.st.held.remove(i);
                    }
                    None => {
                        self.st.held.insert(0, exe);
                        self.st.held.truncate(HELD_MOST);
                    }
                }
                self.st.ending = None;
                self.dirty |= topic::VIEW;
            }
            Act::CloseFind => {
                self.st.drafts.remove(&Field::Processes);
                self.set_field(None);
                self.dirty |= topic::EDIT | topic::VIEW;
            }
            Act::Open(What::Menu(m)) => {
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if matches!(at.slot, Slot::Bar(i) if self.panel().is_some_and(|p| grows_from(&self.st, p) != Some(i))) {
                    self.step_back();
                }
                let (x, y) = first.unwrap_or((at.x, at.y));
                self.open_menu(What::Menu(m), at.monitor, x, y)
            }
            // Pointing at the pill shows the screenshot; a click opens it to be drawn on, as a click on the
            // notification of Windows does.
            Act::Open(What::Shot) => {
                let path = self.st.shot.and_then(|s| Some(self.st.stash.get(s.id)?.face()?.to_string()));
                match path {
                    Some(p) => self.draw_on(p),
                    None => self.open_soft(What::Shot, at.monitor, at.from),
                }
            }
            // A page of a window pulled away opens in it.
            Act::Open(w) if matches!(at.slot, Slot::Loose(id) if self.loose(id).is_some_and(|l| page_of(&l.what, &w))) => {
                let Slot::Loose(id) = at.slot else { return };
                match self.loose_as(&w).filter(|i| *i != id) {
                    Some(other) => self.show_loose(other, w),
                    None => self.turn_loose(id, w),
                }
            }
            Act::Open(w) => {
                // The air opened from the weather stands where the weather stood, and the other way round.
                let same = self.shown.panel.as_ref().filter(|p| roams(&p.what) && page_of(&p.what, &w)).map(|p| p.from);
                let from = matches!(w, What::Windows(_)).then_some(at.from).or(same);
                self.open(w, Some(at.monitor), from)
            }
            // Its island takes it back.
            Act::Toggle(w) if self.loose_as(&w).is_some() => {
                if let Some(id) = self.loose_as(&w) {
                    self.close_loose(id)
                }
            }
            Act::Toggle(w) => {
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    let beside = matches!(w, What::Widget(smooth_core::config::Island::Apps) | What::Calendar | What::Clock | What::Layouts | What::Notes);
                    let from = (crate::overlay::floats(&self.st, &w) || beside).then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close if matches!(at.slot, Slot::Loose(_)) => {
                if let Slot::Loose(id) = at.slot {
                    self.close_loose(id)
                }
            }
            Act::Close if matches!(self.panel(), Some(What::Settings(_))) => self.close_settings(),
            Act::Close => self.close(true),

            // Our own settings, as a click on any app: put away when they are in front, else brought back as they were.
            Act::App(id) | Act::NewWindow(id) if id == SETTINGS => {
                if self.st.settings_shown {
                    self.poke(&id, Poke::Dip);
                    self.close(true)
                } else {
                    self.poke(&id, Poke::Hop(STEP));
                    // As they were left: at the tiles, or in one of them.
                    self.st.settings_into = self.st.settings_at.is_some() && !self.st.settings_home();
                    self.open(What::Settings(self.st.settings_at.unwrap_or(Page::General)), Some(at.monitor), None)
                }
            }
            Act::CloseApp(id) if id == SETTINGS => self.close_settings(),
            Act::App(id) => self.app(&id, at.monitor),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch_on(id, false, at.monitor),
            Act::Admin(id) => self.launch_on(id, true, at.monitor),
            Act::NewWindow(id) => self.launch_on(id, false, at.monitor),
            Act::Pin(id) => self.pin(id),
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| *p != id);
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::StartPin(id, on) => {
                let mut v = crate::views::start::pinned(&self.st);
                v.retain(|p| *p != id);
                if on {
                    v.push(id.clone());
                }
                self.set(|c| {
                    for f in &mut c.bar.start_folders {
                        f.apps.retain(|a| *a != id);
                    }
                    c.bar.start_pins = Some(v);
                });
                // Windows lets nobody but the person at its menu pin there, but unpinning it follows.
                if !on {
                    jobs::windows_start_unpin(id);
                }
            }
            Act::StartFront(id) => match self.st.cfg.bar.folder_of(&id) {
                Some(key) => self.set(|c| {
                    if let Some(f) = c.bar.folder_mut(&key) {
                        f.apps.retain(|a| *a != id);
                        f.apps.insert(0, id.clone());
                    }
                }),
                None => {
                    let mut v = crate::views::start::loose(&self.st);
                    v.retain(|p| *p != id);
                    v.insert(0, id);
                    self.set(|c| c.bar.set_loose(v));
                }
            },
            Act::StartFolder(key) => self.open_start_folder(key),
            Act::StartList(on) => self.set(move |c| c.bar.start_list = on),
            Act::AllTiles(on) => self.set(move |c| c.bar.all_tiles = on),
            Act::AllApps(on) => {
                (self.st.start_all, self.st.start_letters) = (on, false);
                self.dirty |= topic::SEARCH | topic::VIEW;
            }
            Act::Letters(on) => {
                self.st.start_letters = on;
                self.dirty |= topic::SEARCH | topic::VIEW;
            }
            // Back to the list, at that letter.
            Act::Letter(l) => {
                self.st.start_letters = false;
                self.jump = crate::views::start::letter_y(&self.st, l);
                self.dirty |= topic::SEARCH | topic::VIEW;
            }
            Act::StartEdit(on) => {
                if self.st.start_naming.is_some() {
                    self.set_field(Some(Field::Search));
                }
                self.st.start_edit = on;
                self.dirty |= topic::SEARCH | topic::VIEW;
            }
            Act::GroupAdd(app) => {
                let pinned = crate::views::start::pinned(&self.st);
                let mut key = None;
                self.set(|c| {
                    c.bar.start_pins.get_or_insert(pinned);
                    let name = format!("{} {}", tr("Group"), c.bar.groups().len() + 1);
                    key = c.bar.new_group(&name);
                    if let Some((k, a)) = key.as_ref().zip(app) {
                        c.bar.into_group(&a, k);
                    }
                });
                if let Some(k) = key {
                    (self.st.start_all, self.st.start_letters, self.st.start_edit) = (false, false, true);
                    if self.st.start_folder.is_some() {
                        self.open_start_folder(None);
                    }
                    self.name_group(k);
                }
            }
            Act::GroupInto(app, key) => {
                let pinned = crate::views::start::pinned(&self.st);
                self.set(|c| {
                    c.bar.start_pins.get_or_insert(pinned);
                    c.bar.into_group(&app, &key);
                });
                self.dirty |= topic::SEARCH;
            }
            Act::GroupColor(key, n) => {
                self.set(|c| {
                    if let Some(f) = c.bar.folder_mut(&key) {
                        f.color = n;
                    }
                });
                self.dirty |= topic::SEARCH | topic::VIEW;
            }
            Act::RenameFolder(key) if self.st.cfg.bar.is_group(&key) => self.name_group(key),
            Act::RenameFolder(key) => {
                self.open_start_folder(Some(key));
                if self.st.start_folder.is_some() {
                    self.set_field(Some(Field::Folder));
                    if let Some(t) = self.st.drafts.get_mut(&Field::Folder) {
                        t.select_all();
                    }
                }
            }
            Act::Ungroup(key) => {
                self.set(|c| {
                    let apps = c.bar.folder(&key).map(|f| f.apps.clone()).unwrap_or_default();
                    if let Some(p) = c.bar.start_pins.as_mut() {
                        if let Some(at) = p.iter().position(|x| *x == key) {
                            p.splice(at..=at, apps);
                        }
                    }
                });
                if self.st.start_folder.as_deref() == Some(key.as_str()) {
                    self.open_start_folder(None);
                }
            }
            Act::OutOfFolder(id) => {
                let Some(key) = self.st.cfg.bar.folder_of(&id) else { return };
                self.set(|c| {
                    if let Some(f) = c.bar.folder_mut(&key) {
                        f.apps.retain(|a| *a != id);
                    }
                    // Right after the folder it came from.
                    if let Some(p) = c.bar.start_pins.as_mut() {
                        let at = p.iter().position(|x| *x == key).map_or(p.len(), |i| i + 1);
                        p.insert(at, id.clone());
                    }
                });
                // A folder of one is no folder: then there is nothing left to show.
                if self.st.cfg.bar.folder(&key).is_none() {
                    self.open_start_folder(None);
                }
            }
            Act::Uninstall(id) => {
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::Hide(i) => self.hide_island(i),
            Act::Unhide => self.unhide_island(),
            Act::HideApp(id) => self.set(|c| {
                if !c.bar.hidden_apps.contains(&id) {
                    c.bar.hidden_apps.push(id);
                }
            }),
            Act::ShowApp(id) => self.set(|c| c.bar.hidden_apps.retain(|x| *x != id)),
            Act::ChooseIcon(id) => {
                self.close(false);
                jobs::choose_icon(&self.link, id);
            }
            Act::ExportProfiles(one) => {
                let mut list = self.st.cfg.profiles.saved.clone();
                for (i, p) in list.iter_mut().enumerate() {
                    p.name = crate::views::settings::profile_name(p, i);
                }
                if let Some(i) = one {
                    list = list.into_iter().skip(i).take(1).collect();
                }
                let Some(first) = list.first() else { return };
                let name = if one.is_some() { format!("Glide Island, {}", first.name) } else { "Glide Island".into() };
                // What Windows does not have in the name of a file.
                let name: String = name.chars().filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c)).collect();
                // The window for files would come up behind the settings.
                self.close(false);
                jobs::export_profiles(&self.link, format!("{}.toml", name.trim_end_matches(['.', ' '])), smooth_core::config::Profiles::export(&list));
            }
            Act::ImportProfiles => {
                self.close(false);
                jobs::import_profiles(&self.link);
            }
            Act::ChooseMe => {
                self.close(false);
                jobs::choose_me(&self.link);
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id, at.monitor) {
                    wins::close(h);
                }
            }
            Act::EndTask(id) => {
                let pids = self.st.task_processes(&id);
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::EndAsk(exe) => {
                self.st.ending = exe;
                self.dirty |= topic::STATS;
            }
            Act::EndExe(exe) => {
                self.st.ending = None;
                let pids = smooth_platform::stats::pids_of(&exe);
                let ended = pids.iter().filter(|p| wins::end_task(**p)).count();
                if ended == 0 && !pids.is_empty() {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&exe));
                } else {
                    self.st.top.retain(|p| p.exe != exe);
                    self.st.held.retain(|e| *e != exe);
                }
                self.dirty |= topic::STATS;
                self.later(Tick::Stats, 300);
            }
            Act::EndProcess(pid) => {
                if !wins::end_task(pid) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::Window(h) => {
                self.step_back();
                wins::activate(h);
            }
            Act::CloseWindow(h) => {
                wins::close(h);
                self.after(Tick::Windows, 200);
            }

            Act::Media(c) => {
                if c == media::Cmd::Toggle {
                    // Do not wait for the player to answer.
                    if let Some(t) = &mut self.st.track {
                        (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                        self.dirty |= topic::MEDIA;
                    }
                }
                if let Some(t) = &mut self.st.track {
                    match c {
                        media::Cmd::Shuffle(on) => t.shuffle = Some(on),
                        media::Cmd::Repeat(r) => t.repeat = Some(r),
                        media::Cmd::Seek(s) => (t.position, t.at) = (s, Instant::now()),
                        _ => {}
                    }
                    self.dirty |= topic::MEDIA;
                }
                let _ = self.to.media.send(c);
            }
            Act::Like(on) => {
                if let Some((service, windows)) = self.st.heart() {
                    self.st.liked = Some(on);
                    self.dirty |= topic::MEDIA;
                    let _ = self.to.heart.send(smooth_platform::heart::Ask { service, windows, want: Some(on) });
                }
            }
            Act::Lyrics => {
                self.set(|c| c.home.lyrics ^= true);
                self.dirty |= topic::MEDIA | topic::VIEW;
                self.later(Tick::Song, 0);
            }
            Act::StopwatchOpen => {
                self.close_dial(None);
                self.st.watch = true;
                self.dirty |= topic::VIEW;
            }
            Act::Stopwatch => {
                self.st.watch = false;
                self.st.stopwatch.get_or_insert_default().toggle(util::now_ms());
                self.stopwatch_changed();
            }
            Act::Lap => {
                if let Some(w) = &mut self.st.stopwatch {
                    w.lap(util::now_ms());
                }
                self.stopwatch_changed();
            }
            Act::StopwatchEnd => {
                self.st.stopwatch = None;
                self.stopwatch_changed();
            }
            Act::Timer(s) => self.timer(s, false),
            Act::Focus => self.timer(self.st.cfg.home.focus_minutes * 60, true),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    match t.paused.take() {
                        Some(left) => t.ends = Instant::now() + left,
                        None => t.paused = Some(t.left()),
                    }
                }
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Act::TimerStop => {
                self.st.timer = None;
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }

            Act::Planner(t) => {
                self.planner_tab(t);
                if !self.seen(&What::Planner) {
                    self.open(What::Planner, Some(at.monitor), None);
                }
            }
            Act::Jot(id) => self.open_jot(Some(id)),
            Act::JotNew => self.open_jot(None),
            Act::NoteOnBar(h) => self.note_on_bar(h),
            Act::BarNoteOpen(i) => self.open_bar_note(i, at),
            Act::NoteColor(i, n) => self.color_bar_note(i, n),
            Act::NoteName(i) => self.name_bar_note(i, at),
            Act::JotDelete(id) => self.delete_jot(id),
            Act::JotBack => self.jot_back(),
            Act::Finish(of, f) => self.set_finish(of, f),
            Act::FinishPick(of) => {
                let todo = if let For::Todo(i) = of { self.st.todos.get(i).map(|t| t.text.clone()) } else { None };
                self.picking = (self.st.dial, todo);
                crate::jobs::finish_program(&self.link, of);
            }
            Act::Stay => drop(self.stay()),
            Act::Desktop => {
                self.close(false);
                // Automatic checks leave the windows of the user alone.
                if !self.run.hands_off && !smooth_platform::taskbar::toggle_desktop() {
                    self.say(tr("Show desktop"), tr("That did not work"));
                }
            }
            Act::Alarm(m) => self.alarm(m),
            Act::DialClose => {
                self.st.watch = false;
                self.close_dial(None);
                self.dirty |= topic::VIEW;
            }
            Act::AlarmStop => {
                if !self.hush() {
                    self.st.alarm = None;
                    self.alarm_changed();
                }
            }
            Act::Player => self.player(),

            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Only(o) => self.narrow(o),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) => {
                let now = util::local_now();
                self.todo(i, |t| t.tick(now));
            }
            Act::TodoDelete(i) => self.delete_todo(i),
            Act::TodoOpen(i) => {
                if !self.seen(&What::Planner) {
                    self.st.planner = PlannerTab::Reminders;
                    self.open(What::Planner, Some(at.monitor), None);
                }
                self.open_todo(i);
            }
            Act::TodosIn(v) => self.show_todos(v),
            Act::TodoFlag(i) => self.todo(i, |t| t.flag ^= true),
            Act::TodoMove(i, l) => self.move_todo(i, l),
            Act::TodoEvery(i, e) => self.todo(i, |t| t.every = e),
            Act::TodoList(i, l) => self.todo(i, |t| t.list = l),
            Act::StepDone(i, k) => self.todo(i, |t| t.steps.iter_mut().skip(k).take(1).for_each(|s| s.done ^= true)),
            Act::StepDelete(i, k) => self.todo(i, |t| {
                if k < t.steps.len() {
                    t.steps.remove(k);
                }
            }),
            Act::ShelfName(list, was) => self.name_shelf(list, was),
            Act::ShelfDelete(list, name) => self.delete_shelf(list, &name),
            Act::ToldDone => self.told_done(),
            Act::Snooze => self.snooze(),
            Act::JotsIn(f) => self.show_jots(f),
            Act::JotFolder(id, f) => self.jot(id, |j| j.folder = f),
            Act::JotPin(id) => self.jot(id, |j| j.pinned ^= true),
            Act::JotLook(l) => self.jot_look(l),
            Act::SearchAgain(q) => {
                self.st.drafts.insert(Field::Search, TextBox::new(&q));
                self.set_field(Some(Field::Search));
                self.edited(Field::Search);
            }
            Act::SearchesClear => {
                self.st.searches.clear();
                self.unsaved.searches = true;
                self.dirty |= topic::VIEW | topic::SEARCH;
            }
            Act::JotList(c) => self.jot_list(c),
            Act::JotCheck(n) => self.jot_check(n),
            Act::JotPicture => crate::jobs::note_picture(&self.link, self.st.jot, None),
            Act::JotPictureDelete(id, p) => self.drop_picture(id, p),
            Act::Agent(id) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Thread(id.clone())) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                if let Some(link) = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::link(&r, &id)) {
                    self.act(Act::Url(link), at);
                }
            }
            Act::NoteOpen(id) => {
                let note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note)).cloned();
                self.dismiss(id);
                match note {
                    Some(notify::Note { link: Some(l), .. }) => self.act(Act::Url(l), at),
                    Some(n) if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
                    _ => {}
                }
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::NotesClear => {
                let _ = self.to.notes.send(notify::Cmd::Clear);
                self.st.notes.clear();
                self.st.toast = None;
                self.dirty |= topic::NOTES;
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy(&c.digits) {
                        let until = Instant::now() + Duration::from_millis(1800);
                        self.st.code = Some(Code { copied: true, until, ..c });
                        if let Some(t) = self.st.toast.as_mut().filter(|t| t.to == To::Code) {
                            t.until = until;
                        }
                        self.dirty |= topic::PILL | topic::NOTES;
                    }
                }
            }

            Act::Day(d) => {
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    self.searched(&h);
                    self.act(h.act, at);
                }
            }

            Act::Session(s) => {
                self.close(false);
                self.save();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                let _ = self.to.net.send(net::Cmd::WifiPower(on));
                if on {
                    self.after(Tick::Rescan, 0);
                }
                self.dirty |= topic::NET;
            }
            Act::RefreshWifi => self.after(Tick::Rescan, 0),
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                let _ = self.to.net.send(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::Connect(ssid, ask) => {
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                }
            }
            Act::Disconnect => {
                let _ = self.to.net.send(net::Cmd::Disconnect);
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::Input(id) => {
                self.st.sound.input.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Input(id));
                self.dirty |= topic::SOUND;
            }
            Act::MuteMic => {
                self.st.sound.mic_muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMic);
                self.dirty |= topic::SOUND;
            }
            Act::NextLayout => smooth_platform::keyboard::next(),
            Act::Language(i) => self.commit_language(i),
            Act::FindLanguage => self.find_language(),
            Act::LanguagePack(tag) => {
                self.expect();
                self.close(false);
                let said = [
                    tr("Windows is downloading the language pack. This can take a few minutes."),
                    tr("Done. It can be chosen in the language settings of Windows."),
                    tr("Windows could not install it:"),
                    tr("Press Enter to close"),
                ];
                util::thread("language pack", move || {
                    smooth_platform::keyboard::download_pack(&tag, said);
                });
            }
            Act::Layout(hkl) if self.panel() == Some(&What::Picker) => {
                self.st.layout_pick = Some(hkl);
                self.commit_pick();
            }
            Act::Layout(hkl) => {
                smooth_platform::keyboard::choose(hkl);
                self.st.layout_pick = None;
                // Chosen: the list has done its job.
                if self.panel() == Some(&What::Layouts) {
                    self.close(false);
                }
            }
            Act::Mixer => {
                self.st.mixer ^= true;
                self.hear(None);
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                    s.muted = on;
                }
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                self.dirty |= topic::SOUND;
            }
            Act::Mode(m) => {
                power::set_mode(m);
                self.st.mode = power::mode();
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                power::set_plan(id);
                self.st.plans = power::plans();
                self.st.mode = power::mode();
                self.dirty |= topic::POWER;
            }

            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),

            Act::Wallpaper(p) => util::thread("set wallpaper", move || {
                wallpaper::set(&p);
            }),
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::GamesTab(p) => {
                (self.st.games_tab, self.st.games_down) = (p, 0.0);
                self.dirty |= topic::VIEW;
            }
            Act::GameAdd => {
                self.close(false);
                crate::jobs::add_game(&self.link);
            }
            Act::GameCover(key) => {
                self.close(false);
                crate::jobs::game_cover(&self.link, key);
            }
            Act::GameRename(key) => {
                let name = self.st.cfg.library.own.iter().find(|g| g.path == key).map(|g| g.name.clone()).unwrap_or_default();
                self.st.drafts.insert(Field::GameName, TextBox::new(&name));
                self.set_field(Some(Field::GameName));
                self.st.game_rename = Some(key);
                self.dirty |= topic::VIEW;
            }
            Act::GameForget(key) => {
                self.st.game_times.remove(&key);
                self.unsaved.screen = true;
                self.set(|c| c.library.forget(&key));
            }
            Act::GamesHidden => {
                self.st.games_hidden ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::Clean => {
                use smooth_core::config::Litter;
                let c = self.st.cfg.cleaning.clone();
                let s = &mut self.st.clean;
                if s.busy {
                    return;
                }
                if !s.sure && Litter::ALL.iter().any(|l| l.dear() && c.has(*l)) {
                    s.sure = true;
                } else {
                    (s.busy, s.sure, s.gone) = (true, false, None);
                    crate::jobs::clean(&self.link, Some(c));
                }
                self.dirty |= topic::VIEW;
            }
            Act::CleanNot => {
                self.st.clean.sure = false;
                self.dirty |= topic::VIEW;
            }
            Act::Reset => {
                self.set_field(None);
                let fresh = self.st.cfg.fresh();
                if fresh == self.st.cfg {
                    // The copy of before stays: there is nothing new to keep.
                    return self.say(tr("Everything is at its default already"), "");
                }
                if self.st.cfg.save(&crate::app::file(crate::app::BEFORE_RESET)).is_err() {
                    return self.say(tr("Nothing was reset"), tr("The settings of now could not be saved"));
                }
                self.st.reset_kept = true;
                self.dirty |= topic::VIEW;
                self.set(|c| *c = fresh);
                self.drafts();
            }
            Act::ResetBack => {
                self.dirty |= topic::VIEW;
                self.set_field(None);
                let path = crate::app::file(crate::app::BEFORE_RESET);
                let Some(mut old) = smooth_core::config::Config::kept(&path) else {
                    self.st.reset_kept = path.exists();
                    return self.say(tr("The earlier settings could not be read"), "");
                };
                (old.general.updates, old.general.auto_update) = (self.st.cfg.general.updates, self.st.cfg.general.auto_update);
                self.set(|c| *c = old);
                self.drafts();
                // The copy goes only once what was in it is safely on the disk.
                if self.st.cfg.save(&crate::app::file("config.toml")).is_ok() {
                    let _ = std::fs::remove_file(&path);
                }
                self.st.reset_kept = path.exists();
            }
            Act::AirKey(window) => {
                self.expect();
                self.close(false);
                crate::connect::begin(&self.link, self.st.cfg.weather.town.as_ref(), window);
            }
            Act::AirOut => {
                self.set_field(None);
                self.set(|c| c.weather.air_key.clear());
                self.st.drafts.insert(Field::AirKey, TextBox::default());
                self.dirty |= topic::EDIT | topic::VIEW;
            }
            Act::AirMap => {
                self.expect();
                self.close(false);
                crate::connect::map(crate::connect::Map::Air, self.st.cfg.weather.town.as_ref());
            }
            Act::RainMap => {
                self.expect();
                self.close(false);
                crate::connect::map(crate::connect::Map::Rain, self.st.cfg.weather.town.as_ref());
            }
            Act::Policy => {
                if let Ok(page) = crate::policy::page() {
                    self.act(Act::Url(page), at);
                }
            }
            Act::Jump(t) => {
                if !self.run.hands_off {
                    smooth_platform::util::thread("jump", move || {
                        smooth_platform::util::run(&t.exe, &t.args, false);
                    });
                }
                self.close(false);
            }
            Act::Reliability => {
                self.expect();
                self.close(false);
                util::thread("reliability", || {
                    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
                    let perfmon = std::path::PathBuf::from(root).join(r"System32\perfmon.exe");
                    util::run(&perfmon.to_string_lossy(), "/rel", false);
                });
            }
            Act::Url(u) => {
                self.expect();
                self.close(false);
                util::thread("open", move || {
                    util::open(&u);
                });
            }
            // The settings stay: they are a window, and may be what the picture is for.
            Act::Snip => {
                self.clear_way();
                self.snip(Duration::from_millis(350));
            }
            Act::SnipIn(s) => {
                self.clear_way();
                self.later(Tick::Snip, s as u64 * 1000);
            }
            Act::Reveal(p) => {
                self.expect();
                self.close(false);
                util::thread("open", move || util::reveal(&p));
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    self.say(tr("Copied"), &t);
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Set(f) => self.set(|c| f(c)),
            Act::Autostart(on) => {
                if let Err(e) = crate::install::set_autostart(on) {
                    self.say(tr("That did not work"), &e.message());
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::FileMenu(on) => {
                self.set(|c| c.general.file_menu = on);
                if !self.run.trial && !self.run.hands_off {
                    if let Err(e) = crate::filemenu::set(on) {
                        self.say(tr("That did not work"), &e.message());
                    }
                }
            }
            Act::ClaudeSetup => {
                match crate::install::claude_setup() {
                    Ok(()) => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Err(e) => self.say(tr("That did not work"), &e),
                }
                self.st.claude_ready = crate::install::claude_ready();
                self.dirty |= topic::VIEW | topic::LIMITS;
            }
            Act::LookForUpdate => self.look_for_update(),
            Act::Update => {
                self.by_itself = false;
                self.fetch_update();
            }
            Act::ColorPicker => {
                self.close(false);
                crate::pick::colour(&self.link);
            }
            Act::Quit => self.quit(),
            Act::ToWindows => {
                crate::away::leave();
                self.quit();
            }
            Act::Island(i) => self.set(move |c| if c.bar.order.contains(&i) { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) }),
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.dedup();
                for p in pids {
                    wins::end(p);
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run("explorer.exe", "", false);
                }
            }),
        }
    }

    fn windows_of(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.st.windows_on(id, monitor).iter().map(|w| w.hwnd).collect()
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str, monitor: isize) {
        let w = self.windows_of(id, monitor);
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| self.st.wins.iter().any(|x| x.hwnd == w[i] && x.minimized));
        let Some(first) = w.first().copied() else {
            return self.launch_on(id.to_string(), false, monitor);
        };
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.step_back();
                self.poke(id, Poke::Dip);
                wins::minimize(w[i]);
            }
            Some(_) => {
                self.step_back();
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                wins::activate(*w.last().unwrap());
            }
            None => {
                self.step_back();
                self.poke(id, Poke::Hop(STEP));
                wins::activate(first);
            }
        }
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    fn show(&mut self, id: &str) {
        // On whatever screen it is.
        let all: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.hwnd).collect();
        let Some(w) = smooth_core::tasks::to_show(&all, self.st.active) else {
            return self.launch(id.to_string(), false);
        };
        self.step_back();
        self.poke(id, Poke::Hop(STEP));
        wins::activate(w);
    }
    /// The same, with its window on that screen if the user wants it so. Games choose theirs themselves.
    pub fn pin(&mut self, id: String) {
        let mut v = self.st.pins().to_vec();
        if !v.contains(&id) {
            v.push(id.clone());
        }
        // Pinning asks to see it, also when it was hidden from the bar before.
        self.set(|c| {
            c.bar.hidden_apps.retain(|x| *x != id);
            c.bar.pins = Some(v);
        });
    }
    fn launch_on(&mut self, id: String, admin: bool, monitor: isize) {
        let wanted = self.st.cfg.bar.open_here && !id.starts_with("steam:") && !id.contains("://");
        self.landing = wanted.then(|| crate::app::Landing { known: self.st.wins.iter().map(|w| w.hwnd).collect(), id: id.clone(), monitor, since: Instant::now() });
        self.launch(id, admin);
    }
    fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.step_back();
        self.starts(&id);
        util::thread("launch", move || {
            apps::launch(&id, admin);
        });
    }
    fn timer(&mut self, secs: i64, focus: bool) {
        let finish = self.chosen_finish(false);
        self.close_dial(Some(false));
        self.st.timer = Some(Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus, finish });
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    /// What was chosen for the end while the wheels of it are open. One set in another way has no such end.
    fn chosen_finish(&mut self, alarm: bool) -> smooth_core::store::Finish {
        if self.st.dial.is_some_and(|d| d.alarm == alarm) {
            std::mem::take(&mut self.st.finish)
        } else {
            Default::default()
        }
    }
    fn alarm(&mut self, minutes: i64) {
        let finish = self.chosen_finish(true);
        self.close_dial(Some(true));
        let now = util::local_now();
        self.st.alarm = Some(smooth_core::store::Alarm { finish, ..smooth_core::store::Alarm::next(now, minutes) });
        self.alarm_changed();
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    /// The program the music comes from, brought forward; started again when it has no window any more.
    fn player(&mut self) {
        let Some(from) = self.st.track.as_ref().map(|t| t.app.clone()).filter(|a| !a.is_empty()) else { return };
        let st = &self.st;
        let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
        let id = smooth_core::tasks::media_owner(&from, windows).map(str::to_string).or_else(|| {
            let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
            smooth_core::tasks::match_app(&from, &from, &apps).map(|i| st.apps[i].id.clone())
        });
        if let Some(id) = id {
            self.show(&id);
        }
    }
    /// Off the bar, with a few seconds to think better of it.
    fn hide_island(&mut self, i: Island) {
        let Some(at) = self.st.cfg.bar.order.iter().position(|o| *o == i) else { return };
        self.set(move |c| c.bar.order.retain(|o| *o != i));
        // What stops a shutdown or an alarm stays in sight.
        if !self.st.cfg.alerts.hiding || self.st.leaving.is_some() || self.st.ringing.is_some() {
            return;
        }
        self.st.hidden = Some((i, at, Instant::now() + HIDDEN));
        self.tell_hidden();
        crate::uia::announce(self, &self.st.toast.as_ref().map(|t| format!("{} {}", t.note.title, t.note.body)).unwrap_or_default());
    }
    /// Another second of the time to bring it back.
    pub fn tell_hidden(&mut self) {
        let Some((i, _, end)) = self.st.hidden else { return };
        let left = end.saturating_duration_since(Instant::now());
        // Something else is told by now, or it was dismissed.
        let first = left.as_millis() + 500 > HIDDEN.as_millis();
        if left.is_zero() || !first && self.st.toast.as_ref().is_none_or(|t| t.to != To::Hidden) {
            return;
        }
        let title = tr("Hidden: {}").replace("{}", &self.st.isle_name(i));
        let back = self.st.way_back(i);
        self.tell(&title, &back, To::Hidden, left);
        // Just past the full second, for the next number.
        self.later(Tick::Hidden, (left.as_millis() as u64 - 1) % 1000 + 1);
    }
    /// Back to where it was among the others.
    fn unhide_island(&mut self) {
        self.dismiss(0);
        let Some((i, at, _)) = self.st.hidden.take() else { return };
        self.set(move |c| {
            if !c.bar.order.contains(&i) {
                c.bar.order.insert(at.min(c.bar.order.len()), i);
            }
        });
    }
    fn dismiss(&mut self, id: u32) {
        if id == 0 {
            self.hush();
            self.stay();
        }
        if id != 0 {
            let _ = self.to.notes.send(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
        }
        if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
            self.st.toast = None;
        }
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            let x = screen.m.x + (at.x * screen.scale).round() as i32;
            let y = screen.m.y + (at.y * screen.scale).round() as i32;
            // Some programs open their menu with the left button too.
            if c == tray::Click::Right || self.shown.panel.is_none() {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            }
            if c == tray::Click::Right {
                self.begin_beside(&t, at, (x, y));
            }
            tray::click(&t, c, x, y);
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    pub fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Search | Field::Filter | Field::Clips | Field::Language | Field::Processes | Field::Jot => {}
            Field::Jots => {
                if let Some(id) = crate::views::planner::jots(&self.st).first().copied() {
                    self.open_jot(Some(id));
                }
            }
            Field::Remind => {
                if self.add_reminder(&text) {
                    clear(self);
                }
            }
            Field::TodoText => self.commit_field(),
            Field::TodoWhen => {
                self.commit_field();
                clear(self);
            }
            Field::Step => {
                if let Some(i) = self.st.todo.filter(|_| !text.is_empty()) {
                    self.todo(i, |t| t.steps.push(smooth_core::store::Step { text, done: false }));
                    clear(self);
                }
            }
            Field::Shelf => self.set_field(self.home_field()),
            Field::Settings => {
                let first = self.front().and_then(|(n, slot)| self.screens[n].surface(slot)?.page.found());
                if let Some(a) = first {
                    self.act(a, self.keyboard());
                }
            }
            Field::Games => {
                let first = crate::views::games::first(&self.st);
                if let Some(id) = first.filter(|_| !text.is_empty()) {
                    self.act(Act::App(id), self.keyboard());
                }
            }
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                let Some(e) = quickadd::parse(&text, today) else { return };
                // On another day's page a day has to be named only to mean a different one.
                let day = if f == Field::Agenda && e.day == today { self.st.day } else { e.day };
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo::new(&e.title, day));
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)), timed: m.is_some() });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                    }
                }
                clear(self);
            }
            // The calendar by the clock: with a time it is an event, without one a task for that day.
            Field::Plan => {
                let today = self.st.today();
                let Some(e) = quickadd::parse(&text, today) else { return };
                let day = crate::views::calendar::day_for(self.st.day, today, e.day);
                match e.minutes {
                    None => {
                        self.st.todos.push(Todo::new(&e.title, day));
                        self.todos_changed();
                    }
                    Some(m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m), timed: true });
                        self.events_changed();
                    }
                }
                self.st.day = day;
                clear(self);
            }
            Field::Timer => {
                let turned = self.st.dial.filter(|d| !d.alarm && text.is_empty() && d.secs() > 0).map(|d| d.secs());
                if let Some(s) = quickadd::duration(&text).or(turned) {
                    clear(self);
                    self.set_field(None);
                    self.timer(s, false);
                }
            }
            Field::Alarm => {
                let turned = self.st.dial.filter(|d| d.alarm && text.is_empty()).map(|d| d.secs() / 60);
                if let Some(m) = quickadd::clock(&text).or(turned) {
                    clear(self);
                    self.set_field(None);
                    self.alarm(m);
                }
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string())));
                }
                clear(self);
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                let url = text.replacen("webcal://", "https://", 1);
                if url.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if url.starts_with("https://") {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                }
            }
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.ai.sources.contains(&from) {
                            c.ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("There is no such file"), &from);
                }
            }
            Field::Name | Field::Font | Field::Github | Field::AirKey | Field::LookName | Field::ProfileName => self.set_field(None),
            Field::Folder => self.set_field(Some(Field::Search)),
            Field::GameName => self.set_field(Some(Field::Games)),
        }
    }
    /// Show what is in a folder of Start, or the pins again; a new name typed for the last one is kept.
    pub fn open_start_folder(&mut self, key: Option<String>) {
        if self.st.field == Some(Field::Folder) {
            self.set_field(Some(Field::Search));
        }
        let name = key.as_deref().and_then(|k| self.st.cfg.bar.folder(k)).map(|f| crate::views::start::folder_name(f).to_string());
        self.st.start_folder = key.filter(|_| name.is_some());
        self.st.drafts.insert(Field::Folder, TextBox::new(&name.unwrap_or_default()));
        self.dirty |= topic::SEARCH | topic::EDIT | topic::VIEW;
    }
    /// The name of a group of Start is typed right on its plate.
    fn name_group(&mut self, key: String) {
        let Some(name) = self.st.cfg.bar.folder(&key).map(|f| f.name.clone()) else { return };
        // The name of another one is kept first.
        if self.st.field == Some(Field::Folder) {
            self.set_field(Some(Field::Search));
        }
        self.st.start_naming = Some(key);
        self.st.drafts.insert(Field::Folder, TextBox::new(&name));
        self.set_field(Some(Field::Folder));
        if let Some(t) = self.st.drafts.get_mut(&Field::Folder) {
            t.select_all();
        }
        self.dirty |= topic::SEARCH | topic::EDIT | topic::VIEW;
    }
    fn commit_folder_name(&mut self, name: String) {
        self.dirty |= topic::SEARCH;
        let Some(key) = self.st.start_naming.take().or(self.st.start_folder.clone()) else { return };
        self.set(|c| {
            if let Some(f) = c.bar.folder_mut(&key) {
                f.name = name;
            }
        });
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::Name => self.set(|c| c.general.name = t),
            Field::Font => self.set(|c| c.look.font = t),
            Field::LookName => self.set(|c| {
                let l = &mut c.look.liquid;
                l.names.resize(l.saved.len(), String::new());
                if let Some(n) = l.slot.and_then(|s| l.names.get_mut(s)) {
                    *n = smooth_core::config::clip_name(&t);
                }
            }),
            Field::ProfileName => self.set(|c| {
                if let Some(p) = c.profiles.on.and_then(|i| c.profiles.saved.get_mut(i)) {
                    p.name = smooth_core::config::clip_name(&t);
                }
            }),
            Field::Folder => self.commit_folder_name(t),
            Field::Shelf => self.shelf_named(&t),
            Field::TodoText => {
                if let Some(i) = self.st.todo.filter(|i| !t.is_empty() && self.st.todos.get(*i).is_some_and(|x| x.text != t)) {
                    self.todo(i, |x| x.text = t);
                }
            }
            Field::TodoWhen => {
                let to = smooth_core::quickadd::when(&t, util::local_now());
                if let (Some(i), Some((day, at))) = (self.st.todo, to) {
                    self.todo(i, |x| x.move_to(day, at));
                }
            }
            Field::GameName => {
                self.dirty |= topic::VIEW;
                let Some(key) = self.st.game_rename.take().filter(|_| !t.is_empty()) else { return };
                self.set(|c| {
                    if let Some(g) = c.library.own.iter_mut().find(|g| g.path == key) {
                        g.name = t;
                    }
                });
            }
            Field::AirKey => self.set(|c| c.weather.air_key = t),
            Field::Github => {
                // A pasted address of the profile is fine too.
                let name = t.trim_end_matches('/').rsplit(['/', '@']).next().unwrap_or("").to_string();
                self.set(|c| c.feeds.github = name)
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(smooth_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            self.keep(StashKind::Text(hex.clone()));
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        let n = self.st.todos.len();
        // The done ones can be looked at for a while.
        self.st.todos.retain(|t| !(t.done && t.day < today.add(-30)));
        if self.st.todos.len() != n {
            self.places_changed();
        }
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_search_is_remembered_once_and_the_latest_comes_first() {
        let mut v = vec![];
        for q in ["steam", " figma ", "", "Steam"] {
            super::recall(&mut v, q);
        }
        assert_eq!(v, ["Steam", "figma"]);
        (0..100).for_each(|n| super::recall(&mut v, &n.to_string()));
        assert_eq!((v.len(), v[0].as_str()), (super::SEARCHES, "99"));
    }
}
