//! A band is indexed in reading order: top row first, then the remaining cells below.
//! Only geometry varies with metadata. Band boundaries never depend on image loading.
use super::*;

pub(super) const GAP: f32 = 3.;

#[derive(Default, Copy, Clone, PartialEq, Eq, Debug)]
pub(super) enum Style {
    Mosaic,
    Justified,
    Waterfall,
    #[default]
    Grid,
}
pub(super) const STYLES: [Style; 4] = [
    Style::Mosaic,
    Style::Justified,
    Style::Waterfall,
    Style::Grid,
];
pub(super) const LABELS: [&str; 4] = ["大小拼贴", "等高变宽", "瀑布流", "规则网格"];
impl Style {
    pub(super) fn key(self) -> &'static str {
        ["mosaic", "justified", "waterfall", "grid"][self as usize]
    }
    pub(super) fn read(value: &Value) -> Self {
        STYLES
            .into_iter()
            .find(|s| value.as_str() == Some(s.key()))
            .unwrap_or_default()
    }
}

#[test]
fn layout_preferences_have_stable_keys_and_a_safe_default() {
    for style in STYLES {
        assert_eq!(Style::read(&json!(style.key())), style);
    }
    for v in [Value::Null, json!("other"), json!(true)] {
        assert_eq!(Style::read(&v), Style::Grid);
    }
}

// Both endpoint grids use the same moving square slots. As the last column
// enters through the right clip edge, only slots changing identity dissolve.
#[derive(Default)]
pub(super) struct GridRows {
    pub(super) pitch: f32,
    narrow: usize,
    wide: usize,
    pub(super) mix: f32,
    pivot: Option<usize>,
    // Sorted by narrow row start. The second range is the matching wide row.
    pairs: Vec<(usize,usize,usize)>,
}

impl GridRows {
    pub(super) fn new(width:f32, density:f32, rail:Option<(f32,f32)>) -> Self {
        let count=|w:f32| ((w/(density+GAP)).floor() as usize).max(1);
        let w=width+GAP;
        let mut rows=Self{pitch:w/count(w) as f32,..Self::default()};
        if let Some((travel,span))=rail.filter(|&(x,s)|x>0. && x<s) {
            let lo=w-travel;
            let hi=lo+span;
            let (a,b)=(count(lo),count(hi));
            if a<b && lo>0. {
                // The rail already eases time. Use its distance so reversals
                // and dragging retrace exactly the same track.
                rows.mix=travel/span;
                rows.pitch=lerp(lo/a as f32..=hi/b as f32,rows.mix);
                rows.narrow=a;
                rows.wide=b;
            }
        }
        rows
    }
    pub(super) fn blending(&self)->bool {self.narrow>0}
    pub(super) fn stride(&self,cols:usize)->usize {
        if self.blending(){self.narrow}else{cols}
    }
    pub(super) fn group(&mut self, first:usize, end:usize, anchor:Option<usize>) {
        if !self.blending() || end-first<=self.narrow {return;}
        let low=(end-first).div_ceil(self.narrow);
        let high=(end-first).div_ceil(self.wide);
        // When deep in a long day, pair the two rows containing the reader's
        // anchor. Collapse surplus rows above and below, never under it.
        let mut skip=0;
        if let Some(i)=anchor.filter(|&i|first<=i && i<end) {
            self.pivot=Some(i);
            let k=i-first;
            skip=(k/self.narrow-k/self.wide).min(low-high);
        }
        for row in 0..low {
            let j=if (skip..skip+high).contains(&row){first+(row-skip)*self.wide}else{end};
            self.pairs.push((first+row*self.narrow,j,(j+self.wide).min(end)));
        }
    }
    pub(super) fn paired(&self,start:usize,end:usize)->(usize,usize) {
        if self.pairs.is_empty(){return (start,end);}
        self.pairs.binary_search_by_key(&start,|t|t.0)
            .map_or((start,end),|i|(self.pairs[i].1,self.pairs[i].2))
    }
    pub(super) fn advance(&self,start:usize)->f32 {
        let (a,b)=self.paired(start,start+1);
        if a==b {self.pitch*(1.-self.mix)}else{self.pitch}
    }
    pub(super) fn scale(&self,start:usize)->f32 {
        if !self.blending(){return 1.;}
        ((self.advance(start)-GAP)/(self.pitch-GAP).max(0.01)).clamp(0.,1.)
    }
}

