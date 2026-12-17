//! Scoresheet layout. Fixed numeric columns keep engine updates from shifting the rows.
use crate::{App, overlay::color};
use eframe::egui::*;
use shakmaty::Color;

pub const PAPER: Color32 = Color32::from_rgb(247, 246, 242);
const INK: Color32 = Color32::from_rgb(37, 38, 34);
const MUTED: Color32 = Color32::from_rgb(104, 105, 97);
const RULE: Color32 = Color32::from_rgb(220, 219, 211);

pub fn configure(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "Geist".into(),
        FontData::from_static(include_bytes!("../assets/fonts/Geist.ttf")).into(),
    );
    fonts
        .families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .insert(0, "Geist".into());
    ctx.set_fonts(fonts);
    ctx.set_theme(Theme::Light);
    let mut style = (*ctx.style()).clone();
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(14.));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(14.));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(12.));
    style.spacing.item_spacing = vec2(8., 8.);
    style.spacing.button_padding = vec2(12., 8.);
    style.spacing.interact_size.y = 36.;
    style.visuals = Visuals::light();
    style.visuals.override_text_color = Some(INK);
    style.visuals.panel_fill = PAPER;
    style.visuals.extreme_bg_color = Color32::WHITE;
    style.visuals.selection.bg_fill = color(0xe5e4dc);
    style.visuals.selection.stroke = Stroke::new(1_f32, INK);
    for widget in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
    ] {
        widget.corner_radius = CornerRadius::same(4);
        widget.bg_stroke = Stroke::new(1_f32, RULE);
        widget.fg_stroke = Stroke::new(1_f32, INK);
    }
    style.visuals.widgets.inactive.weak_bg_fill = color(0xeeede7);
    style.visuals.widgets.hovered.weak_bg_fill = color(0xe3e2d9);
    style.visuals.widgets.active.weak_bg_fill = color(0xd7d6cc);
    ctx.set_style(style);
}
fn caption(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(12.).color(MUTED));
}
fn rule(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.), Sense::hover());
    ui.painter()
        .hline(r.x_range(), r.top(), Stroke::new(1_f32, RULE));
}
fn section(ui: &mut Ui, title: &str) {
    ui.add_space(12.);
    ui.label(RichText::new(title).size(16.));
    ui.add_space(4.);
}

