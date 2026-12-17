use crate::{
    capture,
    engine::{self, Line},
    tracker::{self, Settings, State, Tracker},
    vision::{self, Area},
};
use eframe::egui::{Rect, pos2, vec2};
use shakmaty::Position;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};
fn warning(message: &str) {
    use std::io::Write;
    #[cfg(target_os = "macos")]
    let path = std::env::var_os("HOME")
        .map(|home| std::path::PathBuf::from(home).join("Library/Logs/RustGambit"));
    #[cfg(windows)]
    let path = std::env::var_os("LOCALAPPDATA")
        .map(|home| std::path::PathBuf::from(home).join("RustGambit"));
    if let Some(dir) = path
        && std::fs::create_dir_all(&dir).is_ok()
        && let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("rustgambit.log"))
    {
        let _ = writeln!(file, "{:?} {message}", std::time::SystemTime::now());
    }
}
#[derive(Default)]
pub struct Display {
    pub board: Option<Rect>,
    pub flip: bool,
    pub menu: bool,
    pub status: String,
    pub lines: Vec<Line>,
}
pub struct Session {
    rx: mpsc::Receiver<Result<(Rect, State), String>>,
    stop: Arc<AtomicBool>,
    search: Option<Search>,
    key: String,
}
struct Search {
    rx: mpsc::Receiver<Result<Vec<Line>, String>>,
    stop: Arc<AtomicBool>,
}
impl Drop for Search {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release)
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release)
    }
}
pub fn geometry(screen: Rect, w: u32, h: u32, Area(x, y, s): Area) -> Rect {
    let scale = vec2(screen.width() / w as f32, screen.height() / h as f32);
    Rect::from_min_size(
        screen.min + scale * vec2(x as f32, y as f32),
        scale * s as f32,
    )
}
fn manual(screen: Rect, r: Rect, w: u32, h: u32) -> Area {
    let p = (r.min - screen.min) * vec2(w as f32 / screen.width(), h as f32 / screen.height());
    Area(
        p.x.round() as u32,
        p.y.round() as u32,
        (r.width() * w as f32 / screen.width()).round() as u32,
    )
}
impl Session {
    pub fn start(settings: Settings, fixed: Option<Rect>) -> Self {
        let (tx, rx) = mpsc::sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        thread::spawn(move || {
            let mut tracker = Tracker::default();
            tracker.settings = settings;
            let mut display = 0;
            let mut prior = None;
            let mut previous = None;
            let mut misses = 0;
            while !cancel.load(Ordering::Acquire) {
                let scan = || {
                    let screens = capture::screens();
                    let screen = if let Some(r) = fixed {
                        screens.iter().find(|s| s.contains(r.center()))
                    } else {
                        screens.get(display % screens.len().max(1))
                    }
                    .copied()
                    .ok_or("Display unavailable")?;
                    let img = capture::capture(screen).inspect_err(|e| {
                        if misses == 0 {
                            warning(e)
                        }
                    })?;
                    let (w, h) = img.dimensions();
                    let r = if let Some(r) = fixed {
                        Some(manual(screen, r, w, h))
                    } else {
                        vision::locate(&img, prior)
                    }
                    .filter(|r| r.fits(&img))
                    .ok_or("Looking for a board")?;
                    let area = geometry(screen, w, h, r);
                    let crop = image::imageops::crop_imm(&img, r.0, r.1, r.2, r.2).to_image();
                    Ok::<_, String>((area, r, crop))
                };
                if !capture::down() {
                    let result = scan().and_then(|(area, r, crop)| {
                        prior = Some(r);
                        if previous
                            .as_ref()
                            .is_some_and(|(old, img)| *old == area && *img == crop)
                        {
                            return Ok(None);
                        }
                        let s = tracker
                            .update(vision::read(&crop, Area(0, 0, r.2)))
                            .ok_or("Check orientation, board area or FEN")?;
                        previous = Some((area, crop));
                        Ok(Some((area, s)))
                    });
                    if result.is_err() {
                        previous = None;
                        prior = None;
                        display += 1;
                        misses += 1;
                    } else {
                        misses = 0
                    }
                    if (misses == 0 || misses >= 2)
                        && let Some(msg) = result.transpose()
                        && tx.send(msg).is_err()
                    {
                        break;
                    }
                }
                thread::sleep(Duration::from_millis(90));
            }
        });
        Self {
            rx,
            stop,
            search: None,
            key: String::new(),
        }
    }
    pub fn poll(&mut self, view: &mut Display) {
        while let Ok(frame) = self.rx.try_recv() {
            match frame {
                Err(status) => {
                    self.key.clear();
                    self.search = None;
                    *view = Display {
                        status,
                        ..Default::default()
                    }
                }
                Ok((rect, s)) => {
                    view.board = Some(rect);
                    view.flip = s.flip;
                    let key = format!("{} {:?}", tracker::fen(&s.pos), s.choices);
                    let same = key == self.key;

                    view.menu = !s.choices.is_empty();
                    view.status = if s.pos.is_checkmate() {
                        "Checkmate".into()
                    } else if s.pos.is_stalemate() {
                        "Stalemate".into()
                    } else if view.menu {
                        "Choose a promotion piece".into()
                    } else {
                        format!(
                            "{} to move{}  ·  {} below{}",
                            if s.pos.turn().is_white() {
                                "White"
                            } else {
                                "Black"
                            },
                            if s.uncertain { " (estimated)" } else { "" },
                            if s.flip { "Black" } else { "White" },
                            if s.estimated { " (estimated)" } else { "" }
                        )
                    };
                    if same {
                        continue;
                    }
                    self.key = key;
                    self.search = None;
                    view.lines.clear();
                    if s.pos.legal_moves().is_empty() {
                        continue;
                    }
                    let (tx, rx) = mpsc::channel();
                    let stop = Arc::new(AtomicBool::new(false));
                    let cancel = stop.clone();
                    thread::spawn(move || {
                        if let Err(e) = engine::analyse(
                            &s,
                            |ls| {
                                let _ = tx.send(Ok(ls));
                            },
                            || cancel.load(Ordering::Acquire),
                        ) {
                            warning(&format!("Stockfish · {e}"));
                            let _ = tx.send(Err(format!("Stockfish · {e}")));
                        }
                    });
                    self.search = Some(Search { rx, stop });
                }
            }
        }
        if let Some(search) = &self.search {
            while let Ok(event) = search.rx.try_recv() {
                match event {
                    Ok(lines) => view.lines = lines,
                    Err(e) => view.status = e,
                }
            }
        }
    }
}
pub fn square(a: eframe::egui::Pos2, b: eframe::egui::Pos2) -> Rect {
    let d = b - a;
    let s = d.x.abs().min(d.y.abs());
    Rect::from_two_pos(a, pos2(a.x + s * d.x.signum(), a.y + s * d.y.signum()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tracker::parse;
    #[test]
    fn stale_results_are_discarded() {
        let (tx, rx) = mpsc::channel();
        let (old, results) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = Arc::new(AtomicBool::new(false));
        let mut session = Session {
            rx,
            stop: stop.clone(),
            search: Some(Search {
                rx: results,
                stop: cancel.clone(),
            }),
            key: "old".into(),
        };
        let mut display = Display::default();
        old.send(Err("stale result".into())).unwrap();
        let state = State {
            pos: parse("7k/6Q1/5K2/8/8/8/8/8 b - - 0 1").unwrap(),
            flip: false,
            uncertain: false,
            estimated: false,
            choices: vec![],
        };
        tx.send(Ok((Rect::EVERYTHING, state))).unwrap();
        session.poll(&mut display);
        assert_eq!(display.status, "Checkmate");
        assert!(cancel.load(Ordering::Acquire));
        assert!(old.send(Ok(vec![])).is_err());
        tx.send(Err("Board lost".into())).unwrap();
        session.poll(&mut display);
        assert!(display.board.is_none());
        assert!(display.lines.is_empty());
        drop(session);
        assert!(stop.load(Ordering::Acquire));
        assert!(tx.send(Err("late".into())).is_err());
    }
}
