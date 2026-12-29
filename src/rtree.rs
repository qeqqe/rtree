//! R*-Tree implementation
#![allow(unused)]

#[derive(Clone, Copy)]
pub struct NodeId(pub usize);

pub struct RecordId(pub u64);

pub struct Rtree<const N: usize, const M: usize> {
    nodes: Vec<Node<N, M>>,
    root: NodeId,
    min_entries: usize,
}

/// entry `i` is the pair (rects[i], ptrs[i]).
///
/// level == 0 (leaf): rects[i] is the box of ONE record, ptrs[i] its `RecordId`
/// level  > 0:        rects[i] is the MBR of a whole child, ptrs[i] its `NodeId`
pub struct Node<const N: usize, const M: usize> {
    len: u16,
    level: u16,
    rects: [Rect<N>; M],
    ptrs: [u64; M],
}

impl<const N: usize, const M: usize> Node<N, M> {
    fn new(level: u16) -> Self {
        Self {
            len: 0,
            level,
            rects: [Rect::ZERO; M],
            ptrs: [0; M],
        }
    }

    /// node's own MBR, the parent stores this
    fn compute_mbr(&self) -> Option<Rect<N>> {
        self.rects[..self.len as usize]
            .iter()
            .copied()
            .reduce(|a, b| a.union(&b))
    }

    fn child(&self, slot: usize) -> NodeId {
        debug_assert!(self.level > 0 && slot < self.len as usize);
        NodeId(self.ptrs[slot] as usize)
    }

    /// false when node is full;
    /// helps indicate it's an overflow and then the torture begins
    fn push(&mut self, rect: Rect<N>, ptr: u64) -> bool {
        let i = self.len as usize;
        if i == M {
            return false;
        }
        self.rects[i] = rect;
        self.ptrs[i] = ptr;
        self.len += 1;
        true
    }

    fn remove(&mut self, slot: usize) {
        debug_assert!(slot < self.len as usize);
        let last = self.len as usize - 1;
        self.rects[slot] = self.rects[last];
        self.ptrs[slot] = self.ptrs[last];
        self.len -= 1;
    }

    /// [area enlargement, area]
    fn area_key(&self, slot: usize, new: &Rect<N>) -> [f64; 2] {
        let old = &self.rects[slot];
        let area = old.area();
        [old.union(new).area() - area, area]
    }

    /// how much more entry `slot` overlaps its siblings if it absorbs `new`
    fn overlap_enlargement(&self, slot: usize, new: &Rect<N>) -> f64 {
        let old = self.rects[slot];
        let grown = old.union(new);
        self.rects[..self.len as usize]
            .iter()
            .enumerate()
            .filter(|&(i, _)| i != slot)
            .map(|(_, sib)| grown.overlap(sib) - old.overlap(sib))
            .sum()
    }

    /// Used when the children are internal nodes.
    fn least_area_enlargement(&self, new: &Rect<N>) -> usize {
        argmin(self.len as usize, |i| self.area_key(i, new))
    }

    /// Used when the children are leaves.
    fn least_overlap_enlargement(&self, new: &Rect<N>) -> usize {
        argmin(self.len as usize, |i| {
            let [enlargement, area] = self.area_key(i, new);
            [self.overlap_enlargement(i, new), enlargement, area]
        })
    }
}

/// index with the lexicographically smallest key
fn argmin<const K: usize>(len: usize, key: impl Fn(usize) -> [f64; K]) -> usize {
    (0..len)
        .map(|i| (key(i), i))
        .min_by(|a, b| a.0.partial_cmp(&b.0).expect("NaN coordinate"))
        .expect("internal node has no entreis")
        .1
}

#[derive(Clone, Copy)]
pub struct Rect<const N: usize> {
    min: [f64; N],
    max: [f64; N],
}

/// one step of the descent: in `node`; we followed entry `slot`
pub struct Step {
    pub node: NodeId,
    pub slot: usize,
}

