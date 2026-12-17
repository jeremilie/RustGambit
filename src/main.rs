#![cfg_attr(windows, windows_subsystem = "windows")]
mod capture;
mod engine;
mod overlay;
mod session;
#[cfg(test)]
mod tests;
mod tracker;
mod vision;
use eframe::egui::*;
use overlay::color;
use session::{Display, Session};
use shakmaty::Color;
use tracker::Settings;

#[derive(Default)]
struct App {
    arrows: bool,
    eval: bool,
    picking: bool,
    fixed: Option<Rect>,
    settings: Settings,
    active: Option<Session>,
    view: Display,
    denied: bool,
}
impl App {
    fn controls(&mut self, ui: &mut Ui, restart: &mut bool, gold: Color32) {
        ui.spacing_mut().item_spacing = vec2(10., 10.);
        ui.spacing_mut().interact_size.y = 30.;
        ui.visuals_mut().override_text_color = Some(color(0xd6d9dd));
        ui.horizontal(|ui| {
            ui.heading(RichText::new("RustGambit").size(25.).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.small("STOCKFISH   /   LOCAL");
            });
        });
        ui.add_space(4.);
        Frame::new()
            .fill(color(0x24272c))
            .corner_radius(12)
            .inner_margin(14)
            .show(ui, |ui| {
                ui.label(RichText::new("Candidate moves").color(gold).strong());
                for i in 0..3 {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.set_min_height(32.);
                        ui.small(format!("0{}", i + 1));
                        if let Some(l) = self.view.lines.get(i).filter(|_| self.arrows) {
                            let (dot, _) = ui.allocate_exact_size(vec2(12., 12.), Sense::hover());
                            ui.painter().circle_filled(dot.center(), 6., color(l.color));
                            ui.label(
                                RichText::new(format!("{} {}", l.san, l.promotion))
                                    .strong()
                                    .size(17.),
                            );
                            ui.label(l.grade);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.monospace(&l.score);
                            });
                        } else {
                            ui.label("—");
                        }
                    });
                }
            });
        ui.label(if self.view.status.is_empty() {
            "Ready · Show a visible chessboard"
        } else {
            &self.view.status
        });
        if self.denied && ui.link("Open screen recording settings").clicked() {
            let _ = std::process::Command::new("open")
                .arg(
                    "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture",
                )
                .status();
        }
        ui.horizontal(|ui| {
            let title = match (self.arrows, self.eval) {
                (true, true) => "Hide arrows",
                (false, true) => "Show arrows",
                (true, false) => "Stop analysis",
                _ => "Start analysis",
            };
            if ui
                .add_sized(
                    [ui.available_width() - 114., 40.],
                    Button::new(RichText::new(title).strong().color(Color32::BLACK)).fill(gold),
                )
                .clicked()
            {
                self.arrows = !self.arrows
            }
            if ui
                .add_sized([104., 40.], Button::new("Eval bar").selected(self.eval))
                .clicked()
            {
                self.eval = !self.eval;
            }
        });
        ui.separator();
        CollapsingHeader::new("Board settings")
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Bottom");
                    ui.selectable_value(&mut self.settings.flip, None, "Auto");
                    ui.selectable_value(&mut self.settings.flip, Some(false), "White");
                    ui.selectable_value(&mut self.settings.flip, Some(true), "Black");
                });
                ui.horizontal(|ui| {
                    ui.label("Turn");
                    ui.selectable_value(&mut self.settings.turn, None, "Auto");
                    ui.selectable_value(&mut self.settings.turn, Some(Color::White), "White");
                    ui.selectable_value(&mut self.settings.turn, Some(Color::Black), "Black");
                });
                ui.add(
                    TextEdit::singleline(&mut self.settings.fen)
                        .hint_text("Position FEN (optional)")
                        .desired_width(f32::INFINITY),
                );
                ui.horizontal(|ui| {
                    if ui.button("Apply").clicked() {
                        *restart = true
                    }
                    if ui.button("Select board area").clicked() {
                        self.picking = true;
                        *restart = true
                    }
                    if ui
                        .add_enabled(self.fixed.is_some(), Button::new("Use auto-detect"))
                        .clicked()
                    {
                        self.fixed = None;
                        *restart = true
                    }
                });
                ui.small(
                    "Apply changes to restart tracking. FEN supplies the turn and move rights.",
                );
            });
    }
    fn reset(&mut self) {
        self.active = None;
        self.view = Display::default();
        if self.picking || (!self.arrows && !self.eval) {
            return;
        }
        if !self.settings.fen.trim().is_empty()
            && tracker::parse(self.settings.fen.trim()).is_none()
        {
            self.view.status = "Enter a valid position FEN".into();
            self.arrows = false;
            self.eval = false;
            return;
        }
        self.denied = !capture::access();
        if self.denied {
            self.view.status = "Allow screen recording, then reopen RustGambit".into();
            self.arrows = false;
            self.eval = false;
            return;
        }
        self.active = Some(Session::start(self.settings.clone(), self.fixed));
        self.view.status = "Looking for a board".into();
    }
}
impl eframe::App for App {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if let Some(session) = &mut self.active {
            session.poll(&mut self.view)
        }
        let mut restart = false;
        let gold = color(0xecc883);
        CentralPanel::default()
            .frame(Frame::new().fill(color(0x191b1e)).inner_margin(20))
            .show(ctx, |ui| {
                self.controls(ui, &mut restart, gold);
            });
        if self.picking {
            overlay::picker(ctx, &mut self.picking, &mut self.fixed)
        }
        if restart || self.active.is_some() != ((self.arrows || self.eval) && !self.picking) {
            self.reset()
        }
        if self.arrows {
            overlay::arrows(ctx, &self.view)
        }
        if self.eval && !self.picking {
            overlay::bar(ctx, &self.view)
        }
        if self.active.is_some() || self.picking {
            capture::present();
            ctx.request_repaint_after(std::time::Duration::from_millis(40))
        }
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    if let Some(file) = std::env::args().nth(1).filter(|s| !s.starts_with('-')) {
        let img = image::open(file)?.to_rgb8();
        let area = vision::locate(&img, None).ok_or("Board not found")?;
        let mut tracker = tracker::Tracker::default();
        let state = tracker
            .update(vision::read(&img, area))
            .ok_or("Unrecognized position")?;
        println!(
            "{area:?} {} flipped={}",
            tracker::fen(&state.pos),
            state.flip
        );
        engine::analyse(
            &state,
            |lines| {
                for l in lines {
                    println!("{} {} {} {}", l.route, l.san, l.grade, l.score)
                }
            },
            || false,
        )?;
        return Ok(());
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))?;
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_icon(icon)
            .with_inner_size([430., 650.])
            .with_min_inner_size([420., 640.])
            .with_transparent(true),
        ..Default::default()
    };
    eframe::run_native(
        "RustGambit",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_theme(Theme::Dark);
            Ok(Box::<App>::default())
        }),
    )?;
    Ok(())
}
