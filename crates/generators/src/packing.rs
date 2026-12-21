//! Candidate solver: integer rectangles, half-open, in a caller-bounded domain.
//! Inputs include one positive-side gap; the container gets the same extension.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rect {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
}

impl Rect {
    pub fn right(self) -> i64 {
        self.x + self.w
    }
    pub fn top(self) -> i64 {
        self.y + self.h
    }
}

/// Evaluate each possible left support, sliding up to the first free interval.
/// `occupied` includes fixed obstacles and must be ordered by increasing y.
pub fn fit(bed: Rect, occupied: &[Rect], sizes: &[(u8, i64, i64)]) -> Option<(u8, Rect)> {
    let xmax = occupied.iter().map(|r| r.right()).max().unwrap_or(bed.x);
    let ymax = occupied.iter().map(|r| r.top()).max().unwrap_or(bed.y);
    let mut best = None;
    for &(turn, w, h) in sizes {
        for x in std::iter::once(bed.x).chain(occupied.iter().map(|r| r.right())) {
            if x < bed.x || x + w > bed.right() {
                continue;
            }
            let mut y = bed.y;
            for r in occupied {
                if r.y >= y + h {
                    break;
                }
                if x < r.right() && x + w > r.x {
                    y = y.max(r.top());
                }
            }
            if y + h > bed.top() {
                continue;
            }
            let width = xmax.max(x + w) - bed.x;
            let depth = ymax.max(y + h) - bed.y;
            let score = (width * depth, width.max(depth), y, x, turn);
            if best.is_none_or(|(s, _)| score < s) {
                best = Some((score, (turn, Rect { x, y, w, h })));
            }
        }
    }
    best.map(|(_, v)| v)
}
