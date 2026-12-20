include!("minecraft.rs");
use std::{
    hash::{BuildHasher, Hasher},
    io::BufReader,
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    time::Instant,
};
fn nonce() -> String {
    format!(
        "{:016x}",
        std::collections::hash_map::RandomState::new()
            .build_hasher()
            .finish()
    )
}
#[derive(Default)]
struct Link {
    armed: Option<Instant>,
    code: String,
    tab: String,
    seen: Option<Instant>,
    request: String,
    id: String,
    taken: bool,
    answer: Option<String>,
}
impl Link {
    fn reset(&mut self) {
        *self = Self {
            code: nonce(),
            ..Default::default()
        }
    }
    fn arm(&mut self) {
        if !self.online() {
            self.reset();
            self.armed = Some(Instant::now());
        }
    }
    fn pairing_seconds(&self) -> u64 {
        self.armed.map_or(0, |time| 120u64.saturating_sub(time.elapsed().as_secs()))
    }
    fn online(&self) -> bool {
        self.seen.is_some_and(|s| s.elapsed().as_secs() < 8)
    }
    fn route(&mut self, path: &str, data: &str) -> String {
        let mut fields = data.splitn(3, '\n');
        let key = fields.next().unwrap_or("");
        let tab = fields.next().unwrap_or("");
        let body = fields.next().unwrap_or("");
        let automatic = path=="/pair" && key=="@auto" && self.tab.is_empty() && self.pairing_seconds()>0;
        if key.is_empty() || (!automatic && key != self.code) || tab.is_empty() {
            return "DENIED".into();
        }
        if path == "/pair"
            && self.tab.is_empty()
            && matches!(tab, "Gemini" | "ChatGPT" | "DeepSeek")
        {
            self.armed = None;
            self.tab = tab.into();
            self.code = nonce() + &nonce();
            self.seen = Some(Instant::now());
            return self.code.clone();
        }
        if path == "/stop" && tab == self.tab && !tab.is_empty() {
            self.reset();
            return "OK".into();
        }
        if tab != self.tab {
            return "DENIED".into();
        }
        self.seen = Some(Instant::now());
        if path == "/poll" && !self.taken && !self.request.is_empty() {
            self.taken = true;
            return format!("{}\n{}", self.id, self.request);
        }
        if path == "/reply" && self.taken && self.answer.is_none() {
            if let Some((id, t)) = body.split_once('\n') {
                if id == self.id && !t.is_empty() {
                    self.answer = Some(t.to_owned())
                }
            }
        }
        "WAIT".into()
    }
}
type Shared = Arc<Mutex<Link>>;
fn serve(mut c: TcpStream, l: &Shared) -> io::Result<()> {
    c.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut r = BufReader::new(&c);
    let mut line = String::new();
    r.by_ref().take(512).read_line(&mut line)?;
    let path = line.split_whitespace().nth(1).unwrap_or("");
    if !line.starts_with("POST ") {
        return Ok(());
    }
    let mut extension_origin=false;
    let (mut size, mut host, mut custom) = (0usize, false, false);
    for _ in 0..48 {
        let mut h = String::new();
        r.by_ref().take(4096).read_line(&mut h)?;
        let h = h.trim().to_ascii_lowercase();
        if h.is_empty() {
            break;
        }
        if h.starts_with("origin: chrome-extension://") || h.starts_with("origin: moz-extension://") {
            extension_origin=true;
        }
        if h == "host: 127.0.0.1:18765" {
            host = true
        }
        if h == "x-orbit: 1" {
            custom = true
        }
        if let Some(s) = h.strip_prefix("content-length: ") {
            size = s.parse().unwrap_or(0)
        }
    }
    if !host || !custom || size == 0 || size > 65536 {
        return Ok(());
    }
    let mut b = vec![0; size];
    r.read_exact(&mut b)?;
    if b.starts_with(b"@auto\n") && !extension_origin { return Ok(()); }
    let reply = l.lock().unwrap().route(path, &String::from_utf8_lossy(&b));
    write!(c,"HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",reply.len(),reply)
}
fn listen(l: Shared) -> io::Result<()> {
    let sock = TcpListener::bind("127.0.0.1:18765")?;
    std::thread::spawn(move || {
        for c in sock.incoming().flatten() {
            let _ = serve(c, &l);
        }
    });
    Ok(())
}
fn compile(s: &str) -> Result<Vec<u8>, String> {
    let bad = "Ожидалась одна команда Playing with Fire";
    if s.contains(['\n', '\r', ';']) {
        return Err(bad.into());
    }
    let v: Vec<_> = s.split_whitespace().collect();
    match v.as_slice() {
        ["B"] => Ok(vec![7]),
        ["A"] => Ok(vec![1]),
        ["E"] => Ok(vec![2]),
        ["F"] => Ok(vec![3]),
        [op @ ("M" | "C"), x, y] => {
            let mut b = vec![if *op == "M" { 4 } else { 5 }];
            for n in [x, y] {
                b.extend(
                    n.parse::<u16>()
                        .ok()
                        .filter(|x| *x <= 16000)
                        .ok_or("Координата вне диапазона")?
                        .to_le_bytes(),
                )
            }
            Ok(b)
        }
        ["S", q @ ..] if !q.is_empty() && s.len() < 990 => {
            let mut b = vec![6];
            b.extend(q.join(" ").bytes());
            Ok(b)
        }
        _ => Err(bad.into()),
    }
}
fn decode(b: &[u8]) -> Result<String, String> {
    Ok(match b {
        [7] => "browser".into(),
        [1] => "calc".into(),
        [2] => "editor".into(),
        [3] => "files".into(),
        [op @ (4 | 5), a, b, c, d] => format!(
            "{} {} {}",
            if *op == 4 { "move" } else { "click" },
            u16::from_le_bytes([*a, *b]),
            u16::from_le_bytes([*c, *d])
        ),
        [6, q @ ..] => format!("search {}", std::str::from_utf8(q).map_err(|_| "UTF-8")?),
        _ => return Err("Пакет отклонён".into()),
    })
}
const PICKS: [&str; 3] = [
    "Qwen2.5-1.5B-Instruct",
    "DeepSeek-R1-Distill-Qwen-1.5B",
    "Qwen2.5-3B-Instruct",
];
fn root() -> std::path::PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned()
}
fn quiet(name: &str) -> Command {
    let mut c = Command::new(name);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    c
}
fn local(n: &str, prompt: &str) -> Result<String, String> {
    let dir = root().join("models");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = format!("{n}-Q4_K_M.gguf");
    let path = dir.join(&file);
    if !path.exists() {
        let tmp = path.with_extension("partial");
        let ok = quiet("curl")
            .args([
                "-q",
                "-fLsS",
                "--proto",
                "=https",
                "--max-time",
                "3600",
                "--retry",
                "2",
                "-o",
            ])
            .arg(&tmp)
            .arg(format!(
                "https://huggingface.co/bartowski/{n}-GGUF/resolve/main/{file}"
            ))
            .status()
            .is_ok_and(|s| s.success());
        let mut magic = [0; 4];
        if !ok
            || std::fs::File::open(&tmp)
                .and_then(|mut f| f.read_exact(&mut magic))
                .is_err()
            || &magic != b"GGUF"
        {
            return Err("Не удалось скачать GGUF. Проверьте сеть и curl.".into());
        }
        std::fs::rename(tmp, &path).map_err(|e| e.to_string())?;
    }
    if prompt.is_empty() {
        return Ok("Модель скачана".into());
    }
    let exe = if cfg!(windows) {
        "llama-cli.exe"
    } else {
        "llama-cli"
    };
    let mut c = quiet(exe);
    if root().join(exe).exists() {
        c = Command::new(root().join(exe));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x08000000);
        }
    }
    let o = c
        .arg("-m")
        .arg(path)
        .args([
            "-c",
            "4096",
            "-t",
            "4",
            "-n",
            "512",
            "-st",
            "--no-display-prompt",
            "--temp",
            "0.1",
            "-p",
            prompt,
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|_| "Нужен llama-cli из llama.cpp рядом с Playing with Fire или в PATH")?;
    if !o.status.success() {
        return Err("Ошибка llama-cli. Проверьте версию и память".into());
    }
    let t = String::from_utf8_lossy(&o.stdout);
    let t = t.rsplit("</think>").next().unwrap().trim();
    if t.is_empty() {
        return Err("Пустой ответ".into());
    }
    Ok(t.into())
}
#[derive(Default)]
struct Chat {
    messages: Vec<(String, String)>,
}
#[derive(Default)]
struct App {
    mic_title: bool,
    desk: Desk,
    section: usize,
    flow: Flow,
    prefs: Preferences,
    apps: Vec<DesktopApp>,
    alternatives: Vec<DesktopApp>,
    voice: Voice,
    chats: Vec<Chat>,
    idx: usize,
    mode: usize,
    mouse: bool,
    q: String,
    status: String,
    list: Vec<(String, String)>,
    pick: usize,
    link: Shared,
    waiting: Option<Instant>,
    job: Option<std::thread::JoinHandle<Result<String, String>>>,
    task: String,
    steps: Vec<String>,
    download: bool,
    packet: Vec<u8>,
}
impl App {
    fn busy(&self) -> bool {
        self.flow.worker.is_some()
            || self.voice.job.is_some()
            || self.job.is_some()
            || self.waiting.is_some()
    }
    fn dispatch(&mut self) {
        let guide = instruction(self);
        let prompt = if self.mode == 1 {
            format!(
                "{guide}\nЗадача: {}\nУже отправлены: {:?}",
                self.task, self.steps
            )
        } else {
            if self.pick == 0 {
                self.task.clone()
            } else {
                self.chats[self.idx]
                    .messages
                    .iter()
                    .rev()
                    .take(6)
                    .rev()
                    .map(|(a, b)| format!("{a}: {}", b.chars().take(1200).collect::<String>()))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        };
        if self.pick == 0 {
            let mut l = self.link.lock().unwrap();
            if !l.online() {
                self.prefs.settings = true;
                self.section = 0;
                self.q = self.task.clone();
                if self.steps.is_empty() {
                    self.chats[self.idx].messages.pop();
                }
                if l.pairing_seconds()==0 {l.arm();}
                self.status = "В браузере нажмите значок пламени → Подключить вкладку".into();
                return;
            }
            l.id = nonce();
            l.request = format!(
                "Ответ начни с ORB{} и закончи END{} . Между ними только ответ.\n{}",
                l.id, l.id, prompt
            );
            l.taken = false;
            l.answer = None;
            self.waiting = Some(Instant::now());
            self.status = format!("Ожидаю {}…", l.tab)
        } else {
            if self.pick == DESKTOP {
                self.desk = Desk {
                    request: prompt,
                    answer: String::new(),
                    copy: true,
                };
                self.status = "Запрос скопирован для приложения ChatGPT".into();
                return;
            }
            let n = PICKS[self.pick - 1];
            self.download = false;
            self.status = "Локальный запрос • при первом запуске загрузка GGUF".into();
            self.job = Some(std::thread::spawn(move || local(n, &prompt)))
        }
    }
    fn submit(&mut self) {
        let q = self.q.trim().to_string();
        let q = if q.to_lowercase().starts_with("открой, ") || q.to_lowercase().starts_with("запусти, ") {
            q.replace(", ", " ")
        } else { q };
        if q.is_empty() || self.busy() || !self.list.is_empty() {
            return;
        }
        self.mode = usize::from(action_intent(&q));
        self.q.clear();
        self.status.clear();
        self.steps.clear();
        self.alternatives.clear();
        self.flow.refreshed = false;
        self.task.clear();
        self.packet.clear();
        self.flow.packets.clear();
        self.flow.due = None;
        self.flow.running = false;
        self.chats[self.idx].messages.push(("Вы".into(), q.clone()));
        if let Some(game) = minecraft_request(&q) {
            let reply = minecraft_answer(&game).unwrap_or_else(||
                "Нет свежих координат. Войдите в мир с модом Playing with Fire для Fabric 1.21.1. Координаты включаются автоматически.".into());
            self.chats[self.idx].messages.push(("Minecraft".into(),reply));
            return;
        }
        if self.mode == 1 && deletion_request(&q) {
            self.flow.display = true;
            self.open_settings(3);
            self.flow.saved = recovery();
            self.status="Прямое удаление заблокировано. Перетащите личный файл для перемещения в хранилище.".into();
            return;
        }
        if let Some(packet)=cursor_packet(&q) {
            self.mode=1;
            self.task=q;
            self.reply("Курсор".into(),bits(&packet));
            return;
        }
        if let Some(packets)=launch_sequence(&q,&self.apps) {
            if let Ok(steps)=packets.iter().map(|b|checked(b,&self.apps,false)).collect::<Result<Vec<_>,_>>() {
                self.flow.packets=packets;
                self.list=steps;
                self.status="Проверьте список приложений".into();
                return;
            }
        }
        let (explicit,name)=launch_name(&q);
        if (explicit || self.mode==1 || name=="браузер") && !name.is_empty() {
            if explicit && name!="браузер" && !self.apps.iter().any(|a|alias(&a.label)==name) {
                self.apps=catalog();
            }
            let found=self.apps.iter().find(|a|alias(&a.label)==name);
            let result=if name=="браузер" {Some(("Браузер".to_string(),open_browser()))}
                else {found.map(|a|(a.label.clone(),launch(a)))};
            if let Some((label,out))=result {
                let message=match out {
                    Ok(info)=>format!("{label} • {info}"),
                    Err(e)=>{
                        self.alternatives=alternatives(&name,&self.apps);
                        format!("{label} • {e}")
                    }
                };
                self.chats[self.idx].messages.push(("Playing with Fire".into(),message));
                return;
            }
            if explicit && !q.to_lowercase().contains(" и ") && !q.to_lowercase().contains(" and ") {
                self.alternatives=alternatives(&name,&self.apps);
                if !self.alternatives.is_empty() {
                    self.status="Выберите подходящее приложение".into();
                    return;
                }
            }
        }
        let lower = q.to_lowercase();
        if ["сверни ", "разверни ", "восстанови "].iter().any(|w| lower.starts_with(*w)) {
            if let Some((targets, labels, packets)) = window_batch(&q, &win::windows()) {
                self.flow.batch_targets = targets;
                self.list = labels;
                self.flow.packets = packets;
                self.status = "Проверьте выбранные окна".into();
                return;
            }
        }
        if self.mode == 1 && (lower.starts_with("найди в интернете ") || lower.starts_with("найди в сети ")) {
            let search = q.split_whitespace().skip(3).collect::<Vec<_>>().join(" ");
            let mut packet = vec![6];
            packet.extend(search.bytes());
            match checked(&packet, &self.apps, true) {
                Ok(step) => {
                    self.flow.packets = vec![packet.clone()];
                    self.packet = packet;
                    self.list = vec![step]
                }
                Err(e) => self.status = e,
            }
            return;
        }
        if self.mode == 1
            && q.len() >= 8
            && q.lines().all(|l| l.bytes().all(|c| c == 49 || c == 48))
        {
            self.reply("Пакет".into(), q);
            return;
        }
        self.task = q.trim_start_matches("/пк ").to_string();
        if dictation(&self.task).is_some() && self.flow.target.is_some() && self.flow.share {
            let mut fields = self.flow.controls.iter().enumerate()
                .filter(|(_,ctrl)| matches!(ctrl.kind.as_str(),"Edit"|"Document"));
            if let Some((id,_)) = fields.next() {
                if fields.next().is_none() {
                    let packet=bits(&[21,id as u8]);
                    self.reply("Диктовка".into(),packet);
                    return;
                }
            }
        }
        self.dispatch()
    }
    fn reply(&mut self, n: String, t: String) {
        if t.starts_with("ERROR ") {
            self.status = t;
            return;
        }
        self.status.clear();
        let t = t.trim();
        self.chats[self.idx].messages.push((n, t.to_owned()));
        if self.mode == 1 {
            if let Some(question) = t.strip_prefix("ВОПРОС:") {
                if let Some((_, body)) = self.chats[self.idx].messages.last_mut() {
                    *body = question.trim().to_owned();
                }
                self.q = format!("{} — ", self.task);
                self.status = "Дополните задачу и отправьте снова".into();
                return;
            }
            if t == "00000000" {
                self.status = "Готово".into();
                return;
            }
            if t == "11111111" {
                let (_,name)=launch_name(&self.task);
                self.alternatives=alternatives(&name,&self.apps);
                let help=if self.alternatives.is_empty() {
                    "Уточните название программы или выберите окно в настройках управления. Для движения мыши напишите «перемести курсор на 500 300»."
                } else {"Выберите похожее приложение ниже."};
                if let Some((_,body))=self.chats[self.idx].messages.last_mut(){*body=help.into();}
                self.status=help.into();
                return;
            }
            match build_plan(self, t) {
                Ok((packets, list)) => {
                    self.flow.packets = packets;
                    self.list = list;
                    if let Some((_, body)) = self.chats[self.idx].messages.last_mut() {
                        *body = self
                            .list
                            .iter()
                            .enumerate()
                            .map(|(i, (l, _))| format!("{}. {l}", i + 1))
                            .collect::<Vec<_>>()
                            .join("\n");
                    }
                    self.status = format!("План • {} действий", self.list.len())
                }
                Err(e) => self.status = e,
            }
        }
    }
    fn poll(&mut self) {
        if self.voice.record {
            self.status=match self.voice.phase.load(Ordering::Acquire) {
                0=>"Жду начала речи…",
                1=>"Слушаю • пауза завершит запись",
                _=>"Распознаю речь…",
            }.into();
        }
        if self.voice.job.as_ref().is_some_and(|j| j.is_finished()) {
            let r = self
                .voice
                .job
                .take()
                .unwrap()
                .join()
                .unwrap_or(Err("Сбой распознавания".into()));
            match r {
                Ok(t) if self.voice.record => {
                    if off_words(&t) {
                        self.voice.record = false;
                        self.status = "Микрофон выключен".into();
                        return;
                    }
                    self.q = t;
                    self.status = "Проверьте текст и нажмите Отправить".into();
                    let connected=self.pick==0 && self.link.lock().unwrap().online();
                    if (connected || minecraft_request(&self.q).is_some() || action_intent(&self.q) || cursor_packet(&self.q).is_some() || launch_name(&self.q).1=="браузер") && !deletion_request(&self.q) && self.list.is_empty() {
                        self.submit()
                    }
                }
                Ok(_) if self.voice.stop.load(Ordering::SeqCst) => {
                    self.status = "Запись отменена".into()
                }
                Ok(t) | Err(t) => self.status = t,
            }
            self.voice.record = false;
        }
        if let Some(start) = self.waiting {
            let mut l = self.link.lock().unwrap();
            if let Some(t) = l.answer.take() {
                let n = l.tab.clone();
                l.request.clear();
                self.waiting = None;
                drop(l);
                self.reply(n, t)
            } else if start.elapsed().as_secs() > 180 {
                l.request.clear();
                self.waiting = None;
                self.status = "Нет ответа за 3 минуты".into()
            }
        }
        if self.job.as_ref().is_some_and(|j| j.is_finished()) {
            match self.job.take().unwrap().join() {
                Ok(Ok(t)) if self.download => self.status = t,
                Ok(Ok(t)) => self.reply(PICKS[self.pick - 1].into(), t),
                Ok(Err(e)) => self.status = e,
                Err(_) => self.status = "Ошибка".into(),
            }
        }
    }
}
#[test]
fn chatgpt_roundtrip() {
    let mut l = Link::default();
    l.reset();
    let key = l.route("/pair", &format!("{}\nChatGPT", l.code));
    assert!(l.online());
    assert_eq!(l.tab, "ChatGPT");
    l.request = "Составь план".into();
    l.id = nonce();
    let data = format!("{key}\nChatGPT");
    let msg = l.route("/poll", &data);
    assert_eq!(msg, format!("{}\nСоставь план", l.id));
    l.route("/reply", &format!("{data}\n{}\n00000001\n00000010", l.id));
    let plan = build_plan(&App::default(), l.answer.as_ref().unwrap()).unwrap();
    assert_eq!(plan.0, vec![vec![1], vec![2]]);
    l.route("/stop", &data);
    assert!(!l.online());
    assert_eq!(l.route("/poll", &data), "DENIED");
}

#[test]
fn one_time_browser_pairing() {
    let mut l=Link::default();
    l.reset();
    let m="@auto\nChatGPT";
    assert_eq!(l.route("/pair",m),"DENIED");
    l.arm();
    assert_eq!(l.route("/poll",m),"DENIED");
    assert_eq!(l.route("/pair","@auto\nOther"),"DENIED");
    assert_eq!(l.route("/pair",m).len(),32);
    assert_eq!(l.route("/pair",m),"DENIED");
    let session=l.code.clone();
    l.arm();
    assert_eq!(session,l.code);
    l.reset();
    l.armed=Some(Instant::now()-Duration::from_secs(121));
    assert_eq!(l.route("/pair",m),"DENIED");
}

#[test]
fn extension_handshake() {
    let l=Arc::new(Mutex::new(Link::default()));
    l.lock().unwrap().arm();
    for origin in ["https://example.org","chrome-extension://example","moz-extension://example"] {
        let listener=TcpListener::bind("127.0.0.1:0").unwrap();
        let addr=listener.local_addr().unwrap();
        let state=l.clone();
        let worker=std::thread::spawn(move ||serve(listener.accept().unwrap().0,&state));
        let mut client=TcpStream::connect(addr).unwrap();
        let body="@auto\nChatGPT";
        write!(client,"POST /pair HTTP/1.1\r\nHost: 127.0.0.1:18765\r\nOrigin: {origin}\r\nX-Orbit: 1\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
        let mut data=String::new();
        client.read_to_string(&mut data).unwrap();
        worker.join().unwrap().unwrap();
        if origin.starts_with("https:") {assert!(data.is_empty());} else {
            assert_eq!(data.split_once("\r\n\r\n").unwrap().1.len(),32);
            let mut link=l.lock().unwrap();
            link.reset();link.arm();
        }
    }
}
