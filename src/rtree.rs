#![allow(unused)]

struct Rect<const N: usize> {
    min: [f64; N],
    max: [f64; N],
}

impl<const N: usize> Rect<N> {
    pub fn point(p: [f64; N]) -> Self {
        Self { min: p, max: p }
    }

    pub fn contains(&self, other: &Self) -> bool {
        (0..N).all(|idx| self.min[idx] <= other.min[idx] && self.max[idx] >= other.max[idx])
    }

    pub fn area(&self) -> f64 {
        (0..N).map(|i| self.max[i] - self.min[i]).product()
    }

    pub fn margin(&self) -> f64 {
        (0..N).map(|i| self.max[i] - self.min[i]).sum()
    }

    pub fn overlap(&self, o: &Self) -> f64 {
        (0..N)
            .map(|i| (self.max[i].min(o.max[i]) - self.min[i].max(o.min[i])).max(0.0))
            .product()
    }
}