impl LayoutData {
    // The index is always into the same immutable filtered order as the row ranges.
    pub(super) fn tile(&self, index: usize, start: usize, y: f32) -> Rect {
        if let Some(r) = self.tiles.get(index) {
            return *r;
        }
        let x=(index-start) as f32*(self.cell+GAP);
        let height=if self.grid.pitch>0. {self.grid.pitch-GAP} else {self.cell};
        let scale=self.grid.scale(start);
        Rect::from_min_size(pos2(x+self.cell*(1.-scale)*0.5,y),vec2(self.cell,height)*scale)
    }

    // The first photo in a row often moves to the previous row on a
    // capacity change. Anchor near the viewport centre while folding.
    pub(super) fn rail_anchor(&self) -> Option<(usize,f32)> {
        if self.style!=Style::Grid || self.top<=1. || self.viewport<=0. {return None;}
        if let Some(i)=self.grid.pivot {
            let k=self.rows.partition_point(|row|row.0<=i).checked_sub(1)?;
            let row=&self.rows[k];
            return Some((i,self.tile(i,row.0,row.2).center().y-self.top));
        }
        let centre=self.top+self.viewport*0.5;
        let start=self.rows.partition_point(|r|r.2<centre).saturating_sub(2);
        self.rows[start..].iter().take(5)
            .filter(|r|r.3.is_empty() && self.grid.scale(r.0)==1.)
            .map(|r|{
                let j=r.0+(r.1-r.0)/2;
                (j,self.tile(j,r.0,r.2).center().y-self.top)
            })
            .min_by(|a,b|(a.1-self.viewport*0.5).abs().total_cmp(&(b.1-self.viewport*0.5).abs()))
    }
    pub(super) fn anchor(&self) -> Option<(usize, f32)> {
        if self.viewport <= 0. || self.top <= 1. {
            return None;
        }
        let y = self.top + self.viewport * 0.5;
        let start = self.rows.partition_point(|r| r.2 < y).saturating_sub(2);
        self.rows[start..]
            .iter()
            .take(4)
            .filter(|r| r.3.is_empty())
            .flat_map(|r| (r.0..r.1).map(move |i| (i, self.tile(i, r.0, r.2).center())))
            .min_by(|a, b| (a.1.y - y).abs().total_cmp(&(b.1.y - y).abs()))
            .map(|(i, p)| (i, p.y - self.top))
    }

