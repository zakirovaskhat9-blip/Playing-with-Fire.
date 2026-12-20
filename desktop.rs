use std::path::{Path, PathBuf};
#[derive(Clone, Debug)]
struct DesktopApp {
    label: String,
    code: String,
    path: Option<PathBuf>,
}
fn norm(t: &str) -> String {
    t.to_lowercase()
        .replace('ё', "е")
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}
fn alias(t: &str) -> String {
    let s = norm(t);
    match s.as_str() {
        "notepad" => "блокнот",
        "калкулятор" | "колкулятор" | "колькулятор" | "calculator" => "калькулятор",
        "browser" | "webbrowser" | "defaultbrowser" | "thebrowser" | "thedefaultbrowser" |
        "браузерпоумолчанию" | "веббраузер" | "интернет" |
        "броузер" | "мойбраузер" | "интернетбраузер" | "любойбраузер" => "браузер",
        "эдж" | "майкрософтэдж" => "microsoftedge",
        "яндексбраузер" | "яндекс" => "yandexbrowser",
        "опера" => "opera",
        "fileexplorer" => "файлы",
        "settings" => "параметры",
        "edge" => "microsoftedge",
        "телеграм" | "телега" | "телеграмм" | "telegramdesktop" => {
            "telegram"
        }
        "дискорд" => "discord",
        "стим" => "steam",
        "файрфокс" | "фаерфокс" | "мазила" | "мозила" | "mozillafirefox" => {
            "firefox"
        }
        "гуглхром" | "хром" | "chrome" => "googlechrome",
        "брейв" => "brave",
        "проводник" | "папку" | "проводниквиндовс" => "файлы",
        "пейнт" => "paint",
        "блокнотик" => "блокнот",
        "калькуляторвиндовс" => "калькулятор",
        "обс" => "obsstudio",
        "спотифай" => "spotify",
        "вс код" | "вскод" | "vscode" => "visualstudiocode",
        "ворд" => "word",
        "эксель" => "excel",
        "настройки" => "параметры",
        _ => return s,
    }
    .into()
}
fn shortcuts(p: &Path, d: u8, v: &mut Vec<DesktopApp>) {
    if d > 5 {
        return;
    }
    if let Ok(items) = p.read_dir() {
        for item in items.flatten() {
            let path = item.path();
            let Ok(kind) = item.file_type() else { continue };
            if kind.is_dir() {
                shortcuts(&path, d + 1, v);
                continue;
            }
            if !kind.is_file() || path.extension().and_then(|e| e.to_str()) != Some("lnk") {
                continue;
            }
            let label = path.file_stem().unwrap().to_string_lossy().to_string();
            let n = norm(&label);
            if [
                "uninstall",
                "удал",
                "деинстал",
                "install",
                "setup",
                "powershell",
                "терминал",
                "terminal",
                "команднаястрока",
                "commandprompt",
                "помощь",
                "справка",
                "help",
                "reset",
                "remove",
            ]
            .iter()
            .any(|k| n.contains(k))
            {
                continue;
            }
            v.push(DesktopApp {
                label,
                code: "".into(),
                path: Some(path),
            });
        }
    }
}
fn catalog() -> Vec<DesktopApp> {
    let mut v = vec![];
    for (label, code) in [
        ("Калькулятор", "calc"),
        ("Блокнот", "editor"),
        ("Файлы", "files"),
        ("Браузер", "browser"),
    ] {
        v.push(DesktopApp {
            label: label.into(),
            code: code.into(),
            path: None,
        })
    }
    #[cfg(windows)]
    {
        for (label, code) in [
            ("Параметры", "ms-settings:"),
            ("Paint", "mspaint.exe"),
            ("Диспетчер задач", "taskmgr.exe"),
        ] {
            v.push(DesktopApp {
                label: label.into(),
                code: code.into(),
                path: None,
            })
        }
        for key in ["APPDATA", "ProgramData"] {
            if let Some(p) = std::env::var_os(key) {
                shortcuts(
                    &PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs"),
                    0,
                    &mut v,
                )
            }
        }
    }
    #[cfg(not(windows))]
    for (n, c) in [
        ("Telegram", "telegram-desktop"),
        ("Firefox", "firefox"),
        ("Discord", "discord"),
        ("Google Chrome", "google-chrome"),
        ("Steam", "steam"),
        ("Visual Studio Code", "code"),
    ] {
        v.push(DesktopApp {
            label: n.into(),
            code: c.into(),
            path: None,
        })
    }
    #[cfg(windows)]
    for key in ["ProgramFiles","ProgramFiles(x86)","LOCALAPPDATA"] {
        if let Some(base)=std::env::var_os(key) {
            for (name,path) in browser_paths() {
                let exe=PathBuf::from(&base).join(path);
                if exe.is_absolute() && exe.is_file() {
                    v.push(DesktopApp{ label:name.to_string(), code:String::new(), path:Some(exe) });
                }
            }
        }
    }
    v.sort_by_key(|a| a.path.is_some());
    let mut used = std::collections::HashSet::new();
    v.retain(|a| used.insert(alias(&a.label)));
    v.sort_by_key(|a| (a.path.is_some(), norm(&a.label)));
    v
}
#[cfg(windows)]
fn shell(p: &Path) -> Result<String, String> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            w: usize,
            op: *const u16,
            file: *const u16,
            args: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
    }
    let f: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect();
    let z = std::ptr::null();
    let status=unsafe { ShellExecuteW(0, z, f.as_ptr(), z, z, 1) };
    if status > 32 {
        Ok("Запуск передан Windows".into())
    } else {
        Err(format!("Windows отклонила запуск (код {status})"))
    }
}
fn launch(a: &DesktopApp) -> Result<String, String> {
    if matches!(a.code.as_str(), "browser" | "editor" | "calc" | "files") {
        return act(&a.code);
    }
    #[cfg(windows)]
    {
        shell(a.path.as_deref().unwrap_or_else(|| Path::new(&a.code)))
    }
    #[cfg(not(windows))]
    {
        Command::new(&a.code).spawn().map_err(|e| e.to_string())?;
        Ok("Запуск передан системе".into())
    }
}
fn bits(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:08b}")).collect()
}
fn unbits(t: &str) -> Result<Vec<u8>, String> {
    let s = t.trim();
    if !s.is_ascii()
        || s.is_empty()
        || s.len() > 8000
        || s.len() % 8 != 0
        || !s.bytes().all(|c| c == 48 || c == 49)
    {
        return Err("Ожидался один двоичный пакет".into());
    }
    Ok(s.as_bytes()
        .chunks_exact(8)
        .map(|v| v.iter().fold(0u8, |a, b| (a << 1) | (b - 48)))
        .collect())
}
fn checked(b: &[u8], apps: &[DesktopApp], search: bool) -> Result<(String, String), String> {
    match b {
        [8, id] => {
            let a = apps.get(*id as usize).ok_or("Нет такого приложения")?;
            Ok((
                format!("Запустить на ПК • {}", a.label),
                format!("app {id}"),
            ))
        }
        [4 | 5, _, _, _, _] => {
            let s = decode(b)?;
            compile(&s.replace("move", "M").replace("click", "C"))?;
            let mut step = plan(&s)?.remove(0);
            if b[0] == 5 {
                step.0 = format!(
                    "Навести без клика • X {} Y {}",
                    u16::from_le_bytes([b[1], b[2]]),
                    u16::from_le_bytes([b[3], b[4]])
                );
                step.1 = step.1.replace("click", "move");
            }
            Ok(step)
        }
        [6, ..] if !search => Err("Поиск не запрошен. Выберите Google для поиска.".into()),
        [6, q @ ..] if !q.is_empty() && q.len() < 990 => {
            let s = decode(b)?;
            if s.contains([';', '\n', '\r']) {
                return Err("Один запрос за раз".into());
            }
            let mut step = plan(&s)?.remove(0);
            if b[0] == 5 {
                step.0 = format!(
                    "Навести без клика • X {} Y {}",
                    u16::from_le_bytes([b[1], b[2]]),
                    u16::from_le_bytes([b[3], b[4]])
                );
                step.1 = step.1.replace("click", "move");
            }
            Ok(step)
        }
        [1 | 2 | 3 | 7] => Ok(plan(&decode(b)?)?.remove(0)),
        _ => Err("Неизвестный код или неверная длина".into()),
    }
}
fn run_packet(b: &[u8], apps: &[DesktopApp], search: bool) -> Result<String, String> {
    let (_, cmd) = checked(b, apps, search)?;
    if let [8, i] = b {
        launch(&apps[*i as usize])
    } else {
        act(&cmd)
    }
}

