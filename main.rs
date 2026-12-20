#![cfg_attr(windows, windows_subsystem = "windows")]
use std::{
    io::{self, prelude::*},
    process::{Command, Stdio},
    time::Duration,
};
#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn SetCursorPos(x: i32, y: i32) -> i32;
    fn GetAsyncKeyState(v: i32) -> i16;
}
fn open(s: &str) -> io::Result<()> {
    #[cfg(windows)]
    let mut c = Command::new("rundll32.exe");
    #[cfg(windows)]
    c.arg("url.dll,FileProtocolHandler");
    #[cfg(not(windows))]
    let mut c = Command::new("xdg-open");
    c.arg(s).spawn()?;
    Ok(())
}
fn act(s: &str) -> Result<String, String> {
    let a: Vec<_> = s.split_whitespace().collect();
    match a.as_slice() {
        ["calc"] | ["editor"] => {
            let apps: &[&str] = match (cfg!(windows), s == "calc") {
                (true, true) => &["calc.exe"],
                (true, false) => &["notepad.exe"],
                (false, true) => &["gnome-calculator", "kcalc", "galculator"],
                _ => &["gnome-text-editor", "gedit", "kate", "mousepad"],
            };
            if !apps.iter().any(|p| Command::new(p).spawn().is_ok()) {
                return Err("Нет приложения".into());
            }
        }
        ["browser"] => return open_browser(),
        ["files"] => {
            #[cfg(windows)]
            Command::new("explorer.exe")
                .spawn()
                .map_err(|e| e.to_string())?;
            #[cfg(not(windows))]
            open("/").map_err(|e| e.to_string())?;
        }
        ["search", q]
            if q.len() < 3000
                && q.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"%-_.~".contains(&b)) =>
        {
            open(&format!("https://www.google.com/search?q={q}")).map_err(|e| e.to_string())?
        }
        ["move", x, y] => {
            let num = |n: &str| {
                n.parse::<u16>()
                    .ok()
                    .filter(|v| *v <= 16000)
                    .ok_or("Координаты от 0 до 16000")
            };
            let (x, y) = (num(x)?, num(y)?);
            #[cfg(windows)]
            unsafe {
                if [1, 2, 4, 5, 6].iter().any(|k| GetAsyncKeyState(*k) < 0) {
                    return Err("Отпустите кнопки мыши".into());
                }
                if SetCursorPos(x.into(), y.into()) == 0 {
                    return Err("Ошибка мыши".into());
                }
            }
            #[cfg(not(windows))]
            {
                if std::env::var("XDG_SESSION_TYPE").unwrap_or_default() == "wayland" {
                    return Err("Нужен X11".into());
                }
                let mut c = Command::new("xdotool");
                c.arg("mousemove").arg(x.to_string()).arg(y.to_string());

                if !c.status().map_err(|_| "Установите xdotool")?.success() {
                    return Err("Ошибка X11".into());
                }
            }
        }
        _ => return Err("Неизвестная команда".into()),
    }
    Ok("Команда отправлена".into())
}
#[test]
fn reject() {
    for s in ["shell", "click -1 3", "move 1 20000", "search x&y"] {
        assert!(act(s).is_err())
    }
}

use eframe::egui::{self, Color32, RichText};
fn plan(s: &str) -> Result<Vec<(String, String)>, String> {
    let mut list = vec![];
    for line in s
        .trim()
        .trim_end_matches('.')
        .split(|c| c == ';' || c == '\n')
    {
        let t = line.trim().to_lowercase();
        let t = t.strip_prefix("открой ").unwrap_or(&t);
        let a: Vec<_> = t.split_whitespace().collect();
        let (label, cmd) = match a.as_slice() {
            ["браузер" | "browser"] => ("Браузер".into(), "browser".into()),
            ["калькулятор" | "calc"] => ("Калькулятор".into(), "calc".into()),
            ["блокнот" | "редактор" | "editor"] => {
                ("Текстовый редактор".into(), "editor".into())
            }
            ["файлы" | "проводник" | "files"] => {
                ("Файловый менеджер".into(), "files".into())
            }
            ["найди" | "search", q @ ..] if !q.is_empty() => {
                let q = q.join(" ");
                let enc: String = q.bytes().map(|b| format!("%{b:02X}")).collect();
                (format!("Google • {q}"), format!("search {enc}"))
            }
            [op @ ("курсор" | "клик" | "click" | "move"), x, y] => {
                let click = matches!(*op, "клик" | "click");
                let x = x.parse::<u16>().map_err(|_| "Нужно число X")?;
                let y = y.parse::<u16>().map_err(|_| "Нужно число Y")?;
                (
                    format!(
                        "{}  ({x}, {y})",
                        if click {
                            "Левый клик"
                        } else {
                            "Курсор"
                        }
                    ),
                    format!("{} {x} {y}", if click { "click" } else { "move" }),
                )
            }
            _ => return Err("Нет подходящей команды. Проверьте примеры.".into()),
        };
        list.push((label, cmd));
    }
    if list.len() > 8 {
        return Err("До 8 действий".into());
    }
    Ok(list)
}
include!("desktop.rs");
include!("voice.rs");
#[test]
fn russian() {
    assert_eq!(
        plan("Открой блокнот; курсор 10 20").unwrap()[1].1,
        "move 10 20"
    );
    assert!(plan("calc; shell").is_err());
}

