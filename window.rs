#[derive(Default, Clone, Debug, PartialEq)]
struct Target {
    handle: usize,
    pid: u32,
    title: String,
    class: String,
}
#[cfg(windows)]
mod win {
    use super::*;
    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(cb: extern "system" fn(usize, isize) -> i32, p: isize) -> i32;
        fn GetWindowTextW(h: usize, s: *mut u16, n: i32) -> i32;
        fn GetClassNameW(h: usize, s: *mut u16, n: i32) -> i32;
        fn GetWindowThreadProcessId(h: usize, p: *mut u32) -> u32;
        fn IsWindowVisible(h: usize) -> i32;
        fn ShowWindowAsync(h: usize, n: i32) -> i32;
    }
    fn target(h: usize) -> Target {
        unsafe {
            let mut title = [0u16; 512];
            let mut class = [0u16; 128];
            let mut pid = 0;
            GetWindowThreadProcessId(h, &mut pid);
            let n = GetWindowTextW(h, title.as_mut_ptr(), 512) as usize;
            let k = GetClassNameW(h, class.as_mut_ptr(), 128) as usize;
            Target {
                handle: h,
                pid,
                title: String::from_utf16_lossy(&title[..n]),
                class: String::from_utf16_lossy(&class[..k]),
            }
        }
    }
    extern "system" fn collect(h: usize, p: isize) -> i32 {
        unsafe {
            if IsWindowVisible(h) != 0 {
                let t = target(h);
                if !t.title.is_empty() && t.pid != std::process::id() {
                    (*(p as *mut Vec<Target>)).push(t)
                }
            }
        }
        1
    }
    pub fn windows() -> Vec<Target> {
        let mut v = vec![];
        unsafe {
            EnumWindows(collect, &mut v as *mut Vec<Target> as isize);
        }
        v
    }
    pub fn valid(t: &Target) -> Outcome<()> {
        let current = target(t.handle);
        if current.pid != t.pid || current.class != t.class || current.pid == 0 {
            return Err("Окно закрыто или заменено".into());
        }
        Ok(())
    }
    pub fn show(t: &Target, op: u8) -> Outcome<String> {
        valid(t)?;
        if unsafe {
            ShowWindowAsync(
                t.handle,
                match op {
                    13 => 3,
                    14 => 6,
                    _ => 9,
                },
            )
        } == 0
        {
            Err("Не удалось изменить окно".into())
        } else {
            Ok("Команда передана окну".into())
        }
    }
}
#[cfg(not(windows))]
mod win {
    use super::*;
    pub fn windows() -> Vec<Target> {
        vec![]
    }
    pub fn valid(_: &Target) -> Outcome<()> {
        Err("Только Windows".into())
    }
    pub fn show(_: &Target, _: u8) -> Outcome<String> {
        Err("Только Windows".into())
    }
}
#[derive(Clone, Debug)]
struct Control {
    kind: String,
    name: String,
    rid: String,
}
fn inspect(target: &Target, action: Option<&Control>, op: u8, input: &str) -> Outcome<Vec<Control>> {
    win::valid(target)?;
    let mut c = quiet("powershell.exe");
    c.args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        include_str!("controls.ps1"),
    ])
    .env("ORBIT_WINDOW", target.handle.to_string())
    .env("ORBIT_PID", target.pid.to_string())
    .env("ORBIT_OP", op.to_string())
    .env("ORBIT_TEXT", input)
    .env("ORBIT_ID", "")
    .env("ORBIT_NAME", "")
    .env("ORBIT_KIND", "");
    if let Some(ctrl) = action {
        c.env("ORBIT_ID", &ctrl.rid)
            .env("ORBIT_NAME", &ctrl.name)
            .env("ORBIT_KIND", &ctrl.kind);
    }
    let out = c.output().map_err(error)?;
    if out.status.code() == Some(5) { return Err("Нет прямого действия".into()); }
    if out.status.code() == Some(4) { return Err("Не удалось подтвердить фокус или положение курсора. Ввод отменён.".into()); }
    if !out.status.success() {
        return Err("Окно изменилось или элемент недоступен. Обновите список.".into());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    if action.is_some() && !text.trim().ends_with("OK") {
        return Err("Не удалось выполнить действие".into());
    }
    let mut v = vec![];
    for line in text.lines() {
        let a: Vec<_> = line.splitn(3, '\t').collect();
        if a.len() == 3 && !deletion_request(a[2]) && !a[2].contains(['\r', '\n', '\0']) {
            v.push(Control {
                rid: a[0].into(),
                kind: a[1].into(),
                name: a[2].into(),
            })
        }
    }
    Ok(v)
}