#[cfg(windows)]
fn browser_paths() -> [(&'static str,&'static str);6] {
    [
        ("Microsoft Edge",r"Microsoft\Edge\Application\msedge.exe"),
        ("Google Chrome",r"Google\Chrome\Application\chrome.exe"),
        ("Mozilla Firefox",r"Mozilla Firefox\firefox.exe"),
        ("Brave",r"BraveSoftware\Brave-Browser\Application\brave.exe"),
        ("Yandex Browser",r"Yandex\YandexBrowser\Application\browser.exe"),
        ("Opera",r"Programs\Opera\opera.exe"),
    ]
}
fn open_browser() -> Result<String,String> {
    #[cfg(windows)]
    {
        match shell(Path::new("https://www.google.com/")) {
            Ok(_) => return Ok("Windows приняла запрос на открытие браузера по умолчанию".into()),
            Err(reason) => {
                for key in ["ProgramFiles","ProgramFiles(x86)","LOCALAPPDATA"] {
                    if let Some(base) = std::env::var_os(key) {
                        for (name,path) in browser_paths() {
                            let exe=PathBuf::from(&base).join(path);
                            if exe.is_absolute() && exe.is_file() && shell(&exe).is_ok() {
                                return Ok(format!("Запасной запуск • {name}"));
                            }
                        }
                    }
                }
                Err(format!("{reason}. Проверьте приложение для HTTPS в настройках Windows."))
            }
        }
    }
    #[cfg(not(windows))]
    {
        for program in ["xdg-open","firefox","google-chrome","chromium","brave-browser"] {
            let mut cmd=Command::new(program);
            cmd.arg("https://www.google.com/");
            if program=="xdg-open" {
                if cmd.status().is_ok_and(|s|s.success()) {return Ok("Запрос передан браузеру".into());}
            } else if cmd.spawn().is_ok() { return Ok(format!("Запуск • {program}")); }
        }
        Err("Проверьте браузер по умолчанию и xdg-open".into())
    }
}
fn launch_name(q:&str) -> (bool,String) {
    let clean=q.trim().trim_end_matches(['.','!','?']).to_lowercase().replace([',','«','»','"'], " ");
    let mut parts:Vec<_>=clean.split_whitespace().collect();
    while matches!(parts.first(),Some(&("пожалуйста"|"please"|"можешь"|"можно"|"давай"|"мне"|"/пк"))) { parts.remove(0); }
    let explicit=matches!(parts.first(),Some(&("открой"|"открыть"|"откройте"|"запусти"|"запустить"|"включи"|"open"|"launch"|"start")));
    if explicit {parts.remove(0);}
    while matches!(parts.first(),Some(&("пожалуйста"|"мне"|"приложение"|"программу"|"please"|"the"))) { parts.remove(0); }
    let mut name=parts.join(" ");
    for _ in 0..3 {
        for suffix in [" пожалуйста"," please"," на компьютере"," на пк"," на компе"," сейчас"] {
            if let Some(rest)=name.strip_suffix(suffix) {name=rest.to_owned();}
        }
    }
    (explicit,alias(&name))
}
fn near_name(a:&str,b:&str) -> usize {
    let mut row:Vec<_>=(0..=b.chars().count()).collect();
    for (i,c) in a.chars().enumerate() {
        let mut last=row[0];
        row[0]=i+1;
        for (j,d) in b.chars().enumerate() {
            let old=row[j+1];
            row[j+1]=(last+usize::from(c!=d)).min(old.min(row[j])+1);
            last=old;
        }
    }
    *row.last().unwrap()
}
fn alternatives(name:&str,apps:&[DesktopApp]) -> Vec<DesktopApp> {
    let n=name.chars().count();
    if !(3..=48).contains(&n) {return vec![];}
    let browser=|s:&str|matches!(s,"браузер"|"googlechrome"|"microsoftedge"|"firefox"|"yandexbrowser"|"brave"|"opera"|"chromium");
    let mut candidates=vec![];
    for a in apps {
        let key=alias(&a.label);
        if key==name {continue;}
        let rank=if key.starts_with(name) || norm(&a.label).starts_with(name) {1}
            else if n>=4 && near_name(name,&key)<=if n>=8 {2} else {1} {2}
            else if browser(name) && browser(&key) {if key=="браузер"{3}else{4}}
            else {continue};
        candidates.push((rank,a));
    }
    candidates.sort_by_key(|(score,_)|*score);
    candidates.into_iter().take(3).map(|(_,a)|a.clone()).collect()
}
fn cursor_packet(q:&str)->Option<Vec<u8>> {
    let t=q.trim().trim_end_matches(['.','!']).to_lowercase().replace(','," ");
    let v:Vec<_>=t.split_whitespace().collect();
    match v.as_slice() {
        ["перемести"|"передвинь"|"подвинь"|"наведи"|"move","курсор"|"мышь"|"мышку"|"mouse"|"cursor",rest @ ..] => {
            let (x,y)=match rest { [x,y]|["на"|"в"|"to",x,y]=>(*x,*y),_=>return None };
            compile(&format!("M {x} {y}")).ok()
        }
        _=>None,
    }
}
fn direct(q:&str, apps:&[DesktopApp])->Option<Vec<u8>> {
    let (_,name)=launch_name(q);
    if name=="браузер" {return Some(vec![7]);}
    let i=apps.iter().position(|a|alias(&a.label)==name)?;
    Some(vec![8,u8::try_from(i).ok()?])
}
#[test]
fn binary_transport() {
    for packet in [
        vec![1],
        vec![8, 44],
        vec![4, 144, 1, 44, 1],
        vec![5, 0, 0, 0, 0],
    ] {
        assert_eq!(unbits(&bits(&packet)).unwrap(), packet)
    }
    for bad in ["A", "1", "00000001 00000010", "00000011;", "0000001a"] {
        assert!(unbits(bad).is_err())
    }
    for bad in [&[1, 2][..], &[8, 0], &[4, 0, 0, 255, 255], &[6, 97]] {
        assert!(checked(bad, &[], false).is_err())
    }
}
#[test]
fn voice_commands() {
    let apps = vec![
        DesktopApp {
            label: "Telegram Desktop".into(),
            code: String::new(),
            path: None,
        },
        DesktopApp {
            label: "Discord".into(),
            code: String::new(),
            path: None,
        },
    ];
    for s in [
        "Открой телеграм.",
        "Запусти мне Telegram",
        "открой приложение Телеграм на компьютере",
        "включи телеграмм",
    ] {
        assert_eq!(direct(s, &apps), Some(vec![8, 0]))
    }
    assert_eq!(direct("запусти Дискорд", &apps), Some(vec![8, 1]));
    assert_eq!(direct("найди Дискорд", &apps), None);
}
#[test]
fn binary_reply() {
    let mut a = App {
        mode: 1,
        chats: vec![Chat::default()],
        task: "калькулятор".into(),
        ..Default::default()
    };
    a.reply("test".into(), "00000001".into());
    assert_eq!(a.list[0].1, "calc");
    a.list.clear();
    a.reply("test".into(), "00000111".into());
    assert!(a.list.is_empty());
    a.reply("test".into(), "0000000100000010".into());
    assert!(a.list.is_empty());
}
#[test]
fn check_catalog() {
    let apps = catalog();
    println!("{} apps", apps.len());
    for name in ["открой телеграм", "запусти дискорд", "открой блокнот"]
    {
        if let Some(b) = direct(name, &apps) {
            let label = &apps[b[1] as usize].label;
            println!("{label} {}", bits(&b));
            assert_ne!(apps[b[1] as usize].code, "browser");
        }
    }
}
fn is_launch(q:&str)->bool {launch_name(q).0}
fn deletion_request(q: &str) -> bool {
    q.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|s| {
            [
                "удал",
                "сотр",
                "стереть",
                "стира",
                "форматир",
                "отформатир",
                "очист",
                "уничтож",
                "delete",
                "erase",
                "remove",
                "unlink",
                "rmdir",
                "format",
                "wipe",
            ]
            .iter()
            .any(|p| s.starts_with(p))
                || matches!(s, "del" | "rm" | "rd")
        })
}
fn authorize_model(b: &[u8], apps: &[DesktopApp], task: &str) -> Result<(), String> {
    if deletion_request(task) {
        return Err("Удаление заблокировано".into());
    }
    if let [8, i] = b {
        let a = apps.get(*i as usize).ok_or("Приложение не найдено")?;
        if !named(task, a)
            || (a.path.is_some()
                && !a.path.as_ref().is_some_and(|p| {
                    p.is_absolute() && p.extension().and_then(|e| e.to_str()) == Some("lnk")
                }))
        {
            return Err(
                "ИИ не может запускать произвольные ярлыки. Выберите приложение вручную.".into(),
            );
        }
    }
    Ok(())
}
#[test]
fn no_synthetic_click() {
    let (label, cmd) = checked(&[5, 12, 0, 15, 0], &[], false).unwrap();
    assert_eq!(cmd, "move 12 15");
    assert!(label.contains("без клика"));
    assert!(act("click 12 15").is_err())
}
#[test]
fn deletion_blocked() {
    for q in [
        "удали файл",
        "очисти диск",
        "Сотри Windows",
        "delete C:",
        "rm -r",
        "отформатируй диск",
    ] {
        let mut a = App {
            mode: 1,
            chats: vec![Chat::default()],
            q: q.into(),
            ..Default::default()
        };
        a.submit();
        assert!(a.status.contains("заблокировано"));
        assert!(!a.busy() && a.list.is_empty());
    }
    for op in 9..=255 {
        assert!(checked(&[op], &[], false).is_err())
    }
}
#[test]
fn no_model_shortcut() {
    let a = DesktopApp {
        label: "test".into(),
        code: String::new(),
        path: Some("test.lnk".into()),
    };
    assert!(authorize_model(&[8, 0], &[a], "test").is_err());
}

