#[derive(Default)]
struct Preferences {
    logo: Option<egui::TextureHandle>,
    light: bool,
    epoch: Arc<std::sync::atomic::AtomicUsize>,
    settings: bool,
    background: bool,
    enabled: Arc<AtomicBool>,
    muted: Arc<AtomicBool>,
    shutdown: Arc<AtomicBool>,
    events: Option<std::sync::mpsc::Receiver<String>>,
    notice: String,
}
impl Drop for Preferences {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        self.muted.store(true, Ordering::SeqCst);
    }
}
fn off_words(t: &str) -> bool {
    matches!(
        norm(t).as_str(),
        "mutemicrophone" | "turnoffmicrophone" | "stoplistening" | "выключимикрофон"
            | "выключитьмикрофон"
            | "отключимикрофон"
            | "стопмикрофон"
            | "орбитавыключимикрофон"
            | "орбитвыключимикрофон"
    )
}
#[cfg(windows)]
fn background_thread(pref: &mut Preferences, ctx: egui::Context) {
    let epoch = pref.epoch.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    pref.events = Some(rx);
    let (enabled, mute, end) = (
        pref.enabled.clone(),
        pref.muted.clone(),
        pref.shutdown.clone(),
    );
    std::thread::spawn(move || {
        let emit = |s: String| {
            let _ = tx.send(s);
            ctx.request_repaint();
        };
        let mut held = false;
        let mut job: Option<std::thread::JoinHandle<Result<String, String>>> = None;
        let mut generation = 0;
        let mut discard = false;
        let mut previous = false;
        while !end.load(Ordering::SeqCst) {
            let active = enabled.load(Ordering::SeqCst);
            if active {
                let down = unsafe {
                    GetAsyncKeyState(0x11) < 0
                        && GetAsyncKeyState(0x12) < 0
                        && GetAsyncKeyState(0x4d) < 0
                };
                if down && !held {
                    if speech::ready() {
                        epoch.fetch_add(1, Ordering::SeqCst);
                        mute.fetch_xor(true, Ordering::SeqCst);
                    } else {
                        emit("Сначала установите речь Vosk".into())
                    }
                }
                held = down;
            }
            let live = active && !mute.load(Ordering::SeqCst);
            if !live {
                discard = true
            }
            if live != previous {
                previous = live;
                emit(
                    if live {
                        "Микрофон включён"
                    } else {
                        "Микрофон выключен"
                    }
                    .into(),
                )
            }
            if job.as_ref().is_some_and(|j| j.is_finished()) {
                let r = job
                    .take()
                    .unwrap()
                    .join()
                    .unwrap_or(Err("Сбой распознавания".into()));
                if live
                    && !discard
                    && generation == epoch.load(Ordering::SeqCst)
                    && !mute.load(Ordering::SeqCst)
                {
                    match r {
                        Ok(t) if off_words(&t) => {
                            mute.store(true, Ordering::SeqCst);
                            emit("Микрофон выключен".into())
                        }
                        Ok(t) => {
                            if is_launch(&t) {
                                let apps = catalog();
                                if let Some(b) = direct(&t, &apps) {
                                    if generation == epoch.load(Ordering::SeqCst)
                                        && !mute.load(Ordering::SeqCst)
                                        && enabled.load(Ordering::SeqCst)
                                    {
                                        let r = run_packet(&b, &apps, false).unwrap_or_else(|e| e);
                                        emit(format!("{t} • {r}"))
                                    }
                                } else {
                                    emit(format!("Приложение не найдено • {t}"))
                                }
                            }
                        }
                        Err(e) if e.starts_with("Нет звука") || e.starts_with("Не разобрал") => {
                            ()
                        }
                        Err(e) => {
                            mute.store(true, Ordering::SeqCst);
                            emit(e)
                        }
                    }
                }
            }
            if live && !mute.load(Ordering::SeqCst) && job.is_none() {
                discard = false;
                generation = epoch.load(Ordering::SeqCst);
                let flag = mute.clone();
                job = Some(std::thread::spawn(move || speech::listen_background(flag)))
            }
            std::thread::sleep(Duration::from_millis(45))
        }
        mute.store(true, Ordering::SeqCst);
    });
}
impl App {
    fn theme(&self, ctx: &egui::Context) {
        let light = self.prefs.light;
        let col = Color32::from_rgb;
        let mut v = if light {
            egui::Visuals::light()
        } else {
            egui::Visuals::dark()
        };
        v.panel_fill = if light {
            col(246, 248, 252)
        } else {
            col(22, 25, 34)
        };
        v.window_fill = v.panel_fill;
        v.extreme_bg_color = if light {
            Color32::WHITE
        } else {
            col(15, 18, 26)
        };
        v.selection.bg_fill = if light {
            col(202, 225, 249)
        } else {
            col(48, 72, 109)
        };
        v.widgets.inactive.bg_fill = if light {
            col(227, 234, 244)
        } else {
            col(40, 47, 63)
        };
        v.widgets.inactive.weak_bg_fill = v.widgets.inactive.bg_fill;
        v.widgets.hovered.weak_bg_fill = if light {
            col(208, 227, 250)
        } else {
            col(56, 73, 98)
        };
        v.widgets.inactive.corner_radius = 9.into();
        v.widgets.hovered.corner_radius = 9.into();
        v.widgets.active.corner_radius = 9.into();
        ctx.set_visuals(v);
    }
}
fn message(ui: &mut egui::Ui, light: bool, who: &str, t: &str) {
    let mine = who == "Вы";
    let c = Color32::from_rgb;
    let (bg, fg, accent) = match (light, mine) {
        (true, true) => (c(221, 235, 255), c(21, 46, 87), c(36, 87, 164)),
        (true, false) => (Color32::WHITE, c(35, 47, 66), c(164, 64, 15)),
        (false, true) => (c(39, 61, 101), c(237, 244, 255), c(153, 196, 255)),
        (false, false) => (c(33, 39, 52), c(227, 233, 243), c(255, 175, 101)),
    };
    ui.add_space(5.);
    let w = ui.available_width() * 0.84;
    ui.with_layout(
        if mine {
            egui::Layout::right_to_left(egui::Align::TOP)
        } else {
            egui::Layout::left_to_right(egui::Align::TOP)
        },
        |ui| {
            egui::Frame::new()
                .inner_margin(16)
                .corner_radius(17)
                .fill(bg)
                .show(ui, |ui| {
                    ui.set_max_width(w - 32.);
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.y = 6.;
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(who).size(13.).strong().color(accent));
                            if ui.small_button("Копировать").clicked() {
                                ui.ctx().copy_text(t.to_owned());
                            }
                            for (i, code) in code_blocks(t).enumerate() {
                                if ui.small_button(format!("Код {}", i + 1)).on_hover_text("Скопировать только код").clicked() {
                                    ui.ctx().copy_text(code.to_owned());
                                }
                            }
                        });
                        ui.add(
                            egui::Label::new(RichText::new(t).size(16.).color(fg))
                                .wrap()
                                .selectable(true),
                        );
                    });
                });
        },
    );
}

fn code_blocks(text: &str) -> impl Iterator<Item = &str> {
    text.split("```").skip(1).step_by(2).filter_map(|block| {
        let body = block.split_once('\n')?.1.trim_end_matches(['\r','\n']);
        (!body.is_empty()).then_some(body)
    })
}
#[test]
fn copies_code_without_fences() {
    let t = "Пример\n```rust\n  foo();\n```\nи\n```\r\nbar\r\n```";
    assert_eq!(code_blocks(t).collect::<Vec<_>>(), vec!["  foo();", "bar"]);
}
