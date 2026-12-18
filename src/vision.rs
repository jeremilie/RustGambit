use image::{RgbImage, imageops};
type Pixel = [u8; 3];
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Area(pub u32, pub u32, pub u32);
fn diff(a: Pixel, b: Pixel) -> u8 {
    (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap()
}
fn median(mut colors: Vec<Pixel>) -> Pixel {
    std::array::from_fn(|i| {
        colors.sort_unstable_by_key(|c| c[i]);
        colors[colors.len() / 2][i]
    })
}
pub fn parity(i: usize) -> usize {
    (i + i / 8) % 2
}
impl Area {
    pub fn fits(self, img: &RgbImage) -> bool {
        self.2 >= 64
            && self.0.saturating_add(self.2) <= img.width()
            && self.1.saturating_add(self.2) <= img.height()
    }
    fn score(self, img: &RgbImage) -> usize {
        if !self.fits(img) {
            return 0;
        }
        let colors: Vec<_> = (0..64)
            .map(|i| {
                median(
                    [13, 87]
                        .into_iter()
                        .flat_map(|x| {
                            [13, 87].map(move |y| {
                                img.get_pixel(
                                    self.0 + (i % 8 * 100 + x) * self.2 / 800,
                                    self.1 + (i / 8 * 100 + y) * self.2 / 800,
                                )
                                .0
                            })
                        })
                        .collect(),
                )
            })
            .collect();
        let p = palette(&colors);
        if diff(p[0], p[1]) < 13 {
            return 0;
        }
        colors
            .iter()
            .enumerate()
            .filter(|(i, c)| diff(**c, p[parity(*i)]) < 18)
            .count()
    }
}
pub fn palette(colors: &[Pixel]) -> [Pixel; 2] {
    [0, 1].map(|p| {
        median(
            (0..64)
                .filter(|&i| parity(i) == p)
                .map(|i| colors[i])
                .collect(),
        )
    })
}

// Project saddle points onto each axis and fit seven equidistant internal grid lines.
fn axes(hist: &[u32]) -> Vec<(u32, u32, u32)> {
    let mut peaks: Vec<_> = (2..hist.len().saturating_sub(2))
        .filter(|&i| hist[i] >= 4 && hist[i] > hist[i - 1] && hist[i] >= hist[i + 1])
        .collect();
    peaks.sort_by_key(|&i| std::cmp::Reverse(hist[i]));
    peaks.truncate(60);
    peaks.sort();
    let mut out = vec![];
    for &a in &peaks {
        for &b in &peaks {
            if b < a + 40 {
                continue;
            }
            // Last-move and selection highlights can obscure both outer
            // lines on one side. Try all spans covering at least five lines.
            for (first, last) in [(1, 7), (2, 7), (1, 6), (2, 6), (1, 5), (3, 7)] {
                let step = (b - a) as f32 / (last - first) as f32;
                let origin = a as f32 - first as f32 * step;
                let margin = (step * 0.07).max(4.);
                if step < 10. || origin < -margin || origin + 8. * step > hist.len() as f32 + margin
                {
                    continue;
                }
                // Prefer longer baselines when the peak evidence is tied.
                let mut score = last - first;
                let mut count = 0;
                for j in 1..=7 {
                    let i = (origin + step * j as f32).round() as usize;
                    let v = *hist[i - 2..=i + 2].iter().max().unwrap();
                    if v >= 4 {
                        count += 1;
                        score += v.min(45)
                    }
                }
                if count >= 5 {
                    out.push((score, origin.round() as u32, (step * 8.).round() as u32))
                }
            }
        }
    }
    out.sort_by(|a, b| b.cmp(a));
    out.dedup();
    out.truncate(32);
    out
}
pub fn locate(img: &RgbImage, prior: Option<Area>) -> Option<Area> {
    if let Some(r) = prior
        && r.score(img) >= 56
    {
        return Some(r);
    }
    let (w, h) = img.dimensions();
    let mut xs = vec![0; w as usize];
    let mut ys = vec![0; h as usize];
    for y in 5..h.saturating_sub(5) {
        for x in 5..w.saturating_sub(5) {
            let a = img.get_pixel(x - 2, y - 2).0;
            let b = img.get_pixel(x + 1, y - 2).0;
            if diff(a, b) < 13 {
                continue;
            }
            let c = img.get_pixel(x - 2, y + 1).0;
            let d = img.get_pixel(x + 1, y + 1).0;
            // Reject text and line crossings that do not extend into solid quadrants.
            if diff(a, d) < 12
                && diff(b, c) < 12
                && diff(a, img.get_pixel(x - 5, y - 5).0) < 14
                && diff(a, img.get_pixel(x + 4, y + 4).0) < 14
                && diff(b, img.get_pixel(x - 5, y + 4).0) < 14
                && diff(b, img.get_pixel(x + 4, y - 5).0) < 14
            {
                xs[x as usize] += 1;
                ys[y as usize] += 1;
            }
        }
    }
    let vertical = axes(&ys);
    let mut best = None;
    let mut top = 0;
    for (sx, x, s) in axes(&xs) {
        for &(sy, y, t) in &vertical {
            if s.abs_diff(t) > 6 {
                continue;
            }
            let size = (s + t).div_ceil(2).min(w - x).min(h - y);
            let r = Area((x + 1).min(w - size), (y + 1).min(h - size), size);
            let score = r.score(img) as u32;
            if score >= 53 && score * 10 + sx + sy > top {
                top = score * 10 + sx + sy;
                best = Some(r)
            }
        }
    }
    best
}
#[derive(Clone, Default)]
pub struct Tile {
    mask: [u64; 23],
    obscured: [u64; 23],
    pub light: f32,
    texture: f32,
    pub bg: Pixel,
    mark: Vec<u8>,
}
impl Tile {
    fn count(&self) -> u32 {
        self.mask.iter().map(|m| m.count_ones()).sum()
    }
    pub fn occupied(&self) -> bool {
        self.count() >= 36
    }
    pub fn distance(&self, b: &Self) -> f32 {
        if !self.occupied() && !b.occupied() {
            return 0.;
        }
        // Covered pixels provide no evidence for or against a piece silhouette.
        let mut common = 0;
        let mut union = 0;
        for i in 0..self.mask.len() {
            let visible = !(self.obscured[i] | b.obscured[i]);
            common += (self.mask[i] & b.mask[i] & visible).count_ones();
            union += ((self.mask[i] | b.mask[i]) & visible).count_ones();
        }
        0.70 * (1. - common as f32 / union.max(1) as f32)
            + 0.24 * (self.light - b.light).abs()
            + 0.06 * (self.texture - b.texture).abs()
    }
}
pub fn templates() -> Vec<(char, Tile)> {
    // Each record has one symbol, two little-endian floats and 1444 packed silhouette bits.
    include_bytes!("../assets/pieces.bin")[..104 * 190]
        .as_chunks::<190>()
        .0
        .iter()
        .map(|r| {
            let mut t = Tile {
                light: f32::from_le_bytes(r[1..5].try_into().unwrap()),
                texture: f32::from_le_bytes(r[5..9].try_into().unwrap()),
                ..Default::default()
            };
            for i in 0..1444 {
                if r[9 + i / 8] & (128 >> (i % 8)) != 0 {
                    t.mask[i / 64] |= 1 << (i % 64)
                }
            }
            (r[0] as char, t)
        })
        .collect()
}
fn tile(pixel: impl Fn(usize, usize) -> Pixel) -> Tile {
    let mut corners = vec![];
    for x in (4..9).chain(35..40) {
        for y in (4..9).chain(35..40) {
            corners.push(pixel(x, y))
        }
    }
    // Colored review arrows can span the center of empty squares and run
    // through two opposite corners. Estimate the background without them.
    let ink = |[r, g, b]: Pixel| {
        r.max(g).max(b) - r.min(g).min(b) > 85
            || b.saturating_sub(r) > 30 && g.saturating_sub(r) > 20 && b >= g.saturating_sub(20)
    };
    // Keep saturated board colors and full-square move highlights.
    if corners.iter().filter(|&&p| !ink(p)).count() >= 30 {
        corners.retain(|&p| !ink(p));
    }
    let bg = median(corners.clone());
    corners.sort_by_key(|&c| diff(bg, c));
    let threshold = diff(bg, corners[corners.len() * 2 / 3])
        .saturating_mul(2)
        .saturating_add(5)
        .clamp(20, 40);
    let mut t = Tile {
        bg,
        ..Default::default()
    };
    for y in 2..15 {
        for x in 1..10 {
            t.mark.push(u8::from(diff(bg, pixel(x, y)) > 25))
        }
    }
    // The dark border of a green guide can look like a piece on its own.
    // Expand the green mask three pixels to cover the antialiased border.
    let mut guide_outline = [0u64; 44];
    for y in 0usize..44 {
        for x in 0usize..44 {
            let c @ [r, g, b] = pixel(x, y);
            if g.saturating_sub(r) > 48 && g.saturating_sub(b) > 32 && diff(bg, c) > threshold {
                let band = (0x7fu64 << x) >> 3;
                for row in &mut guide_outline[y.saturating_sub(3)..=(y + 3).min(43)] {
                    *row |= band;
                }
            }
        }
    }
    let mut fg = [false; 1444];
    for (i, p) in fg.iter_mut().enumerate() {
        let (x, y) = (i % 38 + 3, i / 38 + 3);
        if diff(bg, pixel(x, y)) <= threshold {
            continue;
        }
        // Include the one-pixel fringe left by triangle downsampling.
        *p = ![(x, y), (x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
            .into_iter()
            .any(|(a, b)| {
                let c = pixel(a, b);
                ink(c) && diff(bg, c) > threshold
            });
        *p &= guide_outline[y] & (1 << x) == 0;
        if !*p {
            t.obscured[i / 64] |= 1 << (i % 64);
        }
    }
    let mut pixels = vec![];
    let (mut l, mut r, mut u, mut d) = (38, 0, 38, 0);
    for i in 0..1444 {
        if !fg[i] {
            continue;
        }
        fg[i] = false;
        let mut group = vec![i];
        let mut k = 0;
        let mut center = false;
        while k < group.len() {
            let (x, y) = (group[k] % 38, group[k] / 38);
            k += 1;
            center |= (7..31).contains(&x) && (7..31).contains(&y);
            for yy in y.saturating_sub(1)..=(y + 1).min(37) {
                for xx in x.saturating_sub(1)..=(x + 1).min(37) {
                    let j = yy * 38 + xx;
                    if fg[j] {
                        fg[j] = false;
                        group.push(j)
                    }
                }
            }
        }
        if !center || group.len() < 12 {
            continue;
        }
        for j in group {
            let (x, y) = (j % 38, j / 38);
            l = l.min(x);
            r = r.max(x);
            u = u.min(y);
            d = d.max(y);
            t.mask[j / 64] |= 1 << (j % 64);
            let [a, b, c] = pixel(x + 3, y + 3);
            pixels.push((299 * a as u32 + 587 * b as u32 + 114 * c as u32 + 500) / 1000);
        }
    }
    if !t.occupied() {
        return t;
    }
    let (w, h) = (r + 1 - l, d + 1 - u);
    if w.max(h) <= 16
        && w.abs_diff(h) <= 2
        && (l + r).abs_diff(37) <= 4
        && (u + d).abs_diff(37) <= 4
        && (0.62..=0.91).contains(&(pixels.len() as f32 / (w * h) as f32))
    {
        t.mask = [0; 23];
        return t;
    }
    pixels.sort_unstable();
    t.light = pixels[pixels.len() / 2] as f32 / 255.;
    let avg = pixels.iter().sum::<u32>() as f32 / pixels.len() as f32;
    t.texture = (pixels
        .iter()
        .map(|&v| (v as f32 - avg).powi(2))
        .sum::<f32>()
        / pixels.len() as f32)
        .sqrt()
        / 128.;
    t
}
pub fn read(img: &RgbImage, Area(x, y, s): Area) -> Vec<Tile> {
    let board = imageops::resize(
        &imageops::crop_imm(img, x, y, s, s).to_image(),
        352,
        352,
        imageops::FilterType::Triangle,
    );
    // A clipped edge stretches the normalized grid. Measure each internal
    // boundary separately so the far side can have a different offset.
    let offset = |vertical: bool| {
        let mut shifts = [0; 7];
        for edge in 1..8 {
            let mut votes = [0; 7];
            for along in 0..352 {
                let sample = |at| {
                    if vertical {
                        board.get_pixel(at, along).0
                    } else {
                        board.get_pixel(along, at).0
                    }
                };
                for (j, v) in votes.iter_mut().enumerate() {
                    let at = edge * 44 + j as u32 - 3;
                    if diff(sample(at - 1), sample(at)) > 35 {
                        *v += 1;
                    }
                }
            }
            let best = (0..7).max_by_key(|&i| votes[i]).unwrap();
            if votes[best] > 100 && votes[best] > 2 * votes[3] {
                shifts[edge as usize - 1] = best as i32 - 3;
            }
        }
        shifts
    };
    let dx = offset(true);
    let dy = offset(false);
    (0..64)
        .map(|i| {
            tile(|a, b| {
                board
                    .get_pixel(
                        ((i % 8 * 44 + a) as i32 + dx[(i % 8).min(6)]).clamp(0, 351) as u32,
                        ((i / 8 * 44 + b) as i32 + dy[(i / 8).min(6)]).clamp(0, 351) as u32,
                    )
                    .0
            })
        })
        .collect()
}
pub fn labels(ts: &[Tile]) -> Option<bool> {
    let ranks = &include_bytes!("../assets/pieces.bin")[104 * 190..];
    let [a, b] = [false, true].map(|flip| {
        (0..8)
            .map(|r| {
                let m = &ts[r * 8].mark;
                let offset = if flip { 7 - r } else { r } * 117;
                let mut best = 0f32;
                for dy in -2..=2 {
                    for dx in -2..=2 {
                        let (mut n, mut c, mut both) = (0, 0, 0);
                        for i in 0..117 {
                            let (x, y) = (i % 9 + dx, i / 9 + dy);
                            let v = (0..9).contains(&x)
                                && (0..13).contains(&y)
                                && m[(y * 9 + x) as usize] != 0;
                            let w = ranks[offset + i as usize] != 0;
                            n += v as u32;
                            c += w as u32;
                            both += (v && w) as u32
                        }
                        best = best.max(both as f32 / ((n * c) as f32).sqrt());
                    }
                }
                best
            })
            .sum::<f32>()
            / 8.
    });
    (a.max(b) > 0.77 && (a - b).abs() > 0.075).then_some(b > a)
}
