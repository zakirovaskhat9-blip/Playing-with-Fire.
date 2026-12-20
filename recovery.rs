use std::fs;
type Outcome<T> = Result<T, String>;
fn user_home() -> Outcome<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .ok_or("Нет папки пользователя".into())
}
fn error(e: io::Error) -> String {
    e.to_string()
}
fn plain(p: &Path) -> Outcome<fs::Metadata> {
    let m = fs::symlink_metadata(p).map_err(error)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x407 != 0 {
            return Err("Защищённый объект, облачная ссылка или точка подключения".into());
        }
    }
    if m.file_type().is_symlink() {
        return Err("Ссылки не перемещаются".into());
    }
    Ok(m)
}
fn allowed(home: &Path, p: &Path, existing: bool) -> Outcome<()> {
    let rest = p
        .strip_prefix(home)
        .map_err(|_| "За пределами папок пользователя")?;
    let mut parts = rest.components();
    let first = parts
        .next()
        .and_then(|v| v.as_os_str().to_str())
        .unwrap_or("");
    if ![
        "Desktop",
        "Downloads",
        "Documents",
        "Pictures",
        "Videos",
        "Music",
        "Рабочий стол",
        "Загрузки",
        "Документы",
        "Изображения",
        "Видео",
        "Музыка",
    ]
    .contains(&first)
        || rest.components().count() < 2
    {
        return Err("Выберите отдельный файл в личных папках, например Загрузки".into());
    }
    let mut cur = home.to_owned();
    for part in rest.components() {
        if !matches!(part, std::path::Component::Normal(_)) {
            return Err("Недопустимый путь".into());
        }
        let name = part.as_os_str().to_str().ok_or("Имя файла не в Unicode")?;
        if name.contains([':', '\r', '\n'])
            || name.ends_with(['.', ' '])
            || name.starts_with('.')
            || matches!(
                name.to_lowercase().as_str(),
                "windows"
                    | "system32"
                    | "syswow64"
                    | "boot"
                    | "program files"
                    | "programdata"
                    | "appdata"
            )
        {
            return Err("Защищённый путь".into());
        }
        cur.push(part);
        if cur != p {
            if !plain(&cur)?.is_dir() {
                return Err("Нет каталога".into());
            }
        } else if existing && !plain(&cur)?.is_file() {
            return Err("Можно переместить только обычный файл".into());
        }
    }
    let ext = p
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    if matches!(
        ext.as_str(),
        "exe"
            | "dll"
            | "sys"
            | "efi"
            | "drv"
            | "lnk"
            | "msi"
            | "bat"
            | "cmd"
            | "ps1"
            | "ini"
            | "reg"
            | "vhd"
            | "vhdx"
            | "com"
            | "scr"
            | "cpl"
            | "ocx"
    ) {
        return Err("Системные и исполняемые файлы защищены".into());
    }
    if !existing && p.try_exists().map_err(error)? {
        return Err("Имя занято. Переименуйте существующий файл и повторите восстановление.".into());
    }
    Ok(())
}
#[cfg(windows)]
fn transfer(a: &Path, b: &Path) -> Outcome<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileW(a: *const u16, b: *const u16) -> i32;
    }
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    if unsafe { MoveFileW(wide(a).as_ptr(), wide(b).as_ptr()) } == 0 {
        Err(io::Error::last_os_error().to_string())
    } else {
        Ok(())
    }
}
#[cfg(not(windows))]
fn transfer(a: &Path, b: &Path) -> Outcome<()> {
    use std::os::unix::ffi::OsStrExt;
    extern "C" {
        fn renameat2(a: i32, b: *const i8, c: i32, d: *const i8, flags: u32) -> i32;
    }
    let f = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes()).unwrap();
    if unsafe { renameat2(-100, f(a).as_ptr(), -100, f(b).as_ptr(), 1) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error().to_string())
    }
}
fn vault(home: &Path) -> Outcome<PathBuf> {
    let dir = home.join("OrbitRecovery");
    if !dir.exists() {
        fs::create_dir(&dir).map_err(error)?;
    }
    if !plain(&dir)?.is_dir() {
        return Err("Хранилище недоступно".into());
    }
    Ok(dir)
}
fn keep(home: &Path, p: &Path) -> Outcome<PathBuf> {
    allowed(home, p, true)?;
    let dir = vault(home)?.join(nonce());
    fs::create_dir(&dir).map_err(error)?;
    let mut meta = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dir.join("origin.txt"))
        .map_err(error)?;
    meta.write_all(p.to_str().ok_or("Ошибка имени")?.as_bytes())
        .map_err(error)?;
    meta.sync_all().map_err(error)?;
    transfer(p, &dir.join("data"))?;
    Ok(dir)
}
fn original(home: &Path, dir: &Path) -> Outcome<PathBuf> {
    if dir.parent() != Some(vault(home)?.as_path())
        || !plain(dir)?.is_dir()
        || !plain(&dir.join("data"))?.is_file()
    {
        return Err("Запись недоступна".into());
    }
    let meta = dir.join("origin.txt");
    if plain(&meta)?.len() > 32768 {
        return Err("Ошибка записи".into());
    }
    Ok(PathBuf::from(fs::read_to_string(meta).map_err(error)?))
}
fn restore(home: &Path, dir: &Path) -> Outcome<()> {
    let p = original(home, dir)?;
    allowed(home, &p, false)?;
    transfer(&dir.join("data"), &p)
}
fn recovery() -> Vec<(PathBuf, PathBuf)> {
    let Ok(home) = user_home() else { return vec![] };
    let mut v = vec![];
    let dir = home.join("OrbitRecovery");
    if plain(&dir).is_err() {
        return v;
    }
    if let Ok(items) = dir.read_dir() {
        for item in items.flatten() {
            let d = item.path();
            if let Ok(p) = original(&home, &d) {
                v.push((d, p))
            }
        }
    }
    v
}
#[test]
fn vault_roundtrip() {
    let home = std::env::temp_dir().join(nonce());
    let dir = home.join("Downloads");
    fs::create_dir_all(&dir).unwrap();
    let p = dir.join("test.txt");
    fs::write(&p, "hello").unwrap();
    for bad in [
        home.join("Windows/system32/test.txt"),
        dir.join("test.SYS"),
        dir.join("../test.txt"),
        dir.join("file.dll"),
        dir.clone(),
    ] {
        assert!(allowed(&home, &bad, false).is_err())
    }
    let d = keep(&home, &p).unwrap();
    assert!(!p.exists());
    fs::write(&p, "other").unwrap();
    assert!(restore(&home, &d).is_err());
    assert_eq!(fs::read_to_string(&p).unwrap(), "other");
    fs::rename(&p, dir.join("second.txt")).unwrap();
    restore(&home, &d).unwrap();
    assert_eq!(fs::read_to_string(&p).unwrap(), "hello");
}
