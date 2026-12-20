const DESKTOP: usize = 4;
fn source_name(i: usize) -> &'static str {
    match i {
        0 => "Браузер",
        1 => "Qwen 2.5   ·   1.5B",
        2 => "DeepSeek R1   ·   1.5B",
        3 => "Qwen 2.5   ·   3B",
        _ => "ChatGPT   ·   приложение",
    }
}
fn action_intent(q: &str) -> bool {
    let t = q.trim().to_lowercase();
    let t = t.replace(", ", " ");
    let s = t.strip_prefix("пожалуйста ").unwrap_or(&t);
    s.starts_with("/пк ")
        || is_launch(s)
        || s.starts_with("найди ")
        || s.split_whitespace().next().is_some_and(|w| {
            matches!(
                w,
                "введи" | "набери" | "напечатай" | "type" | "dictate" | "наведи" | "прокрути" | "click" | "press"
                    | "поменяй"
                    | "измени"
                    | "настрой"
                    | "разверни"
                    | "сверни"
                    | "переключи"
                    | "перемести"
                    | "переведи"
                    | "нажми"
                    | "кликни"
                    | "сделай"
                    | "смени"
                    | "восстанови"
                    | "выбери"
                    | "выключи"
                    | "передвинь"
                    | "отключи"
                    | "удали"
                    | "очисти"
                    | "сотри"
                    | "отформатируй"
                    | "удалить"
                    | "delete"
                    | "rm"
                    | "open"
                    | "run"
            )
        })
        || s.len() >= 8
            && s.lines()
                .all(|l| l.bytes().all(|c| matches!(c, b'0' | b'1')))
}
#[cfg(windows)]
fn show_chatgpt() {
    let _=quiet("powershell.exe").args(["-NoProfile","-NonInteractive","-Command",r#"$app=Get-StartApps | Where-Object { $_.Name -eq 'ChatGPT' -and $_.AppID -like 'OpenAI.ChatGPT*' } | Select-Object -First 1; if ($app) { Start-Process explorer.exe -ArgumentList ('shell:AppsFolder\'+$app.AppID) }"#]).spawn();
}
#[derive(Default)]
struct Desk {
    request: String,
    answer: String,
    copy: bool,
}
impl App {
    fn open_settings(&mut self, section: usize) {
        self.prefs.settings = true;
        self.section = section;
    }
    fn source_picker(&mut self, ui: &mut egui::Ui, ready: bool) {
        let linked = {
            let l = self.link.lock().unwrap();
            if l.online() {
                Some(l.tab.clone())
            } else {
                None
            }
        };
        let title = if self.pick == 0 {
            linked
                .map(|n| format!("Браузер   ·   {n}"))
                .unwrap_or("Браузер".into())
        } else {
            source_name(self.pick).into()
        };
        ui.add_enabled_ui(ready, |ui| {
            egui::ComboBox::from_id_salt("source")
                .selected_text(RichText::new(title).size(15.).strong())
                .width(210.)
                .show_ui(ui, |ui| {
                    ui.weak("Источник");
                    for i in [0, DESKTOP, 1, 2, 3] {
                        if ui
                            .selectable_label(self.pick == i, source_name(i))
                            .clicked()
                        {
                            self.pick = i;
                            self.status.clear();
                            ui.close()
                        }
                    }
                    ui.separator();
                    if ui.button("Подключить браузер").clicked() {
                        self.pick=0;
                        self.open_settings(0);
                        self.link.lock().unwrap().arm();
                        self.status.clear();
                        ui.close()
                    }
                });
        });
    }
    fn settings(&mut self, ctx: &egui::Context, ready: bool) {
        if !self.prefs.settings {
            return;
        }
        let mut opened = true;
        egui::Window::new("Настройки").open(&mut opened).collapsible(false).resizable(true).default_width(510.).default_height(420.).anchor(egui::Align2::CENTER_CENTER,[0.,0.]).show(ctx,|ui|{
ui.horizontal_wrapped(|ui|for(i,s)in ["Подключение","Голос","Оформление","Компьютер"].iter().enumerate(){ui.selectable_value(&mut self.section,i,*s);});
ui.separator();
egui::ScrollArea::vertical().id_salt("prefs-body").max_height((ctx.content_rect().height()-190.).max(200.)).show(ui,|ui|{
ui.add_space(6.);
match self.section{
0=>{
ui.strong("Браузер • без ключа API");
let mut link=self.link.lock().unwrap();
if link.online(){
    ui.label(format!("Подключено • {}",link.tab));
    if ui.add_enabled(ready,egui::Button::new("Отключить")).clicked(){link.reset();self.status.clear();}
}else{
    ui.label("1. Откройте отдельный чат ChatGPT, Gemini или DeepSeek.");
    ui.label("2. Нажмите значок пламени в расширениях браузера → «Подключить вкладку». Вставлять код в чат не нужно.");
    if link.pairing_seconds()>0 {
        ui.strong(format!("Ожидаю вкладку • {} с",link.pairing_seconds()));
        if ui.button("Отменить подключение").clicked(){link.reset();}
    }else if ui.add_enabled(ready,egui::Button::new("Подключить без кода")).clicked(){
        link.arm();self.pick=0;self.status.clear();
    }
    ui.collapsing("Как установить расширение",|ui|{
        ui.label("Chrome или Edge → Расширения → Управление расширениями → Режим разработчика → Загрузить распакованное расширение. Выберите папку Chromium. Если расширение уже установлено, обновите его и перезагрузите вкладку чата.");
        if ui.button("Открыть папку Chromium").clicked(){
            let folder=root().join("Chromium");
            if let Some(path)=folder.to_str(){let _=open(path);}
        }
        ui.label("Firefox → about:debugging → Этот Firefox → Загрузить временное дополнение → Firefox/manifest.json.");
        if ui.button("Открыть папку Firefox").clicked(){
            let folder=root().join("Firefox");
            if let Some(path)=folder.to_str(){let _=open(path);}
        }
    });
    ui.collapsing("Подключение по коду вручную",|ui|{
        ui.label("Значок пламени → Ввести код вручную → Ctrl+V → Подключить вкладку.");
        if link.tab.is_empty(){
            ui.horizontal_wrapped(|ui|{
                ui.monospace(&link.code);
                if ui.button("Скопировать код").clicked(){self.status=pairing_clipboard(ctx,&link.code);}
            });
        }
        if ui.add_enabled(ready,egui::Button::new("Новый код")).clicked(){link.reset();self.status=pairing_clipboard(ctx,&link.code);}
        if !self.status.is_empty(){ui.label(&self.status);}
    });
}
drop(link);
ui.horizontal_wrapped(|ui|{ui.hyperlink_to("ChatGPT","https://chatgpt.com/");ui.hyperlink_to("Gemini","https://gemini.google.com/app");ui.hyperlink_to("DeepSeek","https://chat.deepseek.com/");});
ui.separator();ui.strong("Приложение ChatGPT");ui.label("Выберите его в списке источников. Запрос скопируется. Вставьте его в ChatGPT и верните ответ в это окно. Автоматический обмен доступен через расширение браузера.");
ui.separator();ui.strong("Локальные модели");
ui.label("Для работы нужен llama-cli. Модель загрузится при первом запросе.");
ui.hyperlink_to("Скачать llama.cpp","https://github.com/ggml-org/llama.cpp/releases");
for(i,n)in PICKS.iter().enumerate(){ui.horizontal(|ui|{
ui.label(source_name(i+1));
if ui.add_enabled(ready,egui::Button::new("Загрузить")).clicked(){let name=*n;self.download=true;self.status="Загрузка модели…".into();self.job=Some(std::thread::spawn(move||local(name,"")));}
});}
},
1=>{
#[cfg(windows)]{
ui.strong("Распознавание речи");
let installed=speech::ready();
ui.label(if installed && speech::whisper_ready(){"Whisper Small • Русский + English • резерв Vosk"}else if installed{"Vosk установлен • Русский + English"}else{"Установите Vosk для русского и английского языков."});
if !installed&&ui.add_enabled(ready,egui::Button::new("Установить Vosk")).clicked(){self.voice.stop.store(false,Ordering::SeqCst);self.status="Загружаю и проверяю файлы Vosk…".into();self.voice.job=Some(std::thread::spawn(speech::install))}
ui.separator();let p=&mut self.prefs;
if ui.add_enabled(!self.voice.record&&installed,egui::Checkbox::new(&mut p.background,"Фоновый режим")).changed(){p.epoch.fetch_add(1,Ordering::SeqCst);p.muted.store(true,Ordering::SeqCst);p.enabled.store(p.background,Ordering::SeqCst);p.notice.clear();if p.background&&p.events.is_none(){background_thread(p,ctx.clone())}}
ui.label("Ctrl + Alt + M переключает микрофон. Скажите «Выключи микрофон», чтобы остановить запись. В фоне любой голос рядом может запустить установленное приложение.");
if p.background&&ui.button("Свернуть").clicked(){ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true))}
}
#[cfg(not(windows))]ui.label("Диктовка Linux использует nerd-dictation и русскую модель Vosk.");
},
2=>{ui.strong("Тема приложения");ui.horizontal(|ui|{for(light,name)in [(false,"Тёмная"),(true,"Светлая")]{if ui.selectable_label(self.prefs.light==light,name).clicked(){self.prefs.light=light;self.theme(ctx);let _=fs::write(root().join("orbit-theme.txt"),if light{"light"}else{"dark"});}}});
if ui.add_enabled(ready,egui::Button::new("Очистить локальный чат")).clicked(){self.chats[self.idx].messages.clear();self.q.clear();self.status.clear()}
ui.small("История в выбранном сервисе останется на месте.");
},
_=>{ui.strong("Управление компьютером");ui.label("Напишите «открой блокнот» или начните сложное поручение с /пк. Для поиска напишите «найди в интернете …». Можно указать несколько окон, например «сверни блокнот и разверни телеграм».");
ui.add_enabled_ui(ready,|ui|{ui.checkbox(&mut self.mouse,"Разрешить движение и подтверждённые клики");self.tools_ui(ui);
ui.collapsing("Запуск приложений",|ui|{if ui.button("Обновить список").clicked(){self.apps=catalog()}
for a in &self.apps{if ui.button(&a.label).clicked(){self.status=launch(a).unwrap_or_else(|e|e)}}});});
}}
if !self.status.is_empty(){ui.separator();ui.label(&self.status);}
});
});
        self.prefs.settings = opened;
    }
    fn draw(&mut self, ui: &mut egui::Ui) {
        self.poll();
        self.advance();
        let ctx = ui.ctx().clone();
        let ready = !self.busy() && self.list.is_empty() && self.desk.request.is_empty();
        ctx.request_repaint_after(Duration::from_millis(if self.flow.running {
            40
        } else if self.busy() {
            160
        } else {
            950
        }));
        let light = self.prefs.light;
        let rgb = Color32::from_rgb;
        let accent = if light {
            rgb(173, 58, 18)
        } else {
            rgb(255, 154, 88)
        };
        let surface = if light {
            Color32::WHITE
        } else {
            rgb(34, 36, 47)
        };
        let rim = if light {
            rgb(217, 222, 230)
        } else {
            rgb(60, 63, 78)
        };
        let active = self.prefs.background && !self.prefs.muted.load(Ordering::SeqCst);
        if let Some(rx) = &self.prefs.events {
            while let Ok(t) = rx.try_recv() {
                self.prefs.notice = t
            }
        }
        let title = if active || self.voice.record {
            "Playing with Fire  •  Микрофон включён"
        } else {
            "Playing with Fire"
        };
        if self.mic_title != (active || self.voice.record) {
            self.mic_title = active || self.voice.record;
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.into()))
        }
        if self.desk.copy {
            ctx.copy_text(self.desk.request.clone());
            self.desk.copy = false;
            #[cfg(windows)]
            show_chatgpt();
        }
        ui.spacing_mut().button_padding = egui::vec2(13., 9.);
        ui.spacing_mut().item_spacing = egui::vec2(9., 10.);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(ui.visuals().panel_fill)
                    .inner_margin(18),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let tex = self.prefs.logo.get_or_insert_with(|| {
                        ctx.load_texture(
                            "avatar",
                            egui::ColorImage::from_rgba_unmultiplied([128, 128], ICON_PIXELS),
                            egui::TextureOptions::LINEAR,
                        )
                    });
                    ui.add(egui::Image::new((tex.id(), egui::vec2(40., 40.))).corner_radius(12));
                    ui.label(RichText::new("Playing with Fire").size(19.).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Настройки").clicked() {
                            self.prefs.settings = true
                        }
                        self.source_picker(ui, ready);
                    });
                });
                ui.add_space(4.);
                ui.separator();
                let width = ui.available_width().min(810.);
                ui.vertical_centered(|ui| {
                    ui.set_max_width(width);
                    let height = ui.available_height();
                    let extra = if !self.list.is_empty() {
                        200.
                    } else if !self.desk.request.is_empty() {
                        154.
                    } else {
                        0.
                    };
                    let history = (height - 192. - extra).max(56.);
                    egui::ScrollArea::vertical()
                        .id_salt("conversation")
                        .max_height(history)
                        .auto_shrink([false, false])
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            let m = &self.chats[self.idx].messages;
                            if m.is_empty() {
                                ui.add_space((history * 0.33).max(10.));
                                ui.vertical_centered(|ui| {
                                    ui.label(RichText::new("Чем могу помочь?").size(32.).strong());
                                    ui.label(
                                        RichText::new(
                                            "Задайте вопрос или попросите открыть приложение",
                                        )
                                        .size(16.)
                                        .weak(),
                                    );
                                });
                            } else {
                                for (who, t) in m {
                                    message(ui, light, who, t)
                                }
                            }
                        });
                    if !self.alternatives.is_empty() {
                        let mut choice=None;
                        ui.horizontal_wrapped(|ui|{
                            ui.weak("Похожие программы");
                            for a in &self.alternatives {
                                if ui.button(&a.label).clicked(){choice=Some(a.clone());}
                            }
                        });
                        if let Some(a)=choice {
                            let info=launch(&a).unwrap_or_else(|e|e);
                            self.chats[self.idx].messages.push(("Playing with Fire".into(),format!("{} • {info}",a.label)));
                            self.alternatives.clear();
                            self.status.clear();
                        }
                    }
                    if !self.list.is_empty() {
                        self.plan_ui(ui)
                    }
                    if !self.desk.request.is_empty() {
                        ui.label("Вставьте запрос в ChatGPT и скопируйте ответ сюда.");
                        ui.add(
                            egui::TextEdit::multiline(&mut self.desk.answer)
                                .desired_rows(2)
                                .desired_width(f32::INFINITY)
                                .hint_text("Ответ из приложения ChatGPT"),
                        );
                        ui.horizontal(|ui| {
                            if ui.button("Скопировать запрос").clicked() {
                                ctx.copy_text(self.desk.request.clone())
                            }
                            if ui
                                .add_enabled(
                                    !self.desk.answer.trim().is_empty(),
                                    egui::Button::new("Принять ответ"),
                                )
                                .clicked()
                            {
                                let t = std::mem::take(&mut self.desk.answer);
                                self.desk = Desk::default();
                                self.reply("ChatGPT".into(), t)
                            }
                            if ui.button("Отмена").clicked() {
                                self.desk = Desk::default();
                                self.status.clear()
                            }
                        });
                    }
                    if !self.status.is_empty() {
                        ui.add(
                            egui::Label::new(RichText::new(&self.status).color(accent)).truncate(),
                        )
                        .on_hover_text(&self.status);
                    } else if self.prefs.background {
                        ui.small(&self.prefs.notice);
                    }
                    egui::Frame::new()
                        .fill(surface)
                        .stroke(egui::Stroke::new(1., rim))
                        .corner_radius(22)
                        .inner_margin(15)
                        .show(ui, |ui| {
                            ui.set_width((width - 34.).max(200.));
                            let input = ui.add(
                                egui::TextEdit::multiline(&mut self.q)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(2)
                                    .font(egui::FontId::proportional(17.))
                                    .frame(egui::Frame::new())
                                    .hint_text("Напишите сообщение…"),
                            );
                            ui.horizontal(|ui| {
                                #[cfg(windows)]
                                {
                                    if self.prefs.background {
                                        if ui
                                            .button(if active {
                                                "Выключить микрофон"
                                            } else {
                                                "Включить микрофон"
                                            })
                                            .clicked()
                                        {
                                            self.prefs.epoch.fetch_add(1, Ordering::SeqCst);
                                            self.prefs.muted.fetch_xor(true, Ordering::SeqCst);
                                        }
                                    } else if self.voice.record {
                                        if self.voice.phase.load(Ordering::Acquire)<2 && ui.button("Завершить").clicked() {
                                            self.voice.stop.store(true, Ordering::SeqCst)
                                        }
                                        if ui.button("Отменить").clicked() {
                                            self.voice.record = false;
                                            self.voice.stop.store(true, Ordering::SeqCst)
                                        }
                                    } else if ui
                                        .add_enabled(ready, egui::Button::new("Микрофон"))
                                        .clicked()
                                    {
                                        if speech::ready() {
                                            self.voice.stop = Arc::new(AtomicBool::new(false));
                                            self.voice.record = true;
                                            let stop = self.voice.stop.clone();
                                            self.voice.phase=Arc::new(std::sync::atomic::AtomicU8::new(0));
                                            let phase=self.voice.phase.clone();
                                            self.status = "Жду начала речи…".into();
                                            self.voice.job = Some(std::thread::spawn(move || {
                                                speech::listen_once(stop,phase)
                                            }))
                                        } else {
                                            self.open_settings(1)
                                        }
                                    }
                                }
                                #[cfg(not(windows))]
                                if ui.button("Диктовка").clicked() {
                                    input.request_focus();
                                    if Command::new("nerd-dictation")
                                        .args(["begin", "--timeout", "3"])
                                        .spawn()
                                        .is_err()
                                    {
                                        self.status = "Нужен nerd-dictation".into()
                                    }
                                }
                                if self.busy() {
                                    ui.spinner();
                                }
                                if self.waiting.is_some() && ui.button("Отменить").clicked()
                                {
                                    self.waiting = None;
                                    self.link.lock().unwrap().request.clear();
                                    self.status.clear()
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let enabled = ready && !self.q.trim().is_empty();
                                        let send = ui.add_enabled(
                                            enabled,
                                            egui::Button::new(
                                                RichText::new("Отправить").strong().color(
                                                    if light {
                                                        Color32::WHITE
                                                    } else {
                                                        rgb(34, 20, 12)
                                                    },
                                                ),
                                            )
                                            .fill(accent),
                                        );
                                        if send.clicked()
                                            || enabled
                                                && input.has_focus()
                                                && ui.input(|i| {
                                                    i.modifiers.ctrl
                                                        && i.key_pressed(egui::Key::Enter)
                                                })
                                        {
                                            self.submit();
                                            input.request_focus();
                                        }
                                        ui.weak("Ctrl + Enter");
                                    },
                                );
                            });
                        });
                });
            });
        self.settings(&ctx, ready);
    }
}
#[test]
fn one_chat_routes_text() {
    assert!(!action_intent("Почему небо голубое?"));
    assert!(action_intent("разверни окно"));
    assert!(action_intent("найди погоду"));
    assert!(action_intent("/пк настрой приложение"));
    let mut a = App {
        pick: DESKTOP,
        chats: vec![Chat::default()],
        q: "Привет".into(),
        ..Default::default()
    };
    a.submit();
    assert_eq!(a.mode, 0);
    assert!(a.desk.request.contains("Привет"));
    assert!(a.desk.copy);
    a.desk = Desk::default();
    a.q = "разверни окно".into();
    a.submit();
    assert_eq!(a.mode, 1);
    assert!(a.desk.request.contains("00000001"));
}
#[test]
fn missing_browser_preserves_input() {
    let mut a = App {
        chats: vec![Chat::default()],
        q: "Как дела?".into(),
        ..Default::default()
    };
    a.submit();
    assert_eq!(a.q, "Как дела?");
    assert!(a.prefs.settings);
    assert!(a.chats[0].messages.is_empty());
}

