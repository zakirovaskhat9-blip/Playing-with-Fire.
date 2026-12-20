use std::sync::atomic::{AtomicBool, Ordering};
#[derive(Default)]
struct Voice {
    job: Option<std::thread::JoinHandle<Result<String, String>>>,
    stop: Arc<AtomicBool>,
    record: bool,
    phase: Arc<std::sync::atomic::AtomicU8>,
}
#[cfg(windows)]
mod speech {
    use super::*;
    use std::ffi::{c_void, CStr};
    use std::os::windows::ffi::OsStrExt;
    pub fn data_root() -> PathBuf {
        if complete(&root()) {
            return root();
        }
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(root)
            .join("PlayingWithFire")
    }
    fn complete(p: &Path) -> bool {
        [
            "vosk/libvosk.dll",
            "vosk-model-small-en-us-0.15/am/final.mdl",
            "vosk-model-small-en-us-0.15/graph/Gr.fst",
            "vosk-model-small-en-us-0.15/graph/HCLr.fst",
            "vosk-model-small-ru-0.22/am/final.mdl",
            "vosk-model-small-ru-0.22/conf/model.conf",
            "vosk-model-small-ru-0.22/graph/HCLr.fst",
            "vosk-model-small-ru-0.22/graph/Gr.fst",
        ]
        .iter()
        .all(|n| p.join("speech").join(n).is_file())
    }
    pub fn ready() -> bool {
        complete(&data_root())
    }
    pub fn install() -> Result<String, String> {
        let dir = data_root();
        fs::create_dir_all(&dir).map_err(error)?;
        let o = quiet("powershell.exe")
            .current_dir(&dir)
            .env("PWF_OFFLINE", root())
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                include_str!("speech-setup.ps1"),
            ])
            .output()
            .map_err(|e| format!("Не удалось запустить PowerShell • {e}"))?;
        if !o.status.success() || !ready() {
            let err = String::from_utf8_lossy(&o.stderr);
            let line = err.lines().last().unwrap_or("Нет ответа установщика");
            let (stage, reason) = line.split_once('|').unwrap_or(("setup", line));
            let step = match stage {
                "storage" | "activate" => "Запись в LocalAppData",
                "pypi" => "Получение списка файлов PyPI",
                "engine" => "Загрузка Vosk",
                "english" => "Загрузка английской модели",
                "model" => "Загрузка русской модели",
                "checksum" => "Проверка SHA-256",
                "extract" => "Распаковка",
                "validate" => "Проверка файлов",
                _ => "Установка Vosk",
            };
            return Err(format!(
                "{step} • {}. Можно использовать сборку Windows-Voice.",
                reason.chars().take(180).collect::<String>()
            ));
        }
        check()?;
        Ok("Речь установлена. Нажмите «Микрофон».".into())
    }
    #[repr(C)]
    struct Format {
        tag: u16,
        channels: u16,
        rate: u32,
        per_sec: u32,
        align: u16,
        bits: u16,
        extra: u16,
    }
    #[repr(C)]
    struct Header {
        data: *mut i16,
        len: u32,
        used: u32,
        user: usize,
        flags: u32,
        loops: u32,
        next: usize,
        reserved: usize,
    }
    #[link(name = "winmm")]
    extern "system" {
        fn waveInOpen(
            p: *mut usize,
            id: u32,
            f: *const Format,
            cb: usize,
            i: usize,
            flags: u32,
        ) -> u32;
        fn waveInPrepareHeader(h: usize, p: *mut Header, size: u32) -> u32;
        fn waveInAddBuffer(h: usize, p: *mut Header, size: u32) -> u32;
        fn waveInStart(h: usize) -> u32;
        fn waveInReset(h: usize) -> u32;
        fn waveInUnprepareHeader(h: usize, p: *mut Header, size: u32) -> u32;
        fn waveInClose(h: usize) -> u32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryExW(p: *const u16, file: usize, flags: u32) -> usize;
        fn GetProcAddress(h: usize, n: *const u8) -> *const c_void;

    }
    // 20 ms frames, 300 ms pre-roll, 900 ms of trailing silence.
    #[derive(Default)]
    struct Gate {
        history: std::collections::VecDeque<i16>,
        samples: Vec<i16>,
        floor: f32,
        hits: usize,
        quiet: usize,
    }
    impl Gate {
        fn feed(&mut self, frame: &[i16]) -> bool {
            if frame.is_empty() { return false; }
            let mean = frame.iter().map(|&s|s as f32).sum::<f32>() / frame.len() as f32;
            let rms = (frame.iter().map(|&s|(s as f32-mean).powi(2)).sum::<f32>()/frame.len() as f32).sqrt();
            if self.samples.is_empty() {
                self.history.extend(frame.iter().copied());
                while self.history.len()>4800 {self.history.pop_front();}
                if rms > (self.floor * 2.8).max(85.) {
                    self.hits+=1;
                } else {
                    self.floor=0.92*self.floor+0.08*rms;
                    self.hits=self.hits.saturating_sub(1);
                }
                if self.hits>=4 { self.samples.extend(self.history.drain(..)); }
            } else {
                self.samples.extend_from_slice(frame);
                if rms > (self.floor*1.9).max(55.) { self.quiet=0; } else { self.quiet+=1; }
            }
            self.quiet>=45 || self.samples.len()>=16000*29
        }
        fn finish(mut self) -> Result<Vec<i16>,String> {
            if self.samples.len()<3200 {return Err("Речь не обнаружена. Проверьте микрофон Windows и повторите.".into());}
            let trim=self.quiet.saturating_sub(20)*320;
            self.samples.truncate(self.samples.len().saturating_sub(trim));
            Ok(self.samples)
        }
    }
    #[test]
    fn speech_boundaries() {
        let silence=[0i16;320];
        let tone=[800i16,-800].repeat(160);
        let mut g=Gate::default();
        for _ in 0..250 {assert!(!g.feed(&silence));}
        g.feed(&tone);
        for _ in 0..25 {g.feed(&silence);}
        assert!(g.samples.is_empty());
        for _ in 0..30 {assert!(!g.feed(&tone));}
        for _ in 0..22 {assert!(!g.feed(&silence));}
        for _ in 0..25 {assert!(!g.feed(&tone));}
        for _ in 0..44 {assert!(!g.feed(&silence));}
        assert!(g.feed(&silence));
        let result=g.finish().unwrap();
        assert_eq!(result.iter().filter(|s| **s!=0).count(),55*320);
        assert!(result.len()<16000*3);
        assert!(Gate::default().finish().is_err());
    }
    pub fn segment(pcm:&[i16])->Result<Vec<i16>,String>{
        let mut gate=Gate::default();
        for frame in pcm.chunks(320) { if gate.feed(frame){break;} }
        gate.finish()
    }
    fn capture(stop: &AtomicBool, background: bool, phase:&std::sync::atomic::AtomicU8) -> Result<Vec<i16>, String> {
        let mut gate=Gate::default();
        let mut h=0;
        let f=Format {tag:1,channels:1,rate:16000,per_sec:32000,align:2,bits:16,extra:0};
        let sz=std::mem::size_of::<Header>() as u32;
        // Buffers and their headers stay allocated until waveInReset returns them.
        let mut blocks=Box::new([[0i16;320];12]);
        let mut headers:Vec<Header>=blocks.iter_mut().map(|block|Header{
            data:block.as_mut_ptr(),len:640,used:0,user:0,flags:0,loops:0,next:0,reserved:0
        }).collect();
        let mut prepared=0;
        let mut code=0;
        unsafe {
            let err=waveInOpen(&mut h,u32::MAX,&f,0,0,0);
            if err!=0 {return Err(format!("Микрофон недоступен ({err}). Проверьте разрешение и устройство ввода Windows."));}
            let ptr=headers.as_mut_ptr();
            for i in 0..headers.len() {
                code=waveInPrepareHeader(h,ptr.add(i),sz);
                if code!=0 {break;}
                prepared+=1;
                code=waveInAddBuffer(h,ptr.add(i),sz);
                if code!=0 {break;}
            }
            if code==0 {code=waveInStart(h);}
            let start=std::time::Instant::now();
            let mut index=0;
            while code==0 && !stop.load(Ordering::Acquire) {
                if start.elapsed().as_secs()>=50 || (gate.samples.is_empty() && start.elapsed().as_secs()>=if background {5}else{20}) {break;}
                let p=ptr.add(index);
                if std::ptr::read_volatile(std::ptr::addr_of!((*p).flags)) & 1 == 0 {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                }
                let used=std::ptr::read_volatile(std::ptr::addr_of!((*p).used)) as usize/2;
                let frame=std::slice::from_raw_parts((*p).data,used.min(320));
                if gate.feed(frame){break;}
                if !gate.samples.is_empty(){phase.store(1,Ordering::Release);}
                (*p).used=0;
                code=waveInAddBuffer(h,p,sz);
                index=(index+1)%headers.len();
            }
            waveInReset(h);
            for i in 0..prepared {waveInUnprepareHeader(h,ptr.add(i),sz);}
            waveInClose(h);
        }
        phase.store(2,Ordering::Release);
        if code!=0 {return Err(format!("Ошибка записи микрофона ({code})"));}
        gate.finish()
    }
    pub fn listen_once(stop: Arc<AtomicBool>, phase:Arc<std::sync::atomic::AtomicU8>) -> Result<String, String> {
        listen_inner(stop, false, &phase)
    }
    pub fn listen_background(stop: Arc<AtomicBool>) -> Result<String, String> {
        listen_inner(stop, true, &std::sync::atomic::AtomicU8::new(0))
    }
    fn listen_inner(stop: Arc<AtomicBool>, background: bool, phase:&std::sync::atomic::AtomicU8) -> Result<String, String> {
        let pcm = capture(&stop, background,phase)?;
        if background && stop.load(Ordering::SeqCst) {
            return Err("Выключено".into());
        }
        if !background && whisper_ready() {
            match whisper(&pcm) {
                Ok(text) => return Ok(text),
                Err(e) if e.starts_with("Повторите") => return Err(e),
                Err(_) => {}
            }
        }
        run_pcm(&pcm)
    }

    pub fn whisper_ready() -> bool {
        let d = root().join("whisper");
        d.join("whisper-cli.exe").is_file() && d.join("model.bin").is_file()
    }
    fn wav(pcm: &[i16]) -> Result<Vec<u8>, String> {
        if pcm.len() < 3200 || pcm.len() > 16000 * 30 { return Err("Проверьте длину записи".into()); }
        let mean = pcm.iter().map(|&x| x as i64).sum::<i64>() as f32 / pcm.len() as f32;
        let mut energy = 0.0_f32;
        let mut peak = 0.0_f32;
        for &x in pcm {
            let v = x as f32 - mean;
            energy += v*v;
            peak = peak.max(v.abs());
        }
        if peak < 70.0 || (energy / pcm.len() as f32).sqrt() < 12.0 {
            return Err("Слишком тихо. Проверьте микрофон.".into());
        }
        let gain = (27000.0 / peak).clamp(0.75, 8.0);
        let len = (pcm.len() * 2) as u32;
        let mut b = b"RIFF".to_vec();
        b.extend((len + 36).to_le_bytes());
        b.extend(b"WAVEfmt ");
        b.extend(16u32.to_le_bytes());
        b.extend([1,0,1,0]);
        b.extend(16000u32.to_le_bytes());
        b.extend(32000u32.to_le_bytes());
        b.extend([2,0,16,0]);
        b.extend(b"data");
        b.extend(len.to_le_bytes());
        for &x in pcm { b.extend((((x as f32 - mean)*gain) as i16).to_le_bytes()); }
        Ok(b)
    }
    fn plausible(text: &str) -> bool {
        let letters = text.chars().filter(|c| c.is_alphabetic()).count();
        let supported = text.chars().filter(|c| c.is_ascii_alphabetic() || ('А'..='я').contains(c) || matches!(*c, 'ё'|'Ё')).count();
        let tokens: Vec<_> = text.split_whitespace().collect();
        (letters == 0 && text.chars().any(|c| c.is_ascii_digit()) || supported * 5 >= letters * 4 && letters > 0)
            && !tokens.windows(4).any(|s| s.iter().all(|w| w == &s[0]))
    }
    #[test]
    fn reject_repeated_output() {
        assert!(!plausible("ḍ ḍ ḍ ḍ ḍ ḍ"));
        assert!(!plausible("да да да да да"));
        assert!(plausible("Открой Microsoft Edge"));
        assert!(plausible("Open the calculator"));
    }
    pub fn whisper(pcm: &[i16]) -> Result<String, String> {
        let first = decode_audio(pcm,"auto")?;
        if plausible(&first) { return Ok(clean_command(first)); }
        let retry = decode_audio(pcm,"ru")?;
        // Never auto-submit a phrase when the first language pass was corrupt.
        Err(format!("Повторите фразу или введите вручную. Вариант без выполнения: {}",
            if plausible(&retry) {retry} else {String::from("не удалось разобрать")} ))
    }
    fn clean_command(text: String) -> String {
        let lower = text.to_lowercase();
        let text = if (lower.starts_with("откой ") || lower.starts_with("откой,")) &&
            ["блокнот","калькулятор","калкулятор","браузер","проводник"].iter().any(|name|lower.contains(name)) {
            format!("Открой{}", &text["откой".len()..])
        } else { text };
        if text.to_lowercase().starts_with("открой") || text.to_lowercase().starts_with("запусти") {
            text.split_inclusive(|c:char| !c.is_alphabetic()).map(|part| {
                let word=part.trim_end_matches(|c:char| !c.is_alphabetic());
                match word.to_lowercase().as_str() {
                    "калкулятор"|"колкулятор"|"колькулятор" => format!("калькулятор{}", &part[word.len()..]),
                    _=>part.to_owned(),
                }
            }).collect::<String>()
        } else { text }
    }
    #[test]
    fn spoken_app_names() {
        assert_eq!(clean_command("Открой, пожалуйста, «Калкулятор» и «Блокнот».".into()), "Открой, пожалуйста, «калькулятор» и «Блокнот».");
        assert_eq!(clean_command("Введи Калкулятор".into()),"Введи Калкулятор");
    }
    fn decode_audio(pcm: &[i16], language: &str) -> Result<String, String> {
        use std::{io::Write, process::Stdio};
        let audio = wav(pcm)?;
        let d = root().join("whisper");
        // A non-dash basename keeps the CLI segment callback enabled for stdin.
        let threads=std::thread::available_parallelism().map_or(2,|n|n.get().min(4)).to_string();
        let mut child = quiet(d.join("whisper-cli.exe").to_str().ok_or("Путь к Whisper")?)
            .current_dir(&d)
            .args(["-m","model.bin","-l",language,"-t",&threads,"-bs","3","-bo","1","-nf","-nt","-np","-of","transcript","-f","-"])
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
            .spawn().map_err(error)?;
        // Drain both streams while the recognizer runs. Windows pipes may fill before exit.
        let mut stdout=child.stdout.take().ok_or("Нет канала ответа")?;
        let reader=std::thread::spawn(move || {
            use std::io::Read;
            let mut buf=Vec::new();
            stdout.read_to_end(&mut buf).map(|_|buf)
        });
        let mut stderr=child.stderr.take().ok_or("Нет канала диагностики")?;
        let log=std::thread::spawn(move || std::io::copy(&mut stderr,&mut std::io::sink()));
        let sent = child.stdin.take().ok_or("Нет канала звука")?.write_all(&audio);
        let start = std::time::Instant::now();
        while child.try_wait().map_err(error)?.is_none() {
            if start.elapsed() > Duration::from_secs(90) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Whisper не ответил".into());
            }
            std::thread::sleep(Duration::from_millis(40));
        }
        let status=child.wait().map_err(error)?;
        let bytes=reader.join().map_err(|_|"Сбой чтения Whisper")?.map_err(error)?;
        let _=log.join();
        sent.map_err(error)?;
        if !status.success() { return Err(format!("Whisper {status}")); }
        let text = String::from_utf8_lossy(&bytes).split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() || text.starts_with('[') { return Err("Повторите фразу. Речь не распознана.".into()); }
        Ok(text)
    }
    #[test]
    fn speech_levels() {
        assert!(wav(&[100;16000]).is_err());
        let w = wav(&[100,-100].repeat(8000)).unwrap();
        assert_eq!(&w[0..4],b"RIFF");
        assert_eq!(w.len(),32044);
        assert_eq!(&w[44..46],&800i16.to_le_bytes());
    }

    pub fn check() -> Result<(), String> {
        if !ready() {
            return Err("Missing Vosk files".into());
        }
        match run_pcm(&vec![0; 16000]) {
            Ok(_) => Ok(()),
            Err(e) if e.starts_with("Не разобрал") => Ok(()),
            Err(e) => Err(e),
        }
    }
    fn run_pcm(pcm: &[i16]) -> Result<String, String> {
        let data = pcm.to_vec();
        std::thread::Builder::new()
            .name("vosk".into())
            .stack_size(16 * 1024 * 1024)
            .spawn(move || run_large_stack(&data))
            .map_err(error)?
            .join()
            .map_err(|_| "Vosk worker failed")?
    }
    fn run_large_stack(pcm: &[i16]) -> Result<String, String> {
        static LIB: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        let folder = data_root().join("speech").join("vosk");
        unsafe {
            let h = if let Some(h) = LIB.get() {
                *h
            } else {
                let mut module = 0;
                for name in [
                    "libwinpthread-1.dll",
                    "libgcc_s_seh-1.dll",
                    "libstdc++-6.dll",
                    "libvosk.dll",
                ] {
                    let file = folder.join(name);
                    if !file.is_file() {
                        return Err(format!("Нет файла {}", file.display()));
                    }
                    let wide: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
                    module = LoadLibraryExW(wide.as_ptr(), 0, 0x900);
                    if module == 0 {
                        return Err(format!(
                            "Не загружается {name} • {}",
                            io::Error::last_os_error()
                        ));
                    }
                }
                let _ = LIB.set(module);
                module
            };
            let mut tokens = recognize(h, pcm, false)?;
            tokens.extend(recognize(h, pcm, true)?);
            let text = combine(tokens);
            if text.is_empty() { Err("Не разобрал речь. Повторите команду.".into()) }
            else { Ok(text) }
        }
    }

    #[derive(Clone)]
    struct Word {
        start: f32, end: f32, conf: f32, en: bool, text: String,
    }
    fn words(json: &str, en: bool) -> Vec<Word> {
        json.split('{').filter_map(|obj| {
            let obj = obj.split_once('}')?.0;
            let value = |key: &str| obj.split_once(key)?.1.split_once(':').map(|(_, v)| v.trim_start());
            let number = |key: &str| value(key)?.split(',').next()?.trim().parse::<f32>().ok();
            let text = value("\"word\"")?.strip_prefix('"')?.split('"').next()?.to_owned();
            let start = number("\"start\"")?;
            let end = number("\"end\"")?;
            let conf = number("\"conf\"")?;
            (end > start && !text.is_empty()).then_some(Word {start, end, conf, en, text})
        }).collect()
    }
    // Choose non-overlapping words, penalizing isolated switches of language.
    fn combine(mut all: Vec<Word>) -> String {
        all.sort_by(|a,b| a.end.total_cmp(&b.end));
        let mut paths: Vec<(f32, Option<usize>)> = vec![];
        let mut best = None;
        let mut high = 0.0;
        for (i,w) in all.iter().enumerate() {
            let mut score = 0.0;
            let mut prev = None;
            for (j,p) in all[..i].iter().enumerate() {
                if p.end > w.start + 0.045 { continue; }
                let s = paths[j].0 - if p.en == w.en { 0.0 } else { 0.09 };
                if s > score { score = s; prev = Some(j); }
            }
            let bonus = match w.text.as_str() {
                "open"|"launch"|"открой"|"запусти"|"сверни"|"разверни" if w.start < 1.5 => 0.14,
                "microsoft"|"edge"|"chrome"|"telegram"|"discord"|"firefox"|"google"|"steam" => 0.11,
                _ => 0.0,
            };
            score += (w.end-w.start) * (0.05 + w.conf) + bonus*w.conf;
            paths.push((score,prev));
            if score > high { best = Some(i); high = score; }
        }
        let mut result = vec![];
        while let Some(i) = best {
            result.push(all[i].text.as_str());
            best = paths[i].1;
        }
        result.reverse();
        result.join(" ")
    }
    #[test]
    fn mixed_speech() {
        let mut tokens = words(r#"{"result":[{"conf":1,"start":0,"end":0.5,"word":"открой"},{"conf":0.4,"start":0.5,"end":1,"word":"стим"}]}"#,false);
        tokens.extend(words(r#"{"result":[{"conf":0.3,"start":0,"end":0.5,"word":"a"},{"conf":1,"start":0.5,"end":1,"word":"steam"}]}"#,true));
        assert_eq!(combine(tokens), "открой steam");
    }
    unsafe fn recognize(h: usize, pcm: &[i16], en: bool) -> Result<Vec<Word>, String> {
        macro_rules! fun {
            ($n:literal,$t:ty) => {{
                let ptr = GetProcAddress(h, concat!($n, "\0").as_ptr());
                if ptr.is_null() {
                    return Err(format!("Missing Vosk function {}", $n));
                }
                std::mem::transmute::<*const c_void, $t>(ptr)
            }};
        }
        let model = fun!("vosk_model_new", extern "C" fn(*const u8) -> usize);
        let new = fun!("vosk_recognizer_new", extern "C" fn(usize, f32) -> usize);
        let accept = fun!(
            "vosk_recognizer_accept_waveform",
            extern "C" fn(usize, *const u8, i32) -> i32
        );
        let final_result = fun!(
            "vosk_recognizer_final_result",
            extern "C" fn(usize) -> *const i8
        );
        let free = fun!("vosk_recognizer_free", extern "C" fn(usize));
        let set_words = fun!("vosk_recognizer_set_words", extern "C" fn(usize, i32));
        static EN: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        static MODEL: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        let m = if en {
            *EN.get_or_init(|| model(b"speech/vosk-model-small-en-us-0.15\0".as_ptr()))
        } else { *MODEL.get_or_init(|| model(b"speech/vosk-model-small-ru-0.22\0".as_ptr())) };
        if m == 0 {
            return Err(String::from(if en { "Не загрузилась английская модель" } else { "Не загрузилась русская модель" }));
        }
        let rec = new(m, 16000.);
        if rec == 0 {
            return Err("Ошибка распознавания".into());
        }
        set_words(rec, 1);
        let rc = accept(rec, pcm.as_ptr().cast(), std::mem::size_of_val(pcm) as i32);
        let raw = final_result(rec);
        let json = if raw.is_null() {
            String::new()
        } else {
            CStr::from_ptr(raw).to_string_lossy().into_owned()
        };
        free(rec);

        if json.is_empty() || !json.contains("\"text\"") {
            return Err("Invalid Vosk result".into());
        }
        if rc < 0 { return Err("Ошибка обработки звука Vosk".into()); }
        Ok(words(&json, en))
    }
}
