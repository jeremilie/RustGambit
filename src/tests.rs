use crate::{tracker::*, vision::*};
use shakmaty::{uci::UciMove, *};
fn frame(name: &str) -> image::RgbImage {
    image::open(format!("tests/fixtures/{name}.png"))
        .unwrap()
        .to_rgb8()
}
fn observe(t: &mut Tracker, name: &str) -> State {
    let img = frame(name);
    let r = locate(&img, None).unwrap();
    t.update(read(&img, r)).unwrap_or_else(|| panic!("{name}"))
}
#[test]
fn geometry() {
    for (name, Area(x, y, s)) in [
        ("start", Area(173, 97, 464)),
        ("small", Area(320, 182, 295)),
        ("large", Area(188, 58, 596)),
    ] {
        let Area(a, b, c) = locate(&frame(name), None).unwrap();
        assert!(a.abs_diff(x) <= 3 && b.abs_diff(y) <= 3 && s.abs_diff(c) <= 3)
    }
    assert_eq!(locate(&image::RgbImage::new(640, 400), None), None);
}
#[test]
fn opening() {
    let mut t = Tracker::default();
    let mut pos = Chess::default();
    for name in ["start", "small", "large"] {
        let state = observe(&mut t, name);
        assert_eq!(state.flip, name == "small");
        assert_eq!(pos, state.pos)
    }
    for (i, m) in "e2e4 e7e5 g1f3 b8c6 f1b5".split_whitespace().enumerate() {
        pos.play_unchecked(m.parse::<UciMove>().unwrap().to_move(&pos).unwrap());
        let state = observe(&mut t, &i.to_string());
        assert!(state.flip);
        assert_eq!(fen(&state.pos), fen(&pos));
    }
}
#[test]
fn skip_and_undo() {
    let mut t = Tracker::default();
    observe(&mut t, "start");
    let s = observe(&mut t, "1");
    assert!(s.flip);
    assert!(fen(&s.pos).contains("KQkq e6"));
    assert_eq!(observe(&mut t, "start").pos, Chess::default())
}
#[test]
fn black() {
    let s = observe(&mut Tracker::default(), "black_selection");
    assert!(s.flip);
    assert!(!s.uncertain);
    assert_eq!(s.pos.turn(), Color::White);
    assert_eq!(
        s.pos.board().to_string(),
        "r3kb1r/ppp1qppp/2np1n2/8/2BPP1b1/5Q2/PP3PPP/RNB1K1NR"
    )
}
#[test]
fn special() {
    for (name, f, m) in [
        ("castle", "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1", "e1g1"),
        ("ep", "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2", "e5d6"),
        ("prom", "7k/P7/8/8/8/8/8/7K w - - 0 1", "a7a8n"),
    ] {
        let mut t = Tracker::default();
        t.settings.fen = f.into();
        let mut pos = observe(&mut t, name).pos;
        assert_eq!(fen(&pos), f);
        if name == "prom" {
            assert_eq!(observe(&mut t, "menu").choices.len(), 4)
        }
        pos.play_unchecked(m.parse::<UciMove>().unwrap().to_move(&pos).unwrap());
        assert_eq!(fen(&observe(&mut t, &format!("{name}2")).pos), fen(&pos))
    }
}
#[test]
fn turn_correction() {
    let mut t = Tracker::default();
    assert!(observe(&mut t, "end").uncertain);
    assert!(fen(&observe(&mut t, "end2").pos).contains(" w - h6"))
}
#[test]
fn reject_wrong_seed() {
    let mut t = Tracker::default();
    t.settings.fen = fen(&Chess::default()).replace("RNBQKBNR", "RNBQKNBR");
    assert!(
        t.update(read(&frame("start"), Area(173, 97, 464)))
            .is_none()
    )
}
#[test]
fn check_glow() {
    let mut t = Tracker::default();
    let mut b = Chess::default();
    observe(&mut t, "start");
    for (i, s) in "e4 d5 Bb5+ c6 Ba4".split_whitespace().enumerate() {
        b.play_unchecked(s.parse::<san::San>().unwrap().to_move(&b).unwrap());
        assert_eq!(fen(&observe(&mut t, &format!("check{i}")).pos), fen(&b));
    }
}
#[test]
fn orientation_correction() {
    let mut t = Tracker::default();
    assert!(observe(&mut t, "sparse0").estimated);
    let s = observe(&mut t, "sparse1");
    assert!(s.flip);
    assert_eq!(s.pos.turn(), Color::White);
}
#[test]
fn geometry_scaling() {
    use eframe::egui::*;
    let screen = Rect::from_min_size(pos2(-1600., -20.), vec2(1600., 1000.));
    let r = crate::session::geometry(screen, 800, 500, Area(100, 30, 350));
    assert_eq!(r.min, pos2(-1400., 40.));
    assert_eq!(r.width(), 700.);
    assert_eq!(crate::session::square(r.max, r.min), r);
}
#[test]
fn evaluation() {
    use crate::overlay::fraction;
    assert_eq!(fraction(0), 0.5);
    assert_eq!(fraction(99990), 1.);
    assert!(fraction(-200) < fraction(-10));
    assert!((fraction(-100) + fraction(100) - 1.).abs() < 1e-6)
}
#[test]
#[ignore = "requires a Stockfish executable"]
fn stockfish() {
    use crate::engine::analyse;
    let mut t = Tracker::default();
    let opening = observe(&mut t, "start");
    let mut t = Tracker::default();
    observe(&mut t, "prom");
    let menu = observe(&mut t, "menu");
    for state in [opening, menu] {
        let mut reports = 0;
        analyse(
            &state,
            |lines| {
                reports += 1;
                assert_eq!(lines.len(), 3);
                let mut moves = std::collections::HashSet::new();
                for l in lines {
                    let m = l
                        .route
                        .parse::<UciMove>()
                        .unwrap()
                        .to_move(&state.pos)
                        .unwrap();
                    assert!(moves.insert(m));
                    if !state.choices.is_empty() {
                        assert!(state.choices.contains(&m));
                        assert!(!l.promotion.is_empty())
                    }
                }
            },
            || false,
        )
        .unwrap();
        assert_eq!(reports, 2);
        let stop = std::cell::Cell::new(false);
        analyse(&state, |_| assert!(!stop.replace(true)), || stop.get()).unwrap();
        assert!(stop.get());
    }
}