impl<const N: usize> Rect<N> {
    const ZERO: Self = Self {
        min: [0.0; N],
        max: [0.0; N],
    };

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
    pub fn new() -> Self {
        Self {
            nodes: vec![Node::new(0)],
            root: NodeId(0),
            min_entries: (M * 2 / 5).max(1),
        }
    }

    pub fn search(&self, query: &Rect<N>) -> Vec<RecordId> {
        let mut out = Vec::new();
        self.search_node(self.root, query, &mut out);
        out
    }

    fn search_node(&self, id: NodeId, query: &Rect<N>, out: &mut Vec<RecordId>) {
        let node = &self.nodes[id.0];
        for (slot, rect) in node.rects[..node.len as usize].iter().enumerate() {
            if !rect.intersects(query) {
                continue;
            }
            if node.level == 0 {
                out.push(RecordId(node.ptrs[slot]));
            } else {
                self.search_node(node.child(slot), query, out);
            }
        }
    }
    pub fn insert(&mut self, rect: Rect<N>, id: RecordId) {
        let (path, leaf) = self.choose_subtree(&rect, 0);

        if !self.nodes[leaf.0].push(rect, id.0) {
            todo!("overflow: forced reinsert or split");
        }

        for step in path.iter().rev() {
            let entry = &mut self.nodes[step.node.0].rects[step.slot];
            *entry = entry.union(&rect);
        }
    }

    /// Starting from root node we'll pick only ONE child per level till we're
    /// at the leaf level. these are the descision per node...
    ///
    /// Children are internal nodes:
    /// Pick the least area enlargement entry, i.e. the subtree who's area will
    /// be least affected by the new point. if any ties, pick entry with smaller
    /// area
    ///
    /// Children are leaf node:
    /// Pick the entry with least overlap enlargement, i.e. picking the leaf node
    /// who's MBR causes smallest increase in overlap area with it's sibling MBRs
    pub fn choose_subtree(&self, new: &Rect<N>, target_level: u16) -> (Vec<Step>, NodeId) {
        let mut cur = self.root;
        let mut breadcrumb: Vec<Step> = Vec::with_capacity(self.nodes[cur.0].level as usize); // stack to trace the path 
        // from root to leaf; `.last()` will give the leaf node for insertion

        while self.nodes[cur.0].level > target_level {
            let node = &self.nodes[cur.0];
            let slot = if node.level == 1 {
                node.least_overlap_enlargement(new)
            } else {
                node.least_area_enlargement(new)
            };
            breadcrumb.push(Step { node: cur, slot });
            cur = node.child(slot);
        }

        (breadcrumb, cur)
    }

    pub fn delete(&mut self, rect: Rect<N>, id: RecordId) -> bool {
        let mut path = Vec::with_capacity(self.nodes[self.root.0].level as usize);
        let Some((leaf, slot)) = self.find_leaf(self.root, &rect, id.0, &mut path) else {
            return false;
        };

        self.nodes[leaf.0].remove(slot);

        let mut cur = leaf;
        for step in path.iter().rev() {
            if (self.nodes[cur.0].len as usize) < self.min_entries {
                todo!("underflow, condense tree and reinsert");
            }
            let mbr = self.nodes[cur.0]
                .compute_mbr()
                .expect("non-empty node has an MBR");
            self.nodes[step.node.0].rects[step.slot] = mbr;
            cur = step.node;
        }

        true
    }

    fn find_leaf(
        &self,
        cur: NodeId,
        rect: &Rect<N>,
        target: u64,
        path: &mut Vec<Step>,
    ) -> Option<(NodeId, usize)> {
        let node = &self.nodes[cur.0];
        if node.level == 0 {
            for slot in 0..node.len as usize {
                let r = &node.rects[slot];
                if node.ptrs[slot] == target && r.min == rect.min && r.max == rect.max {
                    return Some((cur, slot));
                }
            }
            return None;
        }

        for slot in 0..node.len as usize {
            if !node.rects[slot].contains(rect) {
                continue;
            }
            path.push(Step { node: cur, slot });
            if let Some(found) = self.find_leaf(node.child(slot), rect, target, path) {
                return Some(found);
            }
            path.pop();
        }

        None
    }
}
