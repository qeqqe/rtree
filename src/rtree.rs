#![allow(unused)]

type NodeId = usize;
type RecordId = u64;

pub struct Rtree<const N: usize> {
    nodes: Vec<Node<N>>,
    root: NodeId,
    max_entry: usize,
    min_entry: usize,
}

enum Node<const N: usize> {
    Internal(Vec<Entry<N, NodeId>>),
    Leaf(Vec<Entry<N, RecordId>>),
}

impl<const N: usize> Node<N> {
    fn compute_mbr(&self) -> Option<Rect<N>> {
        match self {
            Node::Leaf(e) => mbr_of(e),
            Node::Internal(e) => mbr_of(e),
        }
    }
}

fn mbr_of<const N: usize, P>(entries: &[Entry<N, P>]) -> Option<Rect<N>> {
    entries.iter().map(|e| e.mbr).reduce(|a, b| a.union(&b))
}

pub struct Entry<const N: usize, P> {
    mbr: Rect<N>,
    ptr: P,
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

impl<const N: usize> Rtree<N> {
    pub fn search(&self, query: &Rect<N>) -> Vec<RecordId> {
        let mut out = Vec::new();
        self.search_node(self.root, query, &mut out);
        out
    }

    fn search_node(&self, id: NodeId, query: &Rect<N>, out: &mut Vec<RecordId>) {
        match &self.nodes[id] {
            Node::Leaf(entries) => out.extend(
                entries
                    .iter()
                    .filter(|e| e.mbr.intersects(query))
                    .map(|e| e.ptr),
            ),
            Node::Internal(entries) => {
                for e in entries.iter().filter(|e| e.mbr.intersects(query)) {
                    self.search_node(e.ptr, query, out);
                }
            }
        }
    }
}
