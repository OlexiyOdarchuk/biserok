//! Status UI only. The Windows worker emits Ready only after verification and staging.
use super::{Studio, theme};
use eframe::egui::*;
use std::sync::mpsc::{Receiver, TryRecvError};

#[cfg_attr(not(any(test, all(windows, target_arch = "x86_64"))), allow(dead_code))]
pub(crate) enum Event {
    Progress {
        version: String,
        bytes: u64,
        total: Option<u64>,
    },
    Verifying(String),
    Finished(Result<Option<String>, String>),
}
pub(crate) type UpdateWorker = Receiver<Event>;
enum Phase {
    Manual,
    Checking,
    Downloading {
        version: String,
        bytes: u64,
        total: Option<u64>,
    },
    Verifying(String),
    Ready(String),
    Current,
    Unavailable,
}
pub(super) struct ReleaseState {
    phase: Phase,
    worker: Option<UpdateWorker>,
    pub later: bool,
}
impl ReleaseState {
    pub fn new(worker: Option<UpdateWorker>) -> Self {
        Self {
            phase: if worker.is_some() {
                Phase::Checking
            } else {
                Phase::Manual
            },
            worker,
            later: false,
        }
    }
    pub fn ready(&self) -> bool {
        matches!(self.phase, Phase::Ready(_))
    }
    pub fn poll(&mut self) {
        while let Some(worker) = &self.worker {
            self.phase = match worker.try_recv() {
                Ok(Event::Progress {
                    version,
                    bytes,
                    total,
                }) => Phase::Downloading {
                    version,
                    bytes,
                    total,
                },
                Ok(Event::Verifying(version)) => Phase::Verifying(version),
                Ok(Event::Finished(Ok(Some(version)))) => {
                    self.worker = None;
                    crate::diagnostics::record("Оновлення перевірено й підготовлено");
                    Phase::Ready(version)
                }
                Ok(Event::Finished(Ok(None))) => {
                    self.worker = None;
                    Phase::Current
                }
                Ok(Event::Finished(Err(_))) | Err(TryRecvError::Disconnected) => {
                    self.worker = None;
                    crate::diagnostics::record("Оновлення недоступне");
                    Phase::Unavailable
                }
                Err(TryRecvError::Empty) => break,
            };
        }
    }
    pub fn hint(&self) -> String {
        match &self.phase {
            Phase::Manual => "Відкрити GitHub Releases".into(),
            Phase::Checking => "Перевірка оновлень…".into(),
            Phase::Downloading { version, .. } => format!("Завантаження {version}"),
            Phase::Verifying(v) => format!("Перевірка підпису {v}"),
            Phase::Ready(v) => format!("Оновлення {v} готове. Перезапустіть програму."),
            Phase::Current => "Встановлено актуальну версію".into(),
            Phase::Unavailable => "Не вдалося оновити. Поточна версія працює.".into(),
        }
    }
    pub fn menu(&mut self, ui: &mut Ui) {
        if matches!(self.phase, Phase::Manual) {
            return;
        }
        ui.menu_button("Оновлення", |ui| {
            ui.small(self.hint());
            if self.ready() {
                if ui.button("Показати оновлення").clicked() {
                    self.later = false;
                    ui.close();
                }
            } else if self.worker.is_none() {
                #[cfg(all(windows, target_arch = "x86_64"))]
                if ui.button("Перевірити оновлення").clicked() {
                    *self = Self::new(Some(crate::update::windows::start(ui.ctx().clone())));
                    ui.close();
                }
            }
        });
    }
}
impl Studio {
    pub(super) fn update_banner(&mut self, ui: &mut Ui) {
        if !ui.input(|i| i.pointer.any_down()) {
            self.status.poll();
        }
        if self.status.later
            || !matches!(
                self.status.phase,
                Phase::Downloading { .. } | Phase::Verifying(_) | Phase::Ready(_)
            )
        {
            return;
        }
        let mut restart = false;
        let dirty = self.dirty();
        Panel::top("update-banner")
            .frame(
                Frame::NONE
                    .fill(theme::BLUSH)
                    .inner_margin(Margin::symmetric(14, 8)),
            )
            .show(ui, |ui| match &self.status.phase {
                Phase::Downloading {
                    version,
                    bytes,
                    total,
                } => {
                    ui.horizontal(|ui| {
                        ui.label(
                            theme::bold(&format!("Завантажую БісерОК {version}"), 15.)
                                .color(theme::DARK),
                        );
                        let mb = *bytes as f64 / 1048576.;
                        if let Some(total) = total.filter(|&n| n > 0) {
                            let fraction = (*bytes as f32 / total as f32).clamp(0., 1.);
                            ui.add(
                                ProgressBar::new(fraction)
                                    .desired_width((ui.available_width() - 220.).max(120.))
                                    .fill(theme::WINE)
                                    .desired_height(10.),
                            );
                            ui.strong(format!("{:.0}%", 100. * fraction));
                            ui.label(format!("{mb:.1} з {:.1} МіБ", total as f64 / 1048576.));
                        } else {
                            ui.spinner();
                            ui.label(format!("{mb:.1} МіБ · можна працювати далі"));
                        }
                    });
                }
                Phase::Verifying(version) => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.strong(format!("Перевіряю підпис БісерОК {version}…"));
                    });
                }
                Phase::Ready(version) => {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            theme::bold(&format!("БісерОК {version} готовий"), 16.)
                                .color(theme::DARK),
                        );
                        ui.label("Перезапустіть програму для оновлення.");
                        let label = if dirty {
                            "Зберегти й перезапустити"
                        } else {
                            "Перезапустити"
                        };
                        restart = ui
                            .add_enabled(
                                !self.editor.previewing(),
                                Button::new(RichText::new(label).color(Color32::WHITE))
                                    .fill(theme::WINE),
                            )
                            .on_disabled_hover_text("Спершу застосуйте або скасуйте зміни сітки")
                            .clicked();
                        if ui
                            .button("Пізніше")
                            .on_hover_text("Оновлення запуститься під час наступного відкриття")
                            .clicked()
                        {
                            self.status.later = true;
                        }
                    });
                }
                _ => {}
            });
        if restart && self.status.ready() && (!self.dirty() || self.save(false)) {
            self.restart
                .store(true, std::sync::atomic::Ordering::Release);
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn progress_is_not_permission_to_restart_and_disconnect_is_terminal() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut status = ReleaseState::new(Some(rx));
        status.poll();
        assert!(matches!(status.phase, Phase::Checking));
        assert!(
            tx.send(Event::Progress {
                version: "1.2.3".into(),
                bytes: 1024,
                total: Some(1024)
            })
            .is_ok()
        );
        status.poll();
        assert!(!status.ready());
        assert!(tx.send(Event::Verifying("1.2.3".into())).is_ok());
        status.poll();
        assert!(matches!(status.phase, Phase::Verifying(_)));
        drop(tx);
        status.poll();
        assert!(matches!(status.phase, Phase::Unavailable));
    }
    #[test]
    fn final_verdict_supersedes_buffered_progress() {
        for (result, ready) in [
            (Ok(Some("1.2.3".to_string())), true),
            (Ok(None), false),
            (Err("invalid signature".to_owned()), false),
        ] {
            let (tx, rx) = std::sync::mpsc::channel();
            let mut s = ReleaseState::new(Some(rx));
            assert!(
                tx.send(Event::Progress {
                    version: "1.2.3".into(),
                    bytes: 4,
                    total: None
                })
                .is_ok()
            );
            assert!(tx.send(Event::Finished(result)).is_ok());
            drop(tx);
            s.poll();
            s.poll();
            assert_eq!(s.ready(), ready);
        }
    }
    #[test]
    fn ready_banner_explains_restart_and_can_be_postponed() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut s = crate::app::Studio::new();
        s.status = ReleaseState::new(Some(rx));
        let ctx = eframe::egui::Context::default();
        crate::app::theme::setup(&ctx);
        let labels = |s: &mut crate::app::Studio| {
            let out = crate::app::tests::frame(&ctx, s, vec![], vec![]);
            out.shapes
                .iter()
                .filter_map(|q| match &q.shape {
                    eframe::egui::Shape::Text(t) => Some(t.galley.text().to_string()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert!(
            tx.send(Event::Progress {
                version: "1.2.3".into(),
                bytes: 25,
                total: Some(100)
            })
            .is_ok()
        );
        let progress = labels(&mut s);
        assert!(progress.contains("25%") && !progress.contains("Перезапустити"));
        assert!(tx.send(Event::Finished(Ok(Some("1.2.3".into())))).is_ok());
        let msg = labels(&mut s);
        assert!(msg.contains("1.2.3") && msg.contains("Перезапустити") && msg.contains("Пізніше"));
        s.status.later = true;
        assert!(!labels(&mut s).contains("Пізніше"));
        assert!(!s.dirty());
    }
}