#[test]
fn review_arrows_do_not_interrupt_tracking() {
    let board = frame("start");
    let area @ Area(x, y, size) = locate(&board, None).unwrap();
    let mut tracker = Tracker::default();
    // Alternate between a normal board and marked frames without a delay.
    for diagonal in [false, true] {
        let mut marked = board.clone();
        let cell = size / 8;
        for dx in cell..6 * cell {
            let center = if diagonal {
                cell + dx
            } else {
                4 * cell + cell / 2
            };
            for dy in center - cell / 9..=center + cell / 9 {
                if dy < 2 * cell || dy >= 6 * cell {
                    continue;
                }
                let arrow = if parity((dx / cell + 8 * (dy / cell)) as usize) == 0 {
                    [133, 208, 230]
                } else {
                    [90, 177, 188]
                };
                marked.put_pixel(x + dx, y + dy, image::Rgb(arrow));
            }
        }
        for img in [&marked, &board, &marked] {
            let pos = tracker.update(read(img, area)).unwrap();
            assert_eq!(pos.pos, Chess::default());
        }
    }
    let moved = observe(&mut tracker, "0");
    assert_eq!(moved.pos.turn(), Color::Black);
    assert_eq!(
        moved.pos.board().piece_at(Square::E4),
        Some(Color::White.pawn())
    );
}

#[test]
fn colored_knight_arrows_crossing_a_pawn() {
    let board = frame("start");
    let area @ Area(x, y, size) = locate(&board, None).unwrap();
    let cell = size / 8;
    for color in [
        [255u8, 165, 0],
        [255, 35, 35],
        [0, 185, 45],
        [25, 100, 255],
        [175, 40, 255],
    ] {
        let mut marked = board.clone();
        let mut stroke = |dx, dy| {
            let pixel = marked.get_pixel_mut(x + dx, y + dy);
            for (p, c) in pixel.0.iter_mut().zip(color) {
                *p = ((u16::from(*p) * 3 + u16::from(c) * 7) / 10) as u8;
            }
        };
        let mid = cell * 13 / 2;
        let bend = cell * 11 / 2;
        for dy in bend..cell * 7 + cell / 8 {
            for dx in mid - cell / 9..=mid + cell / 9 {
                stroke(dx, dy);
            }
        }
        for dx in mid - cell..mid {
            for dy in bend - cell / 9..=bend + cell / 9 {
                stroke(dx, dy);
            }
        }
        let mut tracker = Tracker::default();
        for img in [&marked, &board, &marked] {
            let s = tracker
                .update(read(img, area))
                .unwrap_or_else(|| panic!("{color:?}"));
            assert_eq!(s.pos, Chess::default(), "{color:?}");
        }
    }
}

#[test]
fn clipped_board_edges() {
    let img = frame("start");
    let Area(x, y, size) = locate(&img, None).unwrap();
    let crop = image::imageops::crop_imm(&img, x + 3, y + 2, size, size).to_image();
    let area = locate(&crop, None).unwrap();
    let s = Tracker::default().update(read(&crop, area)).unwrap();
    assert_eq!(s.pos, Chess::default());
}

#[test]
fn last_move_highlights_near_board_edges() {
    // Two highlights on an outer rank or file obscure four of the seven
    // intersections used to find its adjacent internal grid line.
    for edge in [0, 7] {
        for rotated in [false, true] {
            let img = image::RgbImage::from_fn(1440, 1440, |x, y| {
                let (file, rank) = if rotated {
                    (y / 180, x / 180)
                } else {
                    (x / 180, y / 180)
                };
                let light = (file + rank) % 2 == 0;
                let highlighted = rank == edge && matches!(file, 2 | 5);
                image::Rgb(match (light, highlighted) {
                    (true, true) => [246, 246, 143],
                    (false, true) => [187, 202, 76],
                    (true, false) => [235, 236, 211],
                    (false, false) => [122, 148, 90],
                })
            });
            let img =
                image::imageops::resize(&img, 720, 720, image::imageops::FilterType::Triangle);
            let mut screen = image::RgbImage::new(1000, 840);
            image::imageops::overlay(&mut screen, &img, 132, 58);
            let Area(x, y, s) = locate(&screen, None).expect("highlighted board");
            assert!(x.abs_diff(132) <= 2 && y.abs_diff(58) <= 2 && s.abs_diff(720) <= 2);
        }
    }
}
