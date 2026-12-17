use super::vision::{self, Tile};
use shakmaty::{fen::Fen, uci::UciMove, *};

#[derive(Clone, Default, PartialEq)]
pub struct Settings {
    pub flip: Option<bool>,
    pub turn: Option<Color>,
    pub fen: String,
}
#[derive(Clone, Debug)]
pub struct State {
    pub pos: Chess,
    pub flip: bool,
    pub uncertain: bool,
    pub estimated: bool,
    pub choices: Vec<Move>,
}
pub fn fen(b: &Chess) -> String {
    Fen::from_position(b, EnPassantMode::Always).to_string()
}
pub fn parse(f: &str) -> Option<Chess> {
    f.parse::<Fen>()
        .ok()?
        .into_position(CastlingMode::Standard)
        .ok()
}
pub fn index(s: Square, flip: bool) -> usize {
    s as usize ^ if flip { 7 } else { 56 }
}
fn square(i: usize, f: bool) -> Square {
    Square::new((i ^ if f { 7 } else { 56 }) as u32)
}
fn play(b: &Chess, m: Move) -> Chess {
    let mut p = b.clone();
    p.play_unchecked(m);
    p
}
fn position(board: Board, turn: Color) -> Option<Chess> {
    let mut s = Setup::empty();
    s.board = board;
    s.turn = turn;
    Chess::from_setup(s, CastlingMode::Standard).ok()
}
struct Observation<'a> {
    tiles: &'a [Tile],
    costs: [[f32; 128]; 64],
    symbols: [Option<Piece>; 64],
    occupied: usize,
}
impl<'a> Observation<'a> {
    fn new(tiles: &'a [Tile], refs: &[(char, Tile)]) -> Self {
        let mut costs = [[1f32; 128]; 64];
        let mut symbols = [None; 64];
        let mut occupied = 0;
        for (i, t) in tiles.iter().enumerate() {
            if !t.occupied() {
                continue;
            }
            occupied += 1;
            for (s, r) in refs {
                let d = &mut costs[i][*s as usize];
                *d = d.min(t.distance(r))
            }
            let mut names = *b"PNBRQKpnbrqk";
            names.sort_by(|a, b| costs[i][*a as usize].total_cmp(&costs[i][*b as usize]));
            let best = costs[i][names[0] as usize];
            if best <= 0.30 && costs[i][names[1] as usize] - best > 0.018 {
                symbols[i] = Piece::from_char(names[0] as char)
            }
        }
        Self {
            tiles,
            costs,
            symbols,
            occupied,
        }
    }
    fn score(&self, b: &Chess, f: bool, learning: bool) -> Option<f32> {
        if b.board().occupied().count() != self.occupied {
            return None;
        }
        let mut total = 0.;
        for (sq, p) in b.board().iter() {
            let i = index(sq, f);
            if !self.tiles[i].occupied() {
                return None;
            }
            let d = self.costs[i][p.char() as usize];
            // Check halos can change both the silhouette and the nearest piece.
            if !learning && p.role == Role::King && b.is_check() && p.color == b.turn() {
                continue;
            }
            if (!learning && d > 0.34)
                || (self.symbols[i].is_some_and(|v| v != p)
                    && (!learning
                        || self.symbols.iter().flatten().count() * 4 >= self.occupied * 3))
            {
                return None;
            }
            total += d
        }
        Some(total / self.occupied as f32)
    }
    fn snapshot(&self, f: bool, turn: Option<Color>) -> Option<(i32, State)> {
        let mut board = Board::empty();
        let mut placement = 0;
        for (i, t) in self.tiles.iter().enumerate() {
            if t.occupied() {
                let p = self.symbols[i]?;
                let sq = square(i, f);
                board.set_piece_at(sq, p);
                placement += (7 - 2 * sq.rank() as i32) * if p.color.is_white() { 1 } else { -1 };
            }
        }
        if self.occupied < 8 && board.pawns().count() < 2 {
            placement = 0
        }
        let last = self.last_move(&board, f);
        let known = turn.or_else(|| last.as_ref().map(Position::turn));
        let side = known.unwrap_or(Color::from_white(!f));
        let pos = if let Some(p) = last.filter(|p| p.turn() == side) {
            placement += 1000;
            p
        } else {
            position(board.clone(), side).or_else(|| {
                if known.is_none() {
                    position(board, !side)
                } else {
                    None
                }
            })?
        };
        Some((
            placement,
            State {
                uncertain: known.is_none() && !pos.is_check(),
                pos,
                flip: f,
                estimated: false,
                choices: vec![],
            },
        ))
    }
    fn last_move(&self, b: &Board, f: bool) -> Option<Chess> {
        let bg: Vec<_> = self.tiles.iter().map(|t| t.bg).collect();
        let palette = vision::palette(&bg);
        let marks: Vec<_> = (0..64)
            .filter(|&i| (0..3).any(|j| bg[i][j].abs_diff(palette[vision::parity(i)][j]) > 36))
            .map(|i| square(i, f))
            .collect();
        if !(2..=3).contains(&marks.len()) {
            return None;
        }
        let empty: Vec<_> = marks
            .iter()
            .copied()
            .filter(|&s| b.piece_at(s).is_none())
            .collect();
        if empty.len() != 1 {
            return None;
        }
        let src = empty[0];
        let mut result = None;
        for dst in marks {
            let mut before = b.clone();
            let Some(p) = before.remove_piece_at(dst) else {
                continue;
            };
            before.set_piece_at(src, p);
            if p.role == Role::Pawn && src.file() != dst.file() {
                before.set_piece_at(dst, (!p.color).knight())
            }
            if let Some(pos) = position(before, p.color)
                && let Ok(m) = (UciMove::Normal {
                    from: src,
                    to: dst,
                    promotion: None,
                })
                .to_move(&pos)
            {
                if result.is_some() {
                    return None;
                }
                result = Some(play(&pos, m));
            }
        }
        result
    }
}
#[derive(Default)]
pub struct Tracker {
    pub settings: Settings,
    current: Option<State>,
    refs: Vec<(char, Tile)>,
    previous: Vec<Tile>,
    history: Vec<State>,
}
impl Tracker {
    fn init(&self, o: &Observation) -> Option<State> {
        let cfg = &self.settings;
        let fixed = cfg.flip.or_else(|| vision::labels(o.tiles));
        let flips = [false, true]
            .into_iter()
            .filter(|f| fixed.is_none_or(|x| x == *f));
        let simple = |pos, flip| State {
            pos,
            flip,
            uncertain: false,
            estimated: false,
            choices: vec![],
        };
        if !cfg.fen.trim().is_empty() {
            let pos = parse(cfg.fen.trim())?;
            let mut matches: Vec<_> = flips
                .filter_map(|f| Some((o.score(&pos, f, true)?, f)))
                .collect();
            matches.sort_by(|a, b| a.0.total_cmp(&b.0));
            if matches.len() == 2 && matches[1].0 - matches[0].0 < 0.045 {
                return None;
            }
            return Some(simple(pos, matches.first()?.1));
        }
        if o.occupied == 32 {
            let tone = |i: usize| o.tiles[i..i + 8].iter().map(|t| t.light).sum::<f32>() / 8.;
            if let Some(f) =
                fixed.or_else(|| ((tone(8) - tone(48)).abs() > 0.095).then(|| tone(8) > tone(48)))
            {
                let start = Chess::default();
                for b in std::iter::once(start.clone())
                    .chain(start.legal_moves().into_iter().map(|m| play(&start, m)))
                {
                    if cfg.turn.is_none_or(|c| c == b.turn()) && o.score(&b, f, true).is_some() {
                        let mut groups = [None::<&Tile>; 128];
                        if b.board().iter().all(|(s, p)| {
                            let t = &o.tiles[index(s, f)];
                            groups[p.char() as usize].get_or_insert(t).distance(t) < 0.32
                        }) {
                            return Some(simple(b, f));
                        }
                    }
                }
            }
        }
        let mut candidates: Vec<_> = flips.filter_map(|f| o.snapshot(f, cfg.turn)).collect();
        candidates.sort_by_key(|(score, s)| (*score, !s.flip));
        let many = candidates.len() > 1;
        let mut s = candidates.pop()?.1;
        s.estimated = many;
        Some(s)
    }
    fn follow(&self, o: &Observation, old: &State) -> Option<State> {
        let mut bases = vec![old.clone()];
        if old.uncertain
            && let Some(pos) = position(old.pos.board().clone(), !old.pos.turn())
        {
            bases.push(State { pos, ..old.clone() })
        }
        if old.estimated
            && let Some((_, other)) =
                Observation::new(&self.previous, &self.refs).snapshot(!old.flip, None)
        {
            if other.uncertain
                && let Some(pos) = position(other.pos.board().clone(), !other.pos.turn())
            {
                bases.push(State {
                    pos,
                    ..other.clone()
                })
            }
            bases.push(other)
        }
        let flips = [old.flip, !old.flip]
            .into_iter()
            .filter(|f| self.settings.flip.is_none_or(|x| x == *f));
        for f in flips.clone() {
            if o.score(&old.pos, f, false).is_some() {
                return Some(State {
                    flip: f,
                    ..old.clone()
                });
            }
        }
        let moves = old.pos.legal_moves();
        for m in moves.iter().filter(|m| m.is_promotion()) {
            let cells = [0, 1, 2, 3].map(|n| {
                index(
                    Square::new(
                        m.to().file() as u32
                            + 8 * if old.pos.turn().is_white() { 7 - n } else { n },
                    ),
                    old.flip,
                )
            });
            if cells.iter().all(|&i| o.tiles[i].occupied())
                && cells
                    .iter()
                    .filter(|&&i| self.previous[i].distance(&o.tiles[i]) > 0.15)
                    .count()
                    >= 2
                && (0..64).all(|i| {
                    cells.contains(&i)
                        || i == index(m.from().unwrap(), old.flip)
                        || self.previous[i].distance(&o.tiles[i]) < 0.2
                })
            {
                return Some(State {
                    choices: moves
                        .iter()
                        .copied()
                        .filter(|v| v.from() == m.from() && v.to() == m.to())
                        .collect(),
                    ..old.clone()
                });
            }
        }
        for depth in 1..=2 {
            let mut best = None;
            let mut low = f32::INFINITY;
            for base in &bases {
                for m in base.pos.legal_moves() {
                    let p = play(&base.pos, m);
                    let mut consider = |b: &Chess| {
                        for f in flips.clone() {
                            if let Some(cost) = o.score(b, f, false)
                                && cost < low
                            {
                                low = cost;
                                best = Some(State {
                                    pos: b.clone(),
                                    flip: f,
                                    estimated: old.estimated && base.flip == old.flip,
                                    uncertain: false,
                                    choices: vec![],
                                })
                            }
                        }
                    };
                    if depth == 1 {
                        consider(&p)
                    } else {
                        for n in p.legal_moves() {
                            consider(&play(&p, n))
                        }
                    }
                }
            }
            if best.is_some() {
                return best;
            }
            if let Some(s) = self
                .history
                .iter()
                .rev()
                .find(|s| o.score(&s.pos, s.flip, false).is_some())
            {
                return Some(s.clone());
            }
        }
        None
    }
    pub fn update(&mut self, tiles: Vec<Tile>) -> Option<State> {
        if self.refs.is_empty() {
            self.refs = vision::templates()
        }
        let o = Observation::new(&tiles, &self.refs);
        let next = self.current.as_ref().and_then(|s| self.follow(&o, s));
        let learning = next.is_none();
        let state = next.or_else(|| self.init(&o))?;
        if !state.choices.is_empty() {
            return Some(state);
        }
        if learning {
            self.history.clear();
            self.refs.truncate(104);
            self.refs.extend(
                state
                    .pos
                    .board()
                    .iter()
                    .map(|(s, p)| (p.char(), tiles[index(s, state.flip)].clone())),
            );
        }
        if let Some(old) = self.current.replace(state.clone())
            && old.pos != state.pos
            && !learning
        {
            if self.history.len() >= 100 {
                self.history.remove(0);
            }
            self.history.push(old)
        }
        self.previous = tiles;
        Some(state)
    }
}
