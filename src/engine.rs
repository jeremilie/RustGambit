use crate::tracker::{State, fen};
use shakmaty::{san::SanPlus, uci::UciMove, *};
use std::{
    io::{self, BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::Duration,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub route: String,
    pub san: String,
    pub score: String,
    pub cp: i32,
    pub grade: &'static str,
    pub color: u32,
    pub promotion: &'static str,
}
struct Entry {
    pv: Vec<Move>,
    cp: i32,
    mate: Option<i32>,
    depth: u32,
}
fn info(s: &str, b: &Chess) -> Option<(usize, Entry)> {
    let tokens: Vec<_> = s.split_whitespace().collect();
    let at = |key: &str| tokens.iter().position(|&s| s == key).map(|n| n + 1);
    let value = |k: &str| tokens.get(at(k)?)?.parse::<u32>().ok();
    let depth = value("depth")?;
    let rank = value("multipv").unwrap_or(1).checked_sub(1)? as usize;
    let i = at("score")?;
    let score = tokens.get(i + 1)?.parse::<i32>().ok()?.clamp(-99000, 99000);
    let mate = (*tokens.get(i)? == "mate").then_some(score);
    let cp = mate.map_or(score, |m| if m > 0 { 100000 - m } else { -100000 - m });
    let mut pos = b.clone();
    let mut pv = vec![];
    for token in tokens[at("pv")?..].iter().take(5) {
        let m = token.parse::<UciMove>().ok()?.to_move(&pos).ok()?;
        pos.play_unchecked(m);
        pv.push(m)
    }
    (!pv.is_empty()).then_some((
        rank,
        Entry {
            pv,
            cp,
            mate,
            depth,
        },
    ))
}
// Stockfish 16.1 win model used by the original classifier.
fn chance(b: &Chess, cp: i32) -> f64 {
    let m = (b.fullmoves().get() as f64 + if b.turn().is_black() { 0.5 } else { 0. })
        .clamp(8., 120.)
        / 32.;
    let a = ((-1.06249702 * m + 7.42016937) * m + 0.89425629) * m + 348.60356174;
    let k = ((-5.33122190 * m + 39.57831533) * m - 90.84473771) * m + 123.40620748;
    let wins =
        |x: i32| (1000. / (1. + ((a - (x as f64 * 3.56).clamp(-4000., 4000.)) / k).exp())).round();
    (1000. + wins(cp) - wins(-cp)) / 2000.
}
fn sacrifice(b: &Chess, pv: &[Move]) -> bool {
    if pv.len() < 3 || matches!(pv[0].role(), Role::Pawn | Role::King) || pv[0].to() != pv[1].to() {
        return false;
    }
    let material = |p: &Chess| {
        p.board()
            .iter()
            .map(|(_, pc)| {
                [0, 1, 3, 3, 5, 9, 0][pc.role as usize] * if pc.color == b.turn() { 1 } else { -1 }
            })
            .sum::<i32>()
    };
    let mut p = b.clone();
    let start = material(b);
    pv.iter().enumerate().all(|(i, &m)| {
        p.play_unchecked(m);
        i == 0 || start - material(&p) >= 2
    })
}
fn lines(b: &Chess, entries: &[Entry]) -> Vec<Line> {
    let sign = if b.turn().is_white() { 1 } else { -1 };
    let chances: Vec<_> = entries.iter().map(|e| chance(b, e.cp)).collect();
    entries
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let loss = chances[0] - chances[i];
            let gap = entries[0].cp - e.cp;
            let mut grade = [
                ("Best", 0x197643),
                ("Second", 0xa8aeb3),
                ("Third", 0xff9e3e),
            ][i];
            if i == 0 {
                if entries.len() > 1 && chances[0] >= 0.45 && chances[0] - chances[1] >= 0.18 {
                    grade = ("Great", 0x2456af)
                }
            } else if e.mate.is_some() == entries[0].mate.is_some() {
                if gap <= 30 && loss <= 0.035 {
                    grade = ("Excellent", 0x34cf67)
                } else if gap <= 85 && loss <= 0.09 {
                    grade = ("Good", 0x34cf67)
                }
            }
            if entries.len() > 1
                && chances[i] >= 0.45
                && (i == 0 || grade.0 == "Excellent")
                && sacrifice(b, &e.pv)
            {
                grade = ("Brilliant", 0x68caff)
            }
            let m = e.pv[0];
            let cp = e.cp * sign;
            let score = if let Some(n) = e.mate {
                format!("{}M{}", if n * sign < 0 { "−" } else { "" }, n.abs())
            } else {
                format!("{:+.2}", cp as f32 / 100.).replace('-', "−")
            };
            let promotion = match m.promotion() {
                Some(Role::Queen) => "Queen",
                Some(Role::Bishop) => "Bishop",
                Some(Role::Rook) => "Rook",
                Some(Role::Knight) => "Knight",
                _ => "",
            };
            Line {
                route: UciMove::from_standard(m).to_string(),
                san: SanPlus::from_move(b.clone(), m).to_string(),
                score,
                cp,
                grade: grade.0,
                color: grade.1,
                promotion,
            }
        })
        .collect()
}
fn path() -> PathBuf {
    if let Some(p) = std::env::var_os("STOCKFISH_PATH") {
        return p.into();
    }
    let name = if cfg!(windows) {
        "stockfish.exe"
    } else {
        "stockfish"
    };
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for p in [dir.join(name), dir.join("../Resources/engine").join(name)] {
            if p.is_file() {
                return p;
            }
        }
    }
    if let Ok(files) = std::fs::read_dir("engine") {
        for file in files.flatten() {
            #[cfg(unix)]
            let executable = {
                use std::os::unix::fs::PermissionsExt;
                file.metadata()
                    .is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
            };
            #[cfg(windows)]
            let executable = file
                .path()
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"));
            if executable
                && file.file_name().to_string_lossy().starts_with("stockfish")
                && file.path().is_file()
            {
                return file.path();
            }
        }
    }
    for p in ["/opt/homebrew/bin/stockfish", "/usr/local/bin/stockfish"] {
        if std::path::Path::new(p).is_file() {
            return p.into();
        }
    }
    name.into()
}
struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
pub fn analyse(
    state: &State,
    mut send: impl FnMut(Vec<Line>),
    cancel: impl Fn() -> bool,
) -> io::Result<()> {
    let b = &state.pos;
    let count = if state.choices.is_empty() {
        b.legal_moves().len()
    } else {
        state.choices.len()
    }
    .min(3);
    if count == 0 || cancel() {
        return Ok(());
    }
    let mut cmd = Command::new(path());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = Process(cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?);
    let mut input = child.0.stdin.take().unwrap();
    let output = child.0.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for l in BufReader::new(output).lines().map_while(Result::ok) {
            if tx.send(l).is_err() {
                break;
            }
        }
    });
    writeln!(input, "uci")?;
    let mut batch = vec![];
    let mut last = vec![];
    let mut preview = false;
    let start = std::time::Instant::now();
    while !cancel() {
        if start.elapsed() > Duration::from_secs(6) {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "Engine timeout"));
        }
        let s = match rx.recv_timeout(Duration::from_millis(40)) {
            Ok(s) => s,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => return Err(io::Error::other("Engine stopped")),
        };
        if s == "uciok" {
            writeln!(
                input,
                "setoption name Threads value 2\nsetoption name Hash value 48\nsetoption name MultiPV value {count}\nisready"
            )?
        }
        if s == "readyok" {
            let mut suffix = String::new();
            if !state.choices.is_empty() {
                suffix.push_str(" searchmoves");
                for m in &state.choices {
                    suffix.push_str(&format!(" {}", UciMove::from_standard(*m)))
                }
            }
            writeln!(input, "position fen {}\ngo movetime 380{suffix}", fen(b))?;
        }
        if s.starts_with("bestmove") {
            if last.is_empty() {
                last = lines(b, &batch)
            }
            if last.is_empty() {
                return Err(io::Error::other("No legal Stockfish lines"));
            }
            send(last);
            break;
        }
        if let Some((rank, e)) = info(&s, b) {
            if rank == 0 {
                batch.clear()
            }
            if rank != batch.len()
                || rank >= count
                || batch
                    .iter()
                    .any(|p| p.depth != e.depth || p.pv[0] == e.pv[0])
                || (!state.choices.is_empty() && !state.choices.contains(&e.pv[0]))
            {
                continue;
            }
            batch.push(e);
            if batch.len() == count {
                last = lines(b, &batch);
                if !preview && batch[0].depth >= 10 {
                    send(last.clone());
                    preview = true
                }
            }
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grades() {
        for turn in [Color::White, Color::Black] {
            let setup = Setup {
                turn,
                ..Default::default()
            };
            let pos = Chess::from_setup(setup, CastlingMode::Standard).unwrap();
            for (scores, want) in [
                ([40, 31, 26], ["Best", "Excellent", "Excellent"]),
                ([35, 0, -300], ["Best", "Good", "Third"]),
                ([90, -200, -340], ["Great", "Second", "Third"]),
            ] {
                let entries: Vec<_> = pos
                    .legal_moves()
                    .into_iter()
                    .zip(scores)
                    .map(|(m, cp)| Entry {
                        cp,
                        depth: 10,
                        mate: None,
                        pv: vec![m],
                    })
                    .collect();
                let result = lines(&pos, &entries);
                assert_eq!(result.iter().map(|l| l.grade).collect::<Vec<_>>(), want);
                assert_eq!(result[0].cp > 0, turn.is_white());
            }
        }
    }
    #[test]
    fn accepted_sacrifice() {
        let p = crate::tracker::parse("1r2k1r1/pbppnp1p/1b3P2/8/Q7/B1PB1q2/P4PPP/3R2K1 w - - 0 21")
            .unwrap();
        let e = info(
            "info depth 14 multipv 1 score mate 4 pv a4d7 e8d7 d3f5 d7e8 f5d7",
            &p,
        )
        .unwrap()
        .1;
        assert_eq!(lines(&p, std::slice::from_ref(&e))[0].grade, "Best");
        let other = Entry {
            cp: -1000,
            depth: 14,
            pv: vec![p.legal_moves()[0]],
            mate: None,
        };
        let result = lines(&p, &[e, other]);
        assert_eq!(result[0].grade, "Brilliant");
        assert_eq!(result[0].score, "M4");
    }
}