fn pairing_clipboard(ctx:&egui::Context,code:&str)->String {
    if code.len()!=16 || !code.bytes().all(|b| b.is_ascii_hexdigit()) {
        return "Запросите новый код".into();
    }
    #[cfg(not(windows))]
    {ctx.copy_text(code.to_owned()); "Код передан в буфер обмена".into()}
    #[cfg(windows)]
    {
        let _=ctx;
        #[link(name="user32")]
        extern "system" {
            fn OpenClipboard(hwnd:usize)->i32;
            fn GetActiveWindow()->usize;
            fn EmptyClipboard()->i32;
            fn CloseClipboard()->i32;
            fn SetClipboardData(format:u32,block:usize)->usize;
            fn GetClipboardData(format:u32)->usize;
        }
        #[link(name="kernel32")]
        extern "system" {
            fn GlobalAlloc(flags:u32,size:usize)->usize;
            fn GlobalLock(block:usize)->*mut u16;
            fn GlobalUnlock(block:usize)->i32;
            fn GlobalFree(block:usize)->usize;
        }
        let wide:Vec<_>=code.encode_utf16().chain([0]).collect();
        unsafe {
            let hwnd=GetActiveWindow();
            if hwnd!=0 {
                for _ in 0..5 {
                    if OpenClipboard(hwnd)==0 {
                        std::thread::sleep(Duration::from_millis(8));
                        continue;
                    }
                    let mem=GlobalAlloc(2,wide.len()*2);
                    let mut transferred=false;
                    let mut ok=false;
                    if mem!=0 {
                        let p=GlobalLock(mem);
                        if !p.is_null() {
                            std::ptr::copy_nonoverlapping(wide.as_ptr(),p,wide.len());
                            GlobalUnlock(mem);
                            transferred=EmptyClipboard()!=0 && SetClipboardData(13,mem)!=0;
                            if transferred {
                                let actual=GetClipboardData(13);
                                if actual!=0 {
                                    let q=GlobalLock(actual);
                                    if !q.is_null() {
                                        ok=std::slice::from_raw_parts(q,wide.len())==wide.as_slice();
                                        GlobalUnlock(actual);
                                    }
                                }
                            }
                        }
                        if !transferred { GlobalFree(mem); }
                    }
                    CloseClipboard();
                    if ok {return "Код скопирован и проверен • Ctrl+V в расширении".into();}
                    break;
                }
            }
        }
        "Не удалось записать код в буфер. Нажмите «Подключить без кода».".into()
    }
}
