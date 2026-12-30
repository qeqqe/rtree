//! R*-Tree implementation
#![allow(unused)]

#[derive(Clone, Copy)]
pub struct NodeId(pub usize);

pub struct RecordId(pub u64);

pub struct Rtree<const N: usize, const M: usize> {
    nodes: Vec<Node<N, M>>,
    free_nodes: Vec<NodeId>,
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

    fn take_with(&mut self, rect: Rect<N>, ptr: u64) -> Vec<(Rect<N>, u64)> {
        let len = self.len as usize;
        let mut entries = Vec::with_capacity(len + 1);
        for i in 0..len {
            entries.push((self.rects[i], self.ptrs[i]));
        }
        entries.push((rect, ptr));
        self.len = 0;
        entries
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
        debug_assert!((0..N).all(|i| min[i] <= max[i]), "invalid rect: min > max");
        Self { min, max }
    }

    pub fn point(p: [f64; N]) -> Self {
        debug_assert!((0..N).all(|i| !p[i].is_nan()), "NaN coordinate");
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

impl<const N: usize, const M: usize> Default for Rtree<N, M> {
    fn default() -> Self {
        const {
            assert!(N >= 1, "dimension N must be at least 1");
            assert!(M >= 2, "node capacity M must be at least 2");
        }
        Self {
            nodes: vec![Node::new(0)],
            free_nodes: Vec::new(),
            root: NodeId(0),
            min_entries: (M * 2 / 5).max(1),
        }
    }
}

impl<const N: usize, const M: usize> Rtree<N, M> {
    pub fn new() -> Self {
        Self::default()
    }

    fn alloc_node(&mut self, level: u16) -> NodeId {
        if let Some(id) = self.free_nodes.pop() {
            self.nodes[id.0] = Node::new(level);
            id
        } else {
            let id = NodeId(self.nodes.len());
            self.nodes.push(Node::new(level));
            id
        }
    }

    fn free_node(&mut self, id: NodeId) {
        self.nodes[id.0].len = 0;
        self.free_nodes.push(id);
    }

    fn tighten_ancestors(&mut self, mut cur: NodeId, path: &[Step]) {
        for step in path.iter().rev() {
            let mbr = self.nodes[cur.0]
                .compute_mbr()
                .expect("non-empty node has an MBR");
            self.nodes[step.node.0].rects[step.slot] = mbr;
            cur = step.node;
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
        let mut reinserted = vec![false; self.nodes[self.root.0].level as usize + 1];
        self.insert_entry(rect, id.0, 0, &mut reinserted);
    }

    fn insert_entry(
        &mut self,
        rect: Rect<N>,
        ptr: u64,
        target_level: u16,
        reinserted: &mut Vec<bool>,
    ) {
        let (mut path, target) = self.choose_subtree(&rect, target_level);

        if self.nodes[target.0].push(rect, ptr) {
            for step in path.iter().rev() {
                let entry = &mut self.nodes[step.node.0].rects[step.slot];
                *entry = entry.union(&rect);
            }
            return;
        }

        self.handle_overflow(target, rect, ptr, &mut path, reinserted);
    }

    fn handle_overflow(
        &mut self,
        mut node_id: NodeId,
        mut rect: Rect<N>,
        mut ptr: u64,
        path: &mut Vec<Step>,
        reinserted: &mut Vec<bool>,
    ) {
        loop {
            let level = self.nodes[node_id.0].level;
            let lvl_idx = level as usize;
            if lvl_idx >= reinserted.len() {
                reinserted.resize(lvl_idx + 1, false);
            }

            if node_id.0 != self.root.0 && !reinserted[lvl_idx] {
                reinserted[lvl_idx] = true;
                self.reinsert(node_id, rect, ptr, path, reinserted);
                return;
            }

            let (mbr1, sibling_id, mbr2) = self.split_node(node_id, rect, ptr);

            let Some(parent_step) = path.pop() else {
                let new_root = self.alloc_node(level + 1);
                self.nodes[new_root.0].push(mbr1, node_id.0 as u64);
                self.nodes[new_root.0].push(mbr2, sibling_id.0 as u64);
                self.root = new_root;
                return;
            };

            self.nodes[parent_step.node.0].rects[parent_step.slot] = mbr1;
            if self.nodes[parent_step.node.0].push(mbr2, sibling_id.0 as u64) {
                self.tighten_ancestors(parent_step.node, path);
                return;
            }

            node_id = parent_step.node;
            rect = mbr2;
            ptr = sibling_id.0 as u64;
        }
    }

    fn reinsert(
        &mut self,
        node_id: NodeId,
        rect: Rect<N>,
        ptr: u64,
        path: &[Step],
        reinserted: &mut Vec<bool>,
    ) {
        let level = self.nodes[node_id.0].level;
        let mut entries = self.nodes[node_id.0].take_with(rect, ptr);

        let mbr = entries
            .iter()
            .map(|(r, _)| *r)
            .reduce(|a, b| a.union(&b))
            .expect("overflowing node has M + 1 entries");
        let center: [f64; N] = std::array::from_fn(|i| 0.5 * mbr.min[i] + 0.5 * mbr.max[i]);

        entries.sort_by(|(a, _), (b, _)| {
            let da = center_dist_sq(a, &center);
            let db = center_dist_sq(b, &center);
            db.partial_cmp(&da).expect("NaN coordinate")
        });

        let p = (M * 3 / 10).max(1).min(M + 1 - self.min_entries);
        for &(r, p_val) in &entries[p..] {
            self.nodes[node_id.0].push(r, p_val);
        }

        // Adjust ancestor MBRs before reinserting so choose_subtree sees the shrunk node.
        self.tighten_ancestors(node_id, path);

        // Close reinsert: insert the closest of the removed entries first.
        for &(r, p_val) in entries[..p].iter().rev() {
            self.insert_entry(r, p_val, level, reinserted);
        }
    }

    fn split_node(
        &mut self,
        node_id: NodeId,
        rect: Rect<N>,
        ptr: u64,
    ) -> (Rect<N>, NodeId, Rect<N>) {
        let level = self.nodes[node_id.0].level;
        let entries = self.nodes[node_id.0].take_with(rect, ptr);
        let min = self.min_entries;

        let mut chosen: Option<(f64, usize, bool, usize, Rect<N>, Rect<N>)> = None;
        for axis in 0..N {
            let (margin_sum, by_upper, k, bb1, bb2) = best_axis_split(&entries, axis, min);
            if chosen.is_none_or(|(bm, ..)| {
                margin_sum.partial_cmp(&bm).expect("NaN coordinate") == std::cmp::Ordering::Less
            }) {
                chosen = Some((margin_sum, axis, by_upper, k, bb1, bb2));
            }
        }

        let (_, axis, by_upper, k, mbr1, mbr2) = chosen.expect("dimension N >= 1");
        let order = sorted_indices(&entries, axis, by_upper);

        let sibling_id = self.alloc_node(level);
        for &idx in &order[..k] {
            let (r, p) = entries[idx];
            self.nodes[node_id.0].push(r, p);
        }
        for &idx in &order[k..] {
            let (r, p) = entries[idx];
            self.nodes[sibling_id.0].push(r, p);
        }

        (mbr1, sibling_id, mbr2)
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
        self.condense_tree(leaf, &path);

        while self.nodes[self.root.0].level > 0 && self.nodes[self.root.0].len == 1 {
            let old_root = self.root;
            self.root = self.nodes[old_root.0].child(0);
            self.free_node(old_root);
        }
        if self.nodes[self.root.0].level > 0 && self.nodes[self.root.0].len == 0 {
            self.nodes[self.root.0].level = 0;
        }

        true
    }

    fn condense_tree(&mut self, mut cur: NodeId, path: &[Step]) {
        let mut eliminated: Vec<(u16, Rect<N>, u64)> = Vec::new();

        for step in path.iter().rev() {
            if (self.nodes[cur.0].len as usize) < self.min_entries {
                let level = self.nodes[cur.0].level;
                let len = self.nodes[cur.0].len as usize;
                for i in 0..len {
                    eliminated.push((level, self.nodes[cur.0].rects[i], self.nodes[cur.0].ptrs[i]));
                }
                self.nodes[step.node.0].remove(step.slot);
                self.free_node(cur);
            } else {
                let mbr = self.nodes[cur.0]
                    .compute_mbr()
                    .expect("non-empty node has an MBR");
                self.nodes[step.node.0].rects[step.slot] = mbr;
            }
            cur = step.node;
        }

        for &(level, rect, ptr) in eliminated.iter().rev() {
            let mut reinserted = vec![false; self.nodes[self.root.0].level as usize + 1];
            self.insert_entry(rect, ptr, level, &mut reinserted);
        }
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

fn center_dist_sq<const N: usize>(r: &Rect<N>, center: &[f64; N]) -> f64 {
    (0..N)
        .map(|i| {
            let d = (0.5 * r.min[i] + 0.5 * r.max[i]) - center[i];
            d * d
        })
        .sum()
}

fn best_axis_split<const N: usize>(
    entries: &[(Rect<N>, u64)],
    axis: usize,
    min: usize,
) -> (f64, bool, usize, Rect<N>, Rect<N>) {
    let total = entries.len();
    let mut margin_sum = 0.0;
    let mut best: Option<([f64; 2], bool, usize, Rect<N>, Rect<N>)> = None;

    for by_upper in [false, true] {
        let order = sorted_indices(entries, axis, by_upper);
        let (prefixes, suffixes) = prefix_suffix_mbrs(entries, &order);
        for k in min..=(total - min) {
            let bb1 = prefixes[k - 1];
            let bb2 = suffixes[k];
            margin_sum += bb1.margin() + bb2.margin();
            let key = [bb1.overlap(&bb2), bb1.area() + bb2.area()];
            if best.is_none_or(|(bk, ..)| {
                key.partial_cmp(&bk).expect("NaN coordinate") == std::cmp::Ordering::Less
            }) {
                best = Some((key, by_upper, k, bb1, bb2));
            }
        }
    }

    let (_, by_upper, k, bb1, bb2) = best.expect("valid split distribution exists");
    (margin_sum, by_upper, k, bb1, bb2)
}

fn sorted_indices<const N: usize>(
    entries: &[(Rect<N>, u64)],
    axis: usize,
    by_upper: bool,
) -> Vec<usize> {
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by(|&ia, &ib| {
        let a = &entries[ia].0;
        let b = &entries[ib].0;
        let ka = if by_upper {
            [a.max[axis], a.min[axis]]
        } else {
            [a.min[axis], a.max[axis]]
        };
        let kb = if by_upper {
            [b.max[axis], b.min[axis]]
        } else {
            [b.min[axis], b.max[axis]]
        };
        ka.partial_cmp(&kb).expect("NaN coordinate")
    });
    order
}

fn prefix_suffix_mbrs<const N: usize>(
    entries: &[(Rect<N>, u64)],
    order: &[usize],
) -> (Vec<Rect<N>>, Vec<Rect<N>>) {
    let n = order.len();
    let mut prefixes = Vec::with_capacity(n);
    let mut acc = entries[order[0]].0;
    prefixes.push(acc);
    for &idx in &order[1..] {
        acc = acc.union(&entries[idx].0);
        prefixes.push(acc);
    }

    let mut suffixes = vec![Rect::ZERO; n];
    let mut acc = entries[order[n - 1]].0;
    suffixes[n - 1] = acc;
    for i in (0..n - 1).rev() {
        acc = acc.union(&entries[order[i]].0);
        suffixes[i] = acc;
    }

    (prefixes, suffixes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(recs: Vec<RecordId>) -> Vec<u64> {
        let mut out: Vec<u64> = recs.into_iter().map(|r| r.0).collect();
        out.sort_unstable();
        out
    }

    fn check_tree<const N: usize, const M: usize>(
        tree: &Rtree<N, M>,
        id: NodeId,
    ) -> Option<Rect<N>> {
        let node = &tree.nodes[id.0];
        let len = node.len as usize;
        assert!(len <= M);

        if id.0 == tree.root.0 {
            if node.level > 0 {
                assert!(len >= 2);
            }
        } else {
            assert!(len >= tree.min_entries);
        }

        if node.level > 0 {
            for i in 0..len {
                let child = node.child(i);
                assert_eq!(tree.nodes[child.0].level, node.level - 1);
                let mbr = check_tree(tree, child).unwrap();
                assert_eq!(node.rects[i].min, mbr.min);
                assert_eq!(node.rects[i].max, mbr.max);
            }
        }

        node.compute_mbr()
    }

    #[test]
    fn insert_and_search() {
        let mut tree = Rtree::<2, 4>::new();
        tree.insert(Rect::new_rect([0.0, 0.0], [2.0, 2.0]), RecordId(1));
        tree.insert(Rect::point([5.0, 5.0]), RecordId(2));
        tree.insert(Rect::new_rect([10.0, 10.0], [12.0, 12.0]), RecordId(3));

        assert_eq!(
            ids(tree.search(&Rect::new_rect([1.0, 1.0], [5.0, 5.0]))),
            vec![1, 2]
        );
        assert_eq!(ids(tree.search(&Rect::point([5.0, 5.0]))), vec![2]);
        assert!(
            tree.search(&Rect::new_rect([20.0, 20.0], [25.0, 25.0]))
                .is_empty()
        );
    }

    #[test]
    fn overflow_splits() {
        let mut tree = Rtree::<2, 10>::new();
        let mut items = Vec::new();
        for i in 0..160u64 {
            let x = ((i * 37) % 80) as f64;
            let y = ((i * 23) % 80) as f64;
            let r = Rect::new_rect([x, y], [x + (i % 5 + 1) as f64, y + (i % 4 + 1) as f64]);
            tree.insert(r, RecordId(i));
            items.push((r, i));
        }

        assert!(tree.nodes[tree.root.0].level >= 2);
        check_tree(&tree, tree.root);

        for q in [
            Rect::new_rect([-5.0, -5.0], [100.0, 100.0]),
            Rect::new_rect([10.0, 20.0], [35.0, 45.0]),
            Rect::point([40.0, 40.0]),
        ] {
            let mut want: Vec<u64> = items
                .iter()
                .filter(|(r, _)| r.intersects(&q))
                .map(|&(_, id)| id)
                .collect();
            want.sort_unstable();
            assert_eq!(ids(tree.search(&q)), want);
        }
    }

    #[test]
    fn delete_same_rect() {
        let mut tree = Rtree::<2, 4>::new();
        let p = Rect::point([3.0, 3.0]);
        for i in 0..12u64 {
            tree.insert(p, RecordId(i));
        }

        assert!(!tree.delete(p, RecordId(99)));
        for i in 0..12u64 {
            assert!(tree.delete(p, RecordId(i)));
            assert!(!tree.delete(p, RecordId(i)));
            let expected: Vec<u64> = (i + 1..12).collect();
            assert_eq!(ids(tree.search(&p)), expected);
            check_tree(&tree, tree.root);
        }
    }

    #[test]
    fn delete_to_empty() {
        let mut tree = Rtree::<2, 5>::new();
        let mut items = Vec::new();
        for i in 0..90u64 {
            let x = ((i * 29) % 61) as f64;
            let y = ((i * 43) % 59) as f64;
            let r = Rect::new_rect([x, y], [x + 2.0, y + 2.0]);
            tree.insert(r, RecordId(i));
            items.push((r, i));
        }
        assert!(tree.nodes[tree.root.0].level >= 2);

        items.sort_by_key(|&(_, id)| (id * 73) % 97);
        for (i, &(r, id)) in items.iter().enumerate() {
            assert!(tree.delete(r, RecordId(id)));
            if i.is_multiple_of(9) {
                check_tree(&tree, tree.root);
            }
        }

        assert_eq!(tree.nodes[tree.root.0].level, 0);
        assert_eq!(tree.nodes[tree.root.0].len, 0);
        assert_eq!(tree.free_nodes.len() + 1, tree.nodes.len());

        // mmake sure freed slots can be reused
        tree.insert(Rect::point([1.0, 1.0]), RecordId(500));
        assert_eq!(ids(tree.search(&Rect::point([1.0, 1.0]))), vec![500]);
    }

    #[test]
    fn small_capacity_churn() {
        let mut tree = Rtree::<2, 2>::new();
        let mut live = Vec::new();
        for i in 0..60u64 {
            let x = ((i * 11) % 17) as f64;
            let y = ((i * 7) % 13) as f64;
            let r = Rect::new_rect([x, y], [x + 2.0, y + 2.0]);
            tree.insert(r, RecordId(i));
            live.push((r, i));
            if i.is_multiple_of(3) {
                let (dr, did) = live.remove(0);
                assert!(tree.delete(dr, RecordId(did)));
            }
            check_tree(&tree, tree.root);
        }

        let all = Rect::new_rect([-1.0, -1.0], [30.0, 30.0]);
        let mut want: Vec<u64> = live.iter().map(|&(_, id)| id).collect();
        want.sort_unstable();
        assert_eq!(ids(tree.search(&all)), want);
    }
}