    pub(super) fn band(
        &mut self,
        start: usize,
        remaining: usize,
        ratio: impl Fn(usize) -> f32,
    ) -> usize {
        if self.style == Style::Justified {
            let n = self.cols.min(remaining);
            let weight = |i| ratio(i).clamp(0.48, 2.4);
            let sum = (0..n).map(weight).sum::<f32>();
            let width = self.width.min((self.cell + GAP) * n as f32 * 1.7);
            let unit = (width - GAP * (n - 1) as f32) / sum;
            let h = unit.min(self.cell * 1.6);
            let mut x = 0.;
            for i in 0..n {
                let w = unit * weight(i);
                self.tiles
                    .push(Rect::from_min_size(pos2(x, self.height), vec2(w, h)));
                x += w + GAP;
            }
            self.height += h + GAP;
            return start + n;
        }
        if self.style == Style::Waterfall {
            // Bounded bands let the viewport skip whole groups. Finish each
            // group with one tile per column so the next group has no holes.
            // Split the last two bands when a full band would leave a short tail.
            let n = if remaining > 3 * self.cols && remaining < 4 * self.cols {
                remaining.div_ceil(2)
            } else {
                remaining.min(3 * self.cols)
            };
            let origin = self.height;
            let mut bottoms = vec![origin; self.cols.min(n)];
            let tail = n - bottoms.len();
            let natural = |i| self.cell / ratio(i).clamp(0.55, 1.9);
            let mut edge = 0_f32;
            for i in 0..n {
                if i == tail {
                    // Fit the last tile in each column to one shared baseline.
                    // Use the mean of their natural ends, with a minimum tile height.
                    let average = bottoms
                        .iter()
                        .enumerate()
                        .map(|(k, y)| y - origin + natural(tail + k))
                        .sum::<f32>()
                        / bottoms.len() as f32;
                    edge = (origin + average).max(self.height + self.cell * 0.55) + GAP;
                }
                let (c, y) = bottoms
                    .iter()
                    .copied()
                    .enumerate()
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .unwrap();
                let h = if i >= tail {
                    edge - y - GAP
                } else {
                    natural(i)
                };
                self.tiles.push(Rect::from_min_size(
                    pos2(c as f32 * (self.cell + GAP), y),
                    vec2(self.cell, h),
                ));
                bottoms[c] = y + h + GAP;
                self.height = self.height.max(bottoms[c]);
            }
            return start + n;
        }
        let ncols = self.cols.max(3);
        let capacity = 2 * ncols - 3;
        let mut count = remaining.min(capacity);
        if remaining == count + 1 && count > 3 {
            count -= 1;
        }
        let y = self.height;
        if count <= 2 || count < ncols {
            // Keep sparse days compact. Wide photos get more of the available line.
            let weight = |j| ratio(j).clamp(0.72, 1.8);
            let total = (0..count).map(weight).sum::<f32>();
            let max_w = self.width.min((self.cell + GAP) * count as f32 * 1.65);
            let unit = (max_w - GAP * (count - 1) as f32) / total;
            let h = unit.clamp(self.cell * 0.65, self.cell * 1.25);
            let mut x = 0.;
            for j in 0..count {
                let w = unit * weight(j);
                self.tiles.push(Rect::from_min_size(pos2(x, y), vec2(w, h)));
                x += w + GAP;
            }
            self.height += h + GAP;
        } else {
            // An even count uses one wide tile in the lower row. Put the hero at
            // an edge in that case so the two adjacent slots are always available.
            let cols = (count + 4) / 2;
            let wide = count % 2 == 0;
            let pitch = (self.width + GAP) / cols as f32;
            let step = (pitch * 0.89).min(self.cell * 1.10 + GAP);
            let aspect = (pitch * 2. - GAP) / (step * 2. - GAP);
            let score = |j| (ratio(j) / aspect).ln().abs();
            let hero = (0..cols - 1)
                .filter(|&j| !wide || j == 0 || j == cols - 2)
                .min_by(|&a, &b| {
                    score(a).total_cmp(&score(b)).then_with(|| {
                        if start % 2 == 0 {
                            a.cmp(&b)
                        } else {
                            b.cmp(&a)
                        }
                    })
                })
                .unwrap();
            for col in 0..cols - 1 {
                let big = col == hero;
                let x = if col > hero { col + 1 } else { col };
                let span = if big { 2. } else { 1. };
                self.tiles.push(Rect::from_min_size(
                    pos2(x as f32 * pitch, y),
                    vec2(span * pitch - GAP, span * step - GAP),
                ));
            }
            let mut x = 0;
            for j in cols - 1..count {
                if x == hero {
                    x += 2;
                }
                let span = if wide && j == cols - 1 { 2 } else { 1 };
                self.tiles.push(Rect::from_min_size(
                    pos2(x as f32 * pitch, y + step),
                    vec2(span as f32 * pitch - GAP, step - GAP),
                ));
                x += span;
            }
            self.height += 2. * step;
        }
        start + count
    }
}

#[test]
fn all_bands_keep_order_and_disjoint_bounds() {
    for style in [Style::Mosaic, Style::Justified, Style::Waterfall] {
        for cols in 1..=14 {
            for n in [1, 2, 3, 4, 5, 8, 17, 5328] {
                let mut l = LayoutData {
                    cols,
                    style,
                    width: cols as f32 * 152. - GAP,
                    cell: 142.,
                    ..Default::default()
                };
                let mut i = 0;
                while i < n {
                    let y = l.height;
                    let end = l.band(i, n - i, |k| [1., 0.09, 7.2, 0.75, 1.33][(i + k) % 5]);
                    assert_eq!(end, l.tiles.len());
                    if style == Style::Waterfall {
                        let aligned = l.tiles[i..end]
                            .iter()
                            .filter(|r| (r.bottom() + GAP - l.height).abs() < 0.1)
                            .count();
                        assert_eq!(
                            aligned,
                            cols.min(end - i),
                            "uneven waterfall edge at {i} of {n}"
                        );
                        if end < n {
                            assert!(n - end >= cols);
                        }
                    }
                    for j in i..end {
                        let r = l.tiles[j];
                        assert!(
                            r.is_positive()
                                && r.left() >= 0.
                                && r.right() <= l.width + 0.01
                                && r.top() >= y
                                && r.bottom() < l.height
                        );
                        assert!(!l.tiles[i..j].iter().any(|t| t.intersects(r)));
                        if j > i {
                            let prev = l.tiles[j - 1];
                            assert!(
                                prev.top() < r.top()
                                    || prev.top() == r.top() && prev.left() < r.left()
                            );
                        }
                    }
                    i = end;
                }
                assert_eq!(i, n);
            }
        }
    }
}