include!("core.rs");
include!("window.rs");
include!("recovery.rs");
include!("flow.rs");
include!("appearance.rs");
include!("brand.rs");
impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.draw(ui);
    }
}
include!("chat_ui.rs");
fn main() -> eframe::Result {
    #[cfg(windows)]
    {
        let dir = speech::data_root();
        let _ = fs::create_dir_all(&dir);
        let _ = std::env::set_current_dir(dir);
    }
    #[cfg(not(windows))]
    let _ = std::env::set_current_dir(root());
    #[cfg(windows)]
    if std::env::args().nth(1).as_deref() == Some("--check-pcm") {
        let input = std::env::args_os().nth(2).expect("PCM fixture");
        let bytes = fs::read(input).expect("read PCM");
        let samples = bytes.chunks_exact(2).map(|p| i16::from_le_bytes([p[0],p[1]])).collect::<Vec<_>>();
        let result = speech::segment(&samples).and_then(|audio|speech::whisper(&audio)).unwrap_or_else(|e| format!("ERROR {e}"));
        fs::write(root().join("speech-test.txt"),result).expect("write test result");
        return Ok(());
    }
    #[cfg(windows)]
    if std::env::args().nth(1).as_deref() == Some("--check-voice") {
        if let Err(e) = speech::check() {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return Ok(());
    }
    let size = initial_size();
    let opt = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(egui::IconData {
                rgba: ICON_PIXELS.to_vec(),
                width: 128,
                height: 128,
            })
            .with_inner_size(size)
            .with_min_inner_size([size[0].min(800.), size[1].min(480.)]),
        ..Default::default()
    };
    eframe::run_native(
        "Playing with Fire",
        opt,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            let mut app = App {
                chats: vec![Chat::default()],
                mode: 1,
                ..Default::default()
            };
            app.prefs.light =
                fs::read_to_string(root().join("orbit-theme.txt")).unwrap_or_default() == "light";
            app.theme(&cc.egui_ctx);
            app.apps = catalog();
            app.link.lock().unwrap().reset();
            if listen(app.link.clone()).is_err() {
                app.status = "Порт 18765 занят. Закройте второй Playing with Fire.".into()
            }
            Ok(Box::new(app))
        }),
    )
}
#[test]
fn codec() {
    assert_eq!(compile("M 400 300").unwrap(), [4, 144, 1, 44, 1]);
    for s in ["M 0 0", "C 23 45", "A", "B", "E", "F", "S тест"] {
        assert_eq!(
            plan(&decode(&compile(s).unwrap()).unwrap()).unwrap().len(),
            1
        )
    }
    for s in ["C 1 1;A", "M 1 2\nE", "C -1 0", "C 16001 0", "shell"] {
        assert!(compile(s).is_err())
    }
}
#[test]
fn pairing() {
    let mut l = Link::default();
    l.reset();
    assert_eq!(l.route("/pair", "bad\nGemini"), "DENIED");
    let k = l.route("/pair", &format!("{}\nGemini", l.code));
    l.request = "q".into();
    l.id = "a".into();
    let d = format!("{k}\nGemini");
    assert_eq!(l.route("/poll", &d), "a\nq");
    assert_eq!(l.route("/poll", &d), "WAIT");
    l.route("/reply", &format!("{d}\nb\nE"));
    assert!(l.answer.is_none());
    l.route("/reply", &format!("{d}\na\nA"));
    assert_eq!(l.answer.unwrap(), "A")
}
#[test]
fn fast() {
    assert_eq!(plan("Открой браузер").unwrap()[0].1, "browser")
}
