//! AppKit drawing is synchronous on eframe's main thread. Only redraw a
//! panel when its contents or board geometry change.
use crate::{engine::Line, session::Display};
use eframe::egui::*;
use std::ffi::{CString, c_char};

unsafe extern "C" {
    fn rg_begin_panel(meter: bool, x: f32, y: f32, w: f32, h: f32);
    fn rg_end_panel(meter: bool);
    fn rg_hide_panel(meter: bool);
    fn rg_path(points: *const f32, count: usize, width: f32, stroke: u32, fill: u32);
    fn rg_box(x: f32, y: f32, w: f32, h: f32, radius: f32, color: u32);
    fn rg_label(x: f32, y: f32, text: *const c_char, size: f32, color: u32);
}

#[derive(Default)]
pub struct Panels {
    board: Option<Rect>,
    bar: bool,
    flip: bool,
    menu: bool,
    lines: Vec<Line>,
}
impl Panels {
    pub fn update(&mut self, arrows: bool, bar: bool, view: &Display) {
        let board = view.board.filter(|_| arrows && !view.lines.is_empty());
        let changed = self.flip != view.flip || self.menu != view.menu || self.lines != view.lines;
        if self.board != board || changed {
            if let Some(r) = board {
                paint(false, r, |p| crate::overlay::draw_arrows(p, r.size(), view));
            } else if self.board.is_some() {
                unsafe { rg_hide_panel(false) }
            }
        }
        if self.bar != bar || (bar && changed) {
            if bar {
                let r = Rect::from_min_size(pos2(50., 180.), vec2(66., 334.));
                paint(true, r, |p| {
                    crate::overlay::draw_bar(p, Rect::from_min_size(Pos2::ZERO, r.size()), view)
                });
            } else {
                unsafe { rg_hide_panel(true) }
            }
        }
        self.bar = bar;
        self.board = board;
        self.flip = view.flip;
        self.menu = view.menu;
        if changed {
            self.lines.clone_from(&view.lines)
        }
    }
}
fn paint(meter: bool, r: Rect, draw: impl FnOnce(&Canvas)) {
    unsafe { rg_begin_panel(meter, r.left(), r.top(), r.width(), r.height()) }
    draw(&Canvas);
    unsafe { rg_end_panel(meter) }
}
fn rgb(c: Color32) -> u32 {
    u32::from_be_bytes([0, c.r(), c.g(), c.b()])
}
pub struct Canvas;
impl Canvas {
    pub fn line_segment(&self, [a, b]: [Pos2; 2], s: Stroke) {
        unsafe { rg_path([a.x, a.y, b.x, b.y].as_ptr(), 2, s.width, rgb(s.color), 0) }
    }
    pub fn triangle(&self, [a, b, c]: [Pos2; 3], fill: Color32, s: Stroke) {
        unsafe {
            rg_path(
                [a.x, a.y, b.x, b.y, c.x, c.y].as_ptr(),
                3,
                s.width,
                rgb(s.color),
                rgb(fill),
            )
        }
    }
    pub fn rect_filled(&self, r: Rect, radius: f32, c: Color32) {
        unsafe { rg_box(r.left(), r.top(), r.width(), r.height(), radius, rgb(c)) }
    }
    pub fn circle_filled(&self, p: Pos2, r: f32, c: Color32) {
        self.rect_filled(Rect::from_center_size(p, Vec2::splat(r * 2.)), r, c)
    }
    pub fn label(&self, p: Pos2, text: impl AsRef<str>, size: f32, c: Color32) {
        if let Ok(text) = CString::new(text.as_ref()) {
            unsafe { rg_label(p.x, p.y, text.as_ptr(), size, rgb(c)) }
        }
    }
}