#[test]
fn local_launch_recovery() {
    for s in ["открой браузер", "Браузер!", "Открой, пожалуйста, мне браузер по умолчанию.", "Open the browser", "Запусти веб-браузер на ПК", "/пк открой браузер"] {
        assert_eq!(direct(s,&[]),Some(vec![7]),"{s}");
    }
    assert!(direct("не открывай браузер",&[]).is_none());
    assert!(direct("открой браузер и блокнот",&[]).is_none());
    let mut apps:Vec<_>=(0..300).map(|id|DesktopApp{label:format!("App{id}"),code:"".into(),path:None}).collect();
    apps.push(DesktopApp{label:"Discord".into(),code:"".into(),path:None});
    assert!(direct("открой discord",&apps).is_none());
    assert_eq!(alternatives("discrd",&apps)[0].label,"Discord");
    assert_eq!(cursor_packet("Перемести курсор на 500, 300."),Some(vec![4,244,1,44,1]));
    assert!(cursor_packet("подвинь мышь на -5 200").is_none());
}

fn launch_sequence(q:&str,apps:&[DesktopApp])->Option<Vec<Vec<u8>>> {
    if !is_launch(q) {return None;}
    let lower=q.to_lowercase().replace(" and "," и ");
    let pieces:Vec<_>=lower.split(" и ").collect();
    if !(2..=8).contains(&pieces.len()) {return None;}
    pieces.into_iter().map(|p|direct(p,apps)).collect()
}
#[test]
fn offline_sequence() {
    let a=catalog();
    let packets=launch_sequence("Открой пожалуйста калькулятор и блокнот",&a).unwrap();
    assert_eq!(packets.len(),2);
    assert!(launch_sequence("открой браузер и напиши письмо",&a).is_none());
}
#[cfg(windows)]
#[test]
fn windows_browser_smoke() {
    if std::env::var("GITHUB_ACTIONS").as_deref()!=Ok("true") {return;}
    let mut a=App{chats:vec![Chat::default()],q:"Открой браузер".into(),..Default::default()};
    a.submit();
    assert!(a.chats[0].messages.last().unwrap().1.contains("приняла запрос") ||
        a.chats[0].messages.last().unwrap().1.contains("Запасной запуск"));
    assert!(a.waiting.is_none());
}
