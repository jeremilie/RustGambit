#![cfg_attr(windows, windows_subsystem = "windows")]
mod capture;
mod engine;
mod interface;
#[cfg(target_os = "macos")]
mod mac_overlay;
mod overlay;
mod session;
#[cfg(test)]
mod tests;
mod tracker;
mod vision;
use eframe::egui::*;
use session::{Display, Session};
use tracker::Settings;

#[derive(Default)]
struct App {
    #[cfg(target_os = "macos")]
    panels: mac_overlay::Panels,
    arrows: bool,
    eval: bool,
    picking: bool,
    fixed: Option<Rect>,
    settings: Settings,
    active: Option<Session>,
    view: Display,
    denied: bool,
    board_settings: bool,
}
impl App {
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

        CentralPanel::default()
            .frame(Frame::new().fill(interface::PAPER).inner_margin(24))
            .show(ctx, |ui| {
                self.controls(ui, &mut restart);
            });
        if self.picking {
            overlay::picker(ctx, &mut self.picking, &mut self.fixed)
        }
        if restart || self.active.is_some() != ((self.arrows || self.eval) && !self.picking) {
            self.reset()
        }
        #[cfg(target_os = "macos")]
        self.panels.update(
            self.arrows && !self.picking,
            self.eval && !self.picking,
            &self.view,
        );
        #[cfg(windows)]
        if self.arrows {
            overlay::arrows(ctx, &self.view)
        }
        #[cfg(windows)]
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
            .with_inner_size([440., 640.])
            .with_min_inner_size([400., 560.])
            .with_transparent(true),
        ..Default::default()
    };
    eframe::run_native(
        "RustGambit",
        options,
        Box::new(|cc| {
            interface::configure(&cc.egui_ctx);
            let analyze = std::env::args_os()
                .nth(1)
                .is_some_and(|arg| arg == "--analyze");
            Ok(Box::new(App {
                arrows: analyze,
                eval: analyze,
                ..Default::default()
            }))
        }),
    )?;
    Ok(())
}
