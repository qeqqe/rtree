#![allow(unused)]

type NodeId = usize;
type RecordId = u64;

pub struct Rtree<const N: usize, const M: usize> {
    nodes: Vec<Node<N, M>>,
    root: NodeId,
    min_entries: usize,
}

pub struct Node<const N: usize, const M: usize> {
    len: u16,
    is_leaf: bool,
    mbr: [Rect<N>; M],
    ptrs: [u64; M], // is_leaf ? RecordId : NodeId, conversion of usize <-> u64
                    // should take 0 instructions on x86-64 afaik
}

impl<const N: usize, const M: usize> Node<N, M> {
    fn mbrs(&self) -> &[Rect<N>] {
        &self.mbr[..self.len as usize]
    }

    fn compute_mbr(&self) -> Option<Rect<N>> {
        self.mbrs().iter().copied().reduce(|a, b| a.union(&b))
    }
}

#[derive(Clone, Copy)]
pub struct Rect<const N: usize> {
    min: [f64; N],
    max: [f64; N],
}

impl<const N: usize> Rect<N> {
    pub fn new_rect(min: [f64; N], max: [f64; N]) -> Self {
        Self { min, max }
    }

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

    pub fn intersects(&self, o: &Self) -> bool {
        (0..N).all(|i| self.min[i] <= o.max[i] && self.max[i] >= o.min[i])
    }

    pub fn union(&self, other: &Self) -> Self {
        Self {
            min: std::array::from_fn(|i| self.min[i].min(other.min[i])),
            max: std::array::from_fn(|i| self.max[i].max(other.max[i])),
        }
    }
}

impl<const N: usize, const M: usize> Rtree<N, M> {
    pub fn search(&self, query: &Rect<N>) -> Vec<RecordId> {
        let mut out = Vec::new();
        self.search_node(self.root, query, &mut out);
        out
    }

    fn search_node(&self, id: NodeId, query: &Rect<N>, out: &mut Vec<RecordId>) {
        let node = &self.nodes[id];
        for (mbr, &ptr) in node.mbrs().iter().zip(&node.ptrs) {
            if !mbr.intersects(query) {
                continue;
            }
            if node.is_leaf {
                out.push(ptr);
            } else {
                self.search_node(ptr as NodeId, query, out);
            }
        }
    }

    pub fn insert(&self, point: &Rect<N>) {}
}