impl App {
    pub(crate) fn controls(&mut self, ui: &mut Ui, restart: &mut bool) {
        ui.horizontal(|ui| {
            // A small board corner, with no badge or container.
            let (r, _) = ui.allocate_exact_size(vec2(24., 24.), Sense::hover());
            for (x, y) in [(0., 0.), (1., 1.)] {
                ui.painter().rect_filled(
                    Rect::from_min_size(r.min + vec2(x, y) * 10., vec2(10., 10.)),
                    0.,
                    INK,
                );
            }
            ui.label(RichText::new("RustGambit").size(20.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                caption(ui, "Stockfish");
            });
        });
        ui.add_space(16.);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.board_settings, false, "Analysis");
            ui.selectable_value(&mut self.board_settings, true, "Board settings");
        });
        rule(ui);
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height((ui.available_height() - 112.).max(80.))
            .show(ui, |ui| {
                if self.board_settings {
                    self.position_controls(ui, restart);
                } else {
                    self.scoresheet(ui);
                }
            });
        ui.add_space(16.);
        rule(ui);
        ui.add_space(8.);
        let status = if self.view.status.is_empty() {
            "Ready to analyze"
        } else {
            &self.view.status
        };
        ui.label(RichText::new(status).size(12.).color(MUTED));
        if self.denied && ui.link("Open screen recording settings").clicked() {
            let _ = std::process::Command::new("open")
                .arg(
                    "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture",
                )
                .status();
        }
        ui.add_space(8.);
        ui.horizontal(|ui| {
            let title = match (self.arrows, self.eval) {
                (true, true) => "Hide arrows",
                (false, true) => "Show arrows",
                (true, false) => "Stop analysis",
                _ => "Start analysis",
            };
            let width = (ui.available_width() - 8.) / 2.;
            if ui
                .add_sized(
                    [width, 40.],
                    Button::new(RichText::new(title).color(PAPER))
                        .fill(INK)
                        .stroke(Stroke::NONE),
                )
                .clicked()
            {
                self.arrows = !self.arrows;
            }
            if ui
                .add_sized(
                    [width, 40.],
                    Button::new(if self.eval {
                        "Hide evaluation"
                    } else {
                        "Show evaluation"
                    }),
                )
                .clicked()
            {
                self.eval = !self.eval;
            }
        });
    }
    fn scoresheet(&self, ui: &mut Ui) {
        section(ui, "Recommended moves");
        ui.horizontal(|ui| {
            caption(ui, "Rank / move");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                caption(ui, "White’s score");
            });
        });
        ui.add_space(4.);
        for i in 0..3 {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 64.), Sense::hover());
            let p = ui.painter();
            p.text(
                r.left_center() + vec2(0., -1.),
                Align2::LEFT_CENTER,
                format!("{}", i + 1),
                FontId::monospace(12.),
                MUTED,
            );
            let line = self.view.lines.get(i);
            if let Some(l) = line {
                p.text(
                    r.min + vec2(32., 14.),
                    Align2::LEFT_TOP,
                    &l.san,
                    FontId::monospace(if i == 0 { 28. } else { 24. }),
                    INK,
                );
                p.text(
                    r.min + vec2(32., 40.),
                    Align2::LEFT_TOP,
                    if l.promotion.is_empty() {
                        l.grade.to_owned()
                    } else {
                        format!("{} · {}", l.grade, l.promotion)
                    },
                    FontId::proportional(12.),
                    MUTED,
                );
                p.rect_filled(
                    Rect::from_min_size(r.min + vec2(18., 20.), vec2(3., 36.)),
                    0.,
                    color(l.color),
                );
                p.text(
                    r.right_center(),
                    Align2::RIGHT_CENTER,
                    &l.score,
                    FontId::monospace(20.),
                    INK,
                );
            } else {
                p.text(
                    r.left_center() + vec2(32., 0.),
                    Align2::LEFT_CENTER,
                    "—",
                    FontId::proportional(16.),
                    MUTED,
                );
                p.text(
                    r.right_center(),
                    Align2::RIGHT_CENTER,
                    "—",
                    FontId::monospace(14.),
                    MUTED,
                );
            }
            p.hline(r.x_range(), r.bottom(), Stroke::new(1_f32, RULE));
        }
        ui.add_space(12.);
        caption(
            ui,
            if self.view.lines.is_empty() {
                "Show a full board, then start analysis."
            } else {
                "Move colors match the arrows on your board."
            },
        );
    }
    fn position_controls(&mut self, ui: &mut Ui, restart: &mut bool) {
        section(ui, "Position");
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                vec2(112., 36.),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_width(112.);
                    ui.label("Bottom side");
                },
            );
            ComboBox::from_id_salt("orientation")
                .width(180.)
                .selected_text(match self.settings.flip {
                    None => "Automatic",
                    Some(false) => "White",
                    Some(true) => "Black",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.settings.flip, None, "Automatic");
                    ui.selectable_value(&mut self.settings.flip, Some(false), "White");
                    ui.selectable_value(&mut self.settings.flip, Some(true), "Black");
                });
        });
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                vec2(112., 36.),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_width(112.);
                    ui.label("Side to move");
                },
            );
            ComboBox::from_id_salt("turn")
                .width(180.)
                .selected_text(match self.settings.turn {
                    None => "Automatic",
                    Some(Color::White) => "White",
                    Some(Color::Black) => "Black",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.settings.turn, None, "Automatic");
                    ui.selectable_value(&mut self.settings.turn, Some(Color::White), "White");
                    ui.selectable_value(&mut self.settings.turn, Some(Color::Black), "Black");
                });
        });
        ui.add_space(8.);
        caption(ui, "Position FEN");
        ui.add(
            TextEdit::singleline(&mut self.settings.fen)
                .font(TextStyle::Monospace)
                .hint_text("Optional")
                .desired_width(f32::INFINITY),
        );
        caption(ui, "Sets the turn, castling and en passant rights.");
        if ui.button("Apply position").clicked() {
            *restart = true;
        }
        section(ui, "Board area");
        caption(
            ui,
            if self.fixed.is_some() {
                "Manual selection"
            } else {
                "Automatic detection"
            },
        );
        ui.horizontal(|ui| {
            if ui.button("Select area…").clicked() {
                self.picking = true;
                *restart = true;
            }
            if ui
                .add_enabled(self.fixed.is_some(), Button::new("Use auto-detect"))
                .clicked()
            {
                self.fixed = None;
                *restart = true;
            }
        });
    }
}

#[test]
fn overlay_buttons_toggle_independently() {
    let ctx = Context::default();
    configure(&ctx);
    let mut app = App::default();
    let mut frame = |events| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(440., 640.))),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            CentralPanel::default()
                .frame(Frame::new().inner_margin(24))
                .show(ctx, |ui| {
                    app.controls(ui, &mut false);
                });
        });
        (app.arrows, app.eval)
    };
    assert_eq!(frame(vec![]), (false, false));
    for (x, expected) in [
        (110., (true, false)),
        (330., (true, true)),
        (110., (false, true)),
        (330., (false, false)),
    ] {
        let pos = pos2(x, 592.);
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(vec![Event::PointerMoved(pos), button(true)]);
        assert_eq!(frame(vec![button(false)]), expected);
    }
}
