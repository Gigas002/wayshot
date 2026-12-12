//! Painting solid rectangles in order, each replacing what is under it, as a set of
//! rectangles that don't overlap: shown on top of each other in any order (each over
//! nothing), they look like the painting.

#[cfg(test)]
mod tests;

/// A rectangle, `x, y, width, height`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rect {
    /// The left edge.
    pub x: i32,
    /// The top edge.
    pub y: i32,
    /// The width; an empty rectangle has none.
    pub width: i32,
    /// The height; an empty rectangle has none.
    pub height: i32,
}

impl Rect {
    /// The rectangle from `(x0, y0)` to `(x1, y1)`, whichever corners they are.
    pub fn from_corners((x0, y0): (i32, i32), (x1, y1): (i32, i32)) -> Self {
        Self {
            x: x0.min(x1),
            y: y0.min(y1),
            width: (x1 - x0).abs(),
            height: (y1 - y0).abs(),
        }
    }

    /// Whether it covers nothing.
    pub fn is_empty(&self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    fn right(&self) -> i32 {
        self.x + self.width
    }

    fn bottom(&self) -> i32 {
        self.y + self.height
    }

    /// The part of it inside `other`.
    pub fn intersect(&self, other: &Rect) -> Rect {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        Rect {
            x,
            y,
            width: (self.right().min(other.right()) - x).max(0),
            height: (self.bottom().min(other.bottom()) - y).max(0),
        }
    }

    /// What is left of it outside `hole`: at most four rectangles (above, below, left,
    /// right of it).
    pub fn subtract(&self, hole: &Rect) -> Vec<Rect> {
        let cut = self.intersect(hole);
        if cut.is_empty() {
            return vec![*self];
        }
        let pieces = [
            Rect {
                height: cut.y - self.y,
                ..*self
            },
            Rect {
                y: cut.bottom(),
                height: self.bottom() - cut.bottom(),
                ..*self
            },
            Rect {
                y: cut.y,
                width: cut.x - self.x,
                height: cut.height,
                ..*self
            },
            Rect {
                x: cut.right(),
                y: cut.y,
                width: self.right() - cut.right(),
                height: cut.height,
            },
        ];
        pieces.into_iter().filter(|r| !r.is_empty()).collect()
    }
}

/// Paints `fills` in order, each replacing what is under it, inside `area`: the result as
/// rectangles that don't overlap, each with its fill's paint. A fill with a clear paint
/// still clears what is under it: the caller leaves those rectangles out.
pub fn paint<P: Copy>(area: Rect, fills: impl IntoIterator<Item = (Rect, P)>) -> Vec<(Rect, P)> {
    let mut painted: Vec<(Rect, P)> = Vec::new();
    for (rect, paint) in fills {
        let rect = rect.intersect(&area);
        if rect.is_empty() {
            continue;
        }
        painted = painted
            .into_iter()
            .flat_map(|(old, p)| old.subtract(&rect).into_iter().map(move |r| (r, p)))
            .collect();
        painted.push((rect, paint));
    }
    painted
}
