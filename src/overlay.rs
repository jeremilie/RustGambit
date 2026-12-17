use crate::{
    capture,
    session::{Display, square},
    tracker::index,
};
use eframe::egui::*;
fn floating(name: &str, size: Vec2) -> ViewportBuilder {
    ViewportBuilder::default()
        .with_title(format!("RustGambit · {name}"))
        .with_inner_size(size)
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_taskbar(false)
        .with_resizable(false)
}
pub fn color(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
#[cfg(target_os = "macos")]
use crate::mac_overlay::Canvas;
#[cfg(windows)]
pub(crate) struct Canvas(Painter);
#[cfg(windows)]
impl std::ops::Deref for Canvas {
    type Target = Painter;
    fn deref(&self) -> &Painter {
        &self.0
    }
}
#[cfg(windows)]
impl Canvas {
    fn triangle(&self, points: [Pos2; 3], fill: Color32, stroke: Stroke) {
        self.add(Shape::convex_polygon(points.to_vec(), fill, stroke));
    }
    fn label(&self, center: Pos2, text: impl AsRef<str>, size: f32, color: Color32) {
        self.text(
            center,
            Align2::CENTER_CENTER,
            text.as_ref(),
            FontId::proportional(size),
            color,
        );
    }
}
#[cfg(windows)]
pub fn arrows(ctx: &Context, v: &Display) {
    let Some(board) = v.board else { return };
    if v.lines.is_empty() {
        return;
    }
    ctx.show_viewport_immediate(
        ViewportId::from_hash_of("arrows"),
        floating("Moves", board.size())
            .with_mouse_passthrough(true)
            .with_active(false)
            .with_position(board.min),
        |ctx, _| {
            draw_arrows(
                &Canvas(ctx.layer_painter(LayerId::background())),
                ctx.screen_rect().size(),
                v,
            );
        },
    );
}
pub(crate) fn draw_arrows(p: &Canvas, size: Vec2, v: &Display) {
    let s = size / 8.;
    let cell = s.x;
    let center = |text: &str| {
        let i = index(text.parse().unwrap(), v.flip);
        Pos2::ZERO + s * vec2((i % 8) as f32 + 0.5, (i / 8) as f32 + 0.5)
    };
    let dark = color(0x191b1d);
    if !v.menu {
        for (rank, l) in v.lines.iter().enumerate().rev() {
            let a = center(&l.route[..2]);
            let b = center(&l.route[2..4]);
            let dir = (b - a).normalized();
            let n = dir.rot90() * cell;
            let offset = if v.lines[..rank]
                .iter()
                .any(|other| other.route[..4] == l.route[..4])
            {
                n * (if rank == 1 { 0.14 } else { -0.14 })
            } else {
                Vec2::ZERO
            };
            let tip = b + offset;
            let shaft = tip - dir * cell * 0.36;
            let start = a + offset + dir * cell * 0.13;
            p.line_segment([start, shaft], Stroke::new(cell * 0.17, dark));
            p.line_segment([start, shaft], Stroke::new(cell * 0.115, color(l.color)));
            p.triangle(
                [tip, shaft + n * 0.18, shaft - n * 0.18],
                color(l.color),
                Stroke::new(cell * 0.032, dark),
            );
        }
    }
    let promotions: Vec<_> = v.lines.iter().filter(|l| !l.promotion.is_empty()).collect();
    if let Some(first) = promotions.first() {
        let dst = center(&first.route[2..4]);
        let x = if dst.x < 4. * cell { 4.7 } else { 0.1 };
        let y = if dst.y < 4. * cell {
            0.1
        } else {
            7.9 - 0.5 * promotions.len() as f32
        };
        for (i, l) in promotions.iter().enumerate() {
            let rect = Rect::from_min_size(
                pos2(x * cell, (y + i as f32 * 0.5) * cell),
                vec2(3.2, 0.51) * cell,
            );
            p.rect_filled(rect, 2., dark);
            p.circle_filled(
                rect.left_center() + vec2(cell * 0.18, 0.),
                cell * 0.09,
                color(l.color),
            );
            p.label(
                rect.center(),
                format!("{} → {} · {}", &l.route[..2], &l.route[2..4], l.promotion),
                (cell * 0.27).min(20.),
                Color32::WHITE,
            );
        }
    }
}
pub fn fraction(cp: i32) -> f32 {
    0.5 + 0.5 * (cp as f32 / 450.).tanh()
}
#[cfg(windows)]
pub fn bar(ctx: &Context, v: &Display) {
    ctx.show_viewport_immediate(
        ViewportId::from_hash_of("meter"),
        floating("Evaluation", vec2(66., 334.))
            .with_active(false)
            .with_position(pos2(50., 180.)),
        |ctx, _| {
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag)
            }
            draw_bar(
                &Canvas(ctx.layer_painter(LayerId::background())),
                ctx.screen_rect(),
                v,
            );
        },
    );
}
pub(crate) fn draw_bar(p: &Canvas, r: Rect, v: &Display) {
    let top = if v.flip {
        color(0xf2efe5)
    } else {
        color(0x38383b)
    };
    let bottom = if v.flip {
        color(0x38383b)
    } else {
        color(0xf2efe5)
    };
    let cp = v.lines.first().map_or(0, |l| l.cp);
    let split = r.height() * fraction(if v.flip { cp } else { -cp });
    p.rect_filled(r, 0., bottom);
    p.rect_filled(Rect::from_min_max(r.min, pos2(r.right(), split)), 0., top);
    for (y, text) in [
        (14., if v.flip { "W" } else { "B" }),
        (r.height() - 14., if v.flip { "B" } else { "W" }),
        (
            split.clamp(40., r.height() - 40.),
            v.lines.first().map_or("—", |l| l.score.as_str()),
        ),
    ] {
        let pt = pos2(r.center().x, y);
        p.rect_filled(
            Rect::from_center_size(pt, vec2(58., 23.)),
            6.,
            color(0x1c1c1f),
        );
        p.label(pt, text, 14., Color32::WHITE);
    }
}
pub fn picker(ctx: &Context, picking: &mut bool, fixed: &mut Option<Rect>) {
    for (id, r) in capture::screens().iter().enumerate() {
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of(("pick", id)),
            floating("Select board", r.size()).with_position(r.min),
            |ctx, _| {
                let p = ctx.layer_painter(LayerId::background());
                p.rect_filled(ctx.screen_rect(), 0., Color32::from_black_alpha(90));
                p.text(
                    pos2(r.width() / 2., 40.),
                    Align2::CENTER_CENTER,
                    "Drag between opposite board corners   ·   Esc to cancel",
                    FontId::proportional(20.),
                    Color32::WHITE,
                );
                ctx.input(|i| {
                    if i.key_pressed(Key::Escape) || i.pointer.secondary_clicked() {
                        *picking = false
                    }
                    if let (Some(a), Some(b)) = (i.pointer.press_origin(), i.pointer.latest_pos()) {
                        let selection = square(a, b);
                        p.rect_stroke(
                            selection,
                            1.,
                            Stroke::new(3_f32, Color32::GOLD),
                            StrokeKind::Inside,
                        );
                    }
                });
                let drag = ctx.data_mut(|d| d.get_temp::<Pos2>(Id::new(("start", id))));
                let (start, end) = ctx.input(|i| {
                    (
                        i.pointer
                            .primary_pressed()
                            .then(|| i.pointer.latest_pos())
                            .flatten(),
                        i.pointer
                            .primary_released()
                            .then(|| i.pointer.latest_pos())
                            .flatten(),
                    )
                });
                if let Some(a) = start {
                    ctx.data_mut(|d| d.insert_temp(Id::new(("start", id)), a))
                }
                if let (Some(a), Some(b)) = (drag.or(start), end) {
                    let selection = square(a, b).translate(r.min.to_vec2());
                    if selection.width() >= 96. && r.contains_rect(selection) {
                        *fixed = Some(selection);
                        *picking = false
                    }
                }
            },
        );
    }
}
