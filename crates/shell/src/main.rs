#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod acts;
mod app;
mod away;
mod clips;
mod connect;
mod drop;
mod filemenu;
mod flow;
mod fuse;
mod guard;
mod icons;
mod input;
mod install;
mod jobs;
mod layout;
mod logo;
mod loose;
mod loupe;
mod overlay;
mod pick;
mod planner;
mod policy;
mod render;
mod search;
mod sign;
mod snip;
mod state;
mod surface;
mod take;
mod ui;
mod uia;
mod update;
mod views;
mod win;

use smooth_platform::{taskbar, util};
use std::time::{Duration, Instant};
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows::Win32::UI::HiDpi::*;

const HELP: &str = "glide-island [option]
  (nothing)     start, or open the settings of the running copy
  --try         start beside the Windows taskbar: nothing is hidden, no keys are taken
  --quit        end the running copy
  --restore     bring the Windows taskbar back
  --tray        an icon by the Windows clock that brings Glide Island back
  --install     copy to your programs, with a shortcut
  --uninstall   remove that copy
  --version";

/// How long to wait for Explorer where there is nothing else to do.
const PATIENCE: Duration = Duration::from_secs(2);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map_or("", |s| s.as_str());
    let first = arg(0);
    if matches!(
        first,
        "--render"
            | "--check-glass"
            | "--check-tasks"
            | "--check-charge"
            | "--check-worn"
            | "--check-icon"
            | "--check-snip"
            | "--check-text"
            | "--check-clean"
            | "--shot"
            | "--help"
            | "-h"
            | "/?"
            | "--version"
    ) {
        // A program without a console can still write to the one it was started from.
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
    let end = |r: windows::core::Result<()>| {
        if let Err(e) = r {
            install::failed(&e);
            std::process::exit(1);
        }
    };
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    smooth_core::i18n::set_lang(util::system_look().lang);
    match first {
        "" | "--try" => run(first == "--try", false),
        // Signing in: a task comes first, and the entry for programs that start with Windows long after it.
        install::EARLY if !install::autostart() => {}
        install::EARLY | install::LATE => run(false, true),
        "--render" => {
            if let Err(e) = render::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        "--shot" => {
            if let Err(e) = render::shot(if arg(1).is_empty() { "shot.png" } else { arg(1) }, arg(2) == "window") {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        "--check-glass" => {
            if let Err(e) = render::check_glass(arg(1)) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        "--check-tasks" => render::check_tasks(),
        "--check-charge" => render::check_charge(),
        "--check-worn" => render::check_worn(arg(1)),
        "--check-icon" => render::check_icon(arg(1), arg(2)),
        "--snip" => {
            keep_crashes("snip-crash.txt");
            if let Err(e) = snip::run(args.get(1).map(String::as_str)) {
                install::failed(&e);
                std::process::exit(1);
            }
        }
        "--check-snip" => {
            if let Err(e) = snip::check(arg(1), arg(2), arg(3), arg(4)) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        // The text in a picture file, as the screenshot tool reads it.
        "--check-text" => match on_worker(arg(1), |p| smooth_platform::image::load(p, 0).and_then(|p| smooth_platform::ocr::read(&p))) {
            Ok(w) => println!("{}", smooth_core::reading::text(&w)),
            Err(e) => println!("{e}"),
        },
        "--check-pointer" => print!("{}", smooth_platform::shake::check()),
        "--check-loupe" => {
            if let Err(e) = loupe::check(if arg(1).is_empty() { "loupe.png" } else { arg(1) }, arg(2).parse().unwrap_or(3.0)) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        // Only looks: nothing is cleared.
        "--check-clean" => println!("{:?}", smooth_platform::clean::look()),
        filemenu::FLAG => filemenu::leave(arg(1)),
        "--guard" => guard::detach(arg(1).parse().unwrap_or(0)),
        "--watch" => guard::watch(arg(1).parse().unwrap_or(0)),
        taskbar::PLACE => taskbar::place(&args[1..]),
        "--handover" => update::hand_over(arg(1).parse().unwrap_or(0), arg(2), &args[3.min(args.len())..]),
        "--restore" => taskbar::restore(),
        "--tray" => away::run(),
        "--iqair" => std::process::exit(connect::run()),
        "--air-map" => std::process::exit(connect::run_map(connect::Map::Air, "")),
        "--rain-map" => std::process::exit(connect::run_map(connect::Map::Rain, "")),
        "--maps" => std::process::exit(connect::run_map(connect::Map::Places, arg(1))),
        "--quit" => {
            // Come back only when it is gone, so that whatever follows can start a new one.
            if let Some(pid) = win::call(win::Call::Quit) {
                guard::ended(pid, Duration::from_secs(10));
            }
        }
        "--install" => end(install::install()),
        "--uninstall" => end(install::uninstall()),
        "--claude-statusline" => install::claude_line(),
        "--version" => println!("{} {}", smooth_core::APP, env!("CARGO_PKG_VERSION")),
        "--help" | "-h" | "/?" => println!("{HELP}"),
        other => {
            eprintln!("unknown option: {other}\n{HELP}");
            std::process::exit(2);
        }
    }
    views::flags::forget();
}

/// Windows reads pictures and text only for threads that have asked for COM.
fn on_worker<T: Send + 'static>(arg: &str, f: impl FnOnce(&str) -> T + Send + 'static) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    let arg = arg.to_string();
    util::thread("check", move || drop(tx.send(f(&arg))));
    rx.recv().expect("the worker ends with an answer")
}

/// Write down what went wrong, for a program that ends by itself.
fn keep_crashes(name: &'static str) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        let text = format!("{} {}\n{p}\n{}\n", smooth_core::APP, env!("CARGO_PKG_VERSION"), std::backtrace::Backtrace::force_capture());
        let _ = std::fs::write(util::data_dir().join(name), text);
        before(p);
    }));
}

fn run(trial: bool, signing_in: bool) {
    let since = Instant::now();
    while !guard::alone() {
        // The task was faster, and nobody asked for the settings.
        if signing_in {
            return;
        }
        // The other copy may be about to end. Then this one takes its place.
        match win::call(win::Call::Show) {
            Some(pid) if !guard::ended(pid, Duration::from_millis(1500)) => return,
            _ if since.elapsed() > Duration::from_secs(5) => return,
            _ => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    let var = |k: &str| std::env::var(k).ok();
    let screens = var("SMOOTH_SCREEN").map_or(0, |s| s.split(',').filter_map(|n| n.trim().parse::<u32>().ok()).filter(|n| *n < 32).fold(0, |bits, n| bits | 1 << n));
    let how = app::Run { trial, hands_off: var("SMOOTH_TEST").is_some(), screens, signing_in: signing_in.then_some(since) };
    if signing_in {
        // Before Windows has a taskbar there is nothing to take over, and a tray of ours would be in its way.
        util::thread("fonts", || {
            let _ = smooth_compose::Gfx::fonts();
        });
        taskbar::wait_for(Duration::from_secs(60));
        let _ =
            std::fs::write(util::data_dir().join("startup.txt"), format!("started {}\nwaited for the taskbar {} ms\n", util::now() - since.elapsed().as_secs() as i64, since.elapsed().as_millis()));
    }
    if !trial {
        // A copy that did not end properly may have left the taskbar hidden. At signing in it is about to be hidden anyway.
        if !signing_in {
            taskbar::give_back(PATIENCE);
        }
        guard::start();
        if !how.hands_off && var("SMOOTH_HOME").is_none() {
            install::adopt_autostart();
            install::hurry_autostart();
            let on = smooth_core::config::Config::load(&util::data_dir().join("config.toml")).general.file_menu;
            let _ = filemenu::set(on);
        }
    }
    keep_crashes("crash.txt");
    match std::panic::catch_unwind(|| app::start(how)) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            taskbar::give_back(PATIENCE);
            install::failed(&e);
            std::process::exit(1);
        }
        Err(_) => {
            taskbar::give_back(PATIENCE);
            std::process::exit(guard::PANIC as i32);
        }
    }
}
