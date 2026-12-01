// =============================================================================
//  CODE BY CLAUDE
//  Vibe-coded UI, isolated from the rest of the app and replaceable.
// =============================================================================

use eframe::egui::{Align2, Pos2, Rect, Vec2, pos2, vec2};

use crate::model::{Arrow, BlockType, Diagram};

const NODE_GAP: f32 = 48.0;
const DUMMY_GAP: f32 = 22.0;
const RANK_GAP: f32 = 56.0;
const TRACK_SPACING: f32 = 14.0;
const TRACK_CLEARANCE: f32 = 10.0;
const LANE_SPACING: f32 = 20.0;
const SIDE_STUB: f32 = 12.0;
const SIDE_OFFSET: f32 = 28.0;
const OBSTACLE_MARGIN: f32 = 8.0;
const ORDER_SWEEPS: usize = 10;
const POSITION_SWEEPS: usize = 8;
const STRAIGHTEN_PASSES: usize = 3;
const DUMMY_WEIGHT: f32 = 2.0;
const BOUNDS_MARGIN: f32 = 24.0;
const SAME_X_TOLERANCE: f32 = 0.5;
const HORIZONTAL_TOLERANCE: f32 = 0.01;
const LABEL_GAP: f32 = 6.0;
const LABEL_RAISE: f32 = 3.0;
const LABEL_DROP: f32 = 4.0;

#[derive(Debug, Clone)]
pub(crate) struct Layout {
    pub nodes: Vec<Rect>,
    pub edges: Vec<EdgeRoute>,
    pub bounds: Rect,
}

#[derive(Debug, Clone)]
pub(crate) struct EdgeRoute {
    pub points: Vec<Pos2>,
    pub bbox: Rect,
    pub label_anchor: Pos2,
    pub label_align: Align2,
}

impl Layout {
    fn empty() -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            bounds: Rect::from_min_size(Pos2::ZERO, Vec2::splat(1.0)),
        }
    }
}

pub(crate) fn compute(diagram: &Diagram, sizes: &[Vec2]) -> Layout {
    let n = diagram.blocks.len();
    assert_eq!(sizes.len(), n, "one size per block is expected");
    if n == 0 {
        return Layout::empty();
    }

    let ranking = Ranking::new(diagram);
    let graph = LayeredGraph::new(diagram, &ranking, sizes);

    let mut ports = initial_ports(diagram, &ranking, &graph);
    let x = assign_x(&graph, &edge_offsets(diagram, &graph, &ports));
    let lanes = assign_lanes(diagram, &ranking, &graph, &x);
    unfold_doubling_back_ports(diagram, &ranking, &graph, &x, &mut ports);
    assign_back_edge_ports(diagram, &ranking, &lanes, &mut ports);

    let mut router = Router { graph: &graph, x: &x, requests: TrackRequests::new(ranking.n_ranks + 1) };
    let routes: Vec<Vec<(f32, YRef)>> = diagram
        .arrows
        .iter()
        .enumerate()
        .map(|(e, arrow)| router.route(e, arrow, ports[e], lanes[e]))
        .collect();
    let vertical = Vertical::new(&graph.rank[..n], ranking.n_ranks, sizes, router.requests.assign());

    let nodes: Vec<Rect> = (0..n)
        .map(|v| Rect::from_center_size(pos2(x[v], vertical.center_y(v)), sizes[v]))
        .collect();
    let edges: Vec<EdgeRoute> = routes
        .into_iter()
        .map(|route| {
            let mut points: Vec<Pos2> =
                route.into_iter().map(|(px, py)| pos2(px, vertical.resolve(py))).collect();
            points.dedup();
            finish_route(points)
        })
        .collect();

    let bounds = nodes
        .iter()
        .chain(edges.iter().map(|e| &e.bbox))
        .fold(nodes[0], |bounds, r| bounds.union(*r));

    Layout { nodes, edges, bounds: bounds.expand(BOUNDS_MARGIN) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

impl Side {
    fn sign(self) -> f32 {
        match self {
            Side::Left => -1.0,
            Side::Right => 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Port {
    Bottom,
    Side(Side),
}

impl Port {
    fn sign(self) -> f32 {
        match self {
            Port::Bottom => 0.0,
            Port::Side(side) => side.sign(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Visit {
    New,
    InProgress,
    Done,
}

struct Ranking {
    out_edges: Vec<Vec<usize>>,
    is_back: Vec<bool>,
    visit_order: Vec<usize>,
    rank: Vec<usize>,
    n_ranks: usize,
}

impl Ranking {
    fn new(diagram: &Diagram) -> Self {
        let n = diagram.blocks.len();
        let mut out_edges: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut in_degree = vec![0usize; n];
        for (e, a) in diagram.arrows.iter().enumerate() {
            out_edges[a.source].push(e);
            in_degree[a.target] += 1;
        }
        let (is_back, visit_order) = find_back_edges(&diagram.arrows, &out_edges, &in_degree);
        let rank = assign_ranks(&diagram.arrows, &out_edges, &is_back);
        let n_ranks = rank.iter().max().map_or(1, |r| r + 1);
        Self { out_edges, is_back, visit_order, rank, n_ranks }
    }

    fn forward_out(&self, v: usize) -> impl Iterator<Item = usize> + '_ {
        self.out_edges[v].iter().copied().filter(|&e| !self.is_back[e])
    }
}

fn find_back_edges(
    arrows: &[Arrow],
    out_edges: &[Vec<usize>],
    in_degree: &[usize],
) -> (Vec<bool>, Vec<usize>) {
    let n = out_edges.len();
    let mut state = vec![Visit::New; n];
    let mut is_back = vec![false; arrows.len()];
    let mut order = vec![0usize; n];
    let mut counter = 0;
    let mut stack: Vec<(usize, usize)> = Vec::new();

    let roots = (0..n).filter(|&v| in_degree[v] == 0).chain(0..n);
    for root in roots {
        if state[root] != Visit::New {
            continue;
        }
        state[root] = Visit::InProgress;
        order[root] = counter;
        counter += 1;
        stack.push((root, 0));
        while let Some((v, next_edge)) = stack.last_mut() {
            let v = *v;
            let Some(&e) = out_edges[v].get(*next_edge) else {
                state[v] = Visit::Done;
                stack.pop();
                continue;
            };
            *next_edge += 1;
            let w = arrows[e].target;
            match state[w] {
                Visit::New => {
                    state[w] = Visit::InProgress;
                    order[w] = counter;
                    counter += 1;
                    stack.push((w, 0));
                }
                Visit::InProgress => is_back[e] = true,
                Visit::Done => {}
            }
        }
    }
    (is_back, order)
}

fn assign_ranks(arrows: &[Arrow], out_edges: &[Vec<usize>], is_back: &[bool]) -> Vec<usize> {
    let n = out_edges.len();
    let mut pending_preds = vec![0usize; n];
    let mut has_pred = vec![false; n];
    for (e, a) in arrows.iter().enumerate() {
        if !is_back[e] {
            pending_preds[a.target] += 1;
            has_pred[a.target] = true;
        }
    }
    let forward_targets =
        |v: usize| out_edges[v].iter().filter(|&&e| !is_back[e]).map(|&e| arrows[e].target);

    let mut topo: Vec<usize> = (0..n).filter(|&v| pending_preds[v] == 0).collect();
    let mut rank = vec![0usize; n];
    let mut head = 0;
    while let Some(&v) = topo.get(head) {
        head += 1;
        for w in forward_targets(v) {
            rank[w] = rank[w].max(rank[v] + 1);
            pending_preds[w] -= 1;
            if pending_preds[w] == 0 {
                topo.push(w);
            }
        }
    }
    debug_assert_eq!(topo.len(), n, "the graph without back edges must be acyclic");

    for &v in topo.iter().rev() {
        if has_pred[v] {
            continue;
        }
        if let Some(r) = forward_targets(v).map(|w| rank[w]).min() {
            rank[v] = r - 1;
        }
    }
    rank
}

#[derive(Debug, Clone, Copy)]
struct Link {
    to: usize,
    edge: Option<usize>,
}

struct LayeredGraph {
    n_real: usize,
    rank: Vec<usize>,
    half_w: Vec<f32>,
    up: Vec<Vec<Link>>,
    down: Vec<Vec<Link>>,
    chains: Vec<Vec<usize>>,
    layers: Vec<Vec<usize>>,
    pos: Vec<usize>,
}

impl LayeredGraph {
    fn new(diagram: &Diagram, ranking: &Ranking, sizes: &[Vec2]) -> Self {
        let n = diagram.blocks.len();
        let mut graph = Self {
            n_real: n,
            rank: ranking.rank.clone(),
            half_w: sizes.iter().map(|s| s.x / 2.0).collect(),
            up: vec![Vec::new(); n],
            down: vec![Vec::new(); n],
            chains: vec![Vec::new(); diagram.arrows.len()],
            layers: Vec::new(),
            pos: Vec::new(),
        };
        let mut order_key: Vec<f32> = ranking.visit_order.iter().map(|&o| o as f32).collect();

        for (e, a) in diagram.arrows.iter().enumerate() {
            if ranking.is_back[e] {
                continue;
            }
            let (s, t) = (a.source, a.target);
            let mut chain = Vec::with_capacity(ranking.rank[t] - ranking.rank[s] + 1);
            chain.push(s);
            for r in ranking.rank[s] + 1..ranking.rank[t] {
                chain.push(graph.add_dummy(r));
                order_key.push(ranking.visit_order[s] as f32 + 0.5);
            }
            chain.push(t);
            for (i, hop) in chain.windows(2).enumerate() {
                graph.link(hop[0], hop[1], (i == 0).then_some(e));
            }
            graph.chains[e] = chain;
        }

        let mut by_key: Vec<usize> = (0..graph.len()).collect();
        by_key.sort_by(|&a, &b| order_key[a].total_cmp(&order_key[b]));
        graph.layers = vec![Vec::new(); ranking.n_ranks];
        for v in by_key {
            graph.layers[graph.rank[v]].push(v);
        }
        graph.pos = vec![0; graph.len()];
        graph.order_layers();
        graph
    }

    fn len(&self) -> usize {
        self.rank.len()
    }

    fn is_real(&self, v: usize) -> bool {
        v < self.n_real
    }

    fn first_hop(&self, e: usize) -> usize {
        self.chains[e][1]
    }

    fn add_dummy(&mut self, rank: usize) -> usize {
        self.rank.push(rank);
        self.half_w.push(0.0);
        self.down.push(Vec::new());
        self.up.push(Vec::new());
        self.rank.len() - 1
    }

    fn link(&mut self, from: usize, to: usize, edge: Option<usize>) {
        self.down[from].push(Link { to, edge });
        self.up[to].push(Link { to: from, edge });
    }

    fn separation(&self, a: usize, b: usize) -> f32 {
        let gap = if self.is_real(a) && self.is_real(b) { NODE_GAP } else { DUMMY_GAP };
        self.half_w[a] + self.half_w[b] + gap
    }

    fn obstacle_extents<'a>(
        &'a self,
        x: &'a [f32],
        vertices: impl Iterator<Item = &'a usize> + 'a,
    ) -> impl Iterator<Item = (f32, f32)> + 'a {
        vertices.copied().filter(|&v| self.is_real(v)).map(move |v| {
            (x[v] - self.half_w[v] - OBSTACLE_MARGIN, x[v] + self.half_w[v] + OBSTACLE_MARGIN)
        })
    }

    fn side_is_clear(&self, x: &[f32], v: usize, from: f32, to: f32) -> bool {
        let (lo, hi) = (from.min(to), from.max(to));
        let layer = &self.layers[self.rank[v]];
        let pos = self.pos[v];
        if to >= from {
            self.obstacle_extents(x, layer[pos + 1..].iter())
                .take_while(|&(left, _)| left <= hi)
                .all(|(_, right)| right < lo)
        } else {
            self.obstacle_extents(x, layer[..pos].iter().rev())
                .take_while(|&(_, right)| right >= lo)
                .all(|(left, _)| left > hi)
        }
    }

    fn order_layers(&mut self) {
        self.update_positions();
        let mut best_crossings = self.count_crossings();
        if best_crossings == 0 || self.layers.len() < 2 {
            return;
        }
        let mut best = self.layers.clone();
        for _ in 0..ORDER_SWEEPS {
            for layer in self.layers.iter_mut().skip(1) {
                reorder(layer, &mut self.pos, &self.up);
            }
            for layer in self.layers.iter_mut().rev().skip(1) {
                reorder(layer, &mut self.pos, &self.down);
            }
            let crossings = self.count_crossings();
            if crossings < best_crossings {
                best_crossings = crossings;
                best.clone_from(&self.layers);
                if crossings == 0 {
                    break;
                }
            }
        }
        self.layers = best;
        self.update_positions();
    }

    fn update_positions(&mut self) {
        for layer in &self.layers {
            for (i, &v) in layer.iter().enumerate() {
                self.pos[v] = i;
            }
        }
    }

    fn count_crossings(&self) -> u64 {
        let mut total = 0u64;
        let mut pairs: Vec<(usize, usize)> = Vec::new();
        let mut seen_targets = FenwickTree::default();
        for (upper, lower) in self.layers.iter().zip(self.layers.iter().skip(1)) {
            pairs.clear();
            for &u in upper {
                pairs.extend(self.down[u].iter().map(|l| (self.pos[u], self.pos[l.to])));
            }
            pairs.sort_unstable();
            seen_targets.reset(lower.len());
            for (seen, &(_, target)) in pairs.iter().enumerate() {
                total += seen as u64 - seen_targets.count_up_to(target);
                seen_targets.insert(target);
            }
        }
        total
    }
}

fn reorder(layer: &mut [usize], pos: &mut [usize], neighbors: &[Vec<Link>]) {
    let mut keyed: Vec<(f32, usize)> = layer
        .iter()
        .map(|&v| {
            let ns = &neighbors[v];
            let key = if ns.is_empty() {
                pos[v] as f32
            } else {
                ns.iter().map(|l| pos[l.to] as f32).sum::<f32>() / ns.len() as f32
            };
            (key, v)
        })
        .collect();
    keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (i, (_, v)) in keyed.into_iter().enumerate() {
        layer[i] = v;
        pos[v] = i;
    }
}

#[derive(Default)]
struct FenwickTree(Vec<u32>);

impl FenwickTree {
    fn reset(&mut self, len: usize) {
        self.0.clear();
        self.0.resize(len + 1, 0);
    }

    fn count_up_to(&self, index: usize) -> u64 {
        let mut count = 0u64;
        let mut i = index + 1;
        while i > 0 {
            count += u64::from(self.0[i]);
            i -= i.isolate_lowest_one();
        }
        count
    }

    fn insert(&mut self, index: usize) {
        let mut i = index + 1;
        while i < self.0.len() {
            self.0[i] += 1;
            i += i.isolate_lowest_one();
        }
    }
}

fn initial_ports(diagram: &Diagram, ranking: &Ranking, graph: &LayeredGraph) -> Vec<Port> {
    let mut ports = vec![Port::Bottom; diagram.arrows.len()];
    for (s, block) in diagram.blocks.iter().enumerate() {
        if block.block_type != BlockType::Diamond {
            continue;
        }
        let mut forward: Vec<usize> = ranking.forward_out(s).collect();
        forward.sort_by_key(|&e| (graph.pos[graph.first_hop(e)], e));
        if let [leftmost, .., rightmost] = forward[..] {
            ports[leftmost] = Port::Side(Side::Left);
            ports[rightmost] = Port::Side(Side::Right);
        }
    }
    ports
}

fn edge_offsets(diagram: &Diagram, graph: &LayeredGraph, ports: &[Port]) -> Vec<f32> {
    diagram
        .arrows
        .iter()
        .zip(ports)
        .map(|(a, port)| port.sign() * (graph.half_w[a.source] + SIDE_OFFSET))
        .collect()
}

fn unfold_doubling_back_ports(
    diagram: &Diagram,
    ranking: &Ranking,
    graph: &LayeredGraph,
    x: &[f32],
    ports: &mut [Port],
) {
    for (s, block) in diagram.blocks.iter().enumerate() {
        if block.block_type != BlockType::Diamond
            || ranking.forward_out(s).any(|e| ports[e] == Port::Bottom)
        {
            continue;
        }
        let doubles_back = |e: usize| match ports[e] {
            Port::Bottom => false,
            Port::Side(side) => {
                let dir = side.sign();
                (x[graph.first_hop(e)] - (x[s] + dir * graph.half_w[s])) * dir < 0.0
            }
        };
        let culprit = ranking.forward_out(s).find(|&e| doubles_back(e));
        if let Some(e) = culprit {
            ports[e] = Port::Bottom;
        }
    }
}

fn assign_back_edge_ports(
    diagram: &Diagram,
    ranking: &Ranking,
    lanes: &[Option<Lane>],
    ports: &mut [Port],
) {
    for (e, a) in diagram.arrows.iter().enumerate() {
        let Some(lane) = lanes[e] else { continue };
        let s = a.source;
        if diagram.blocks[s].block_type != BlockType::Diamond {
            continue;
        }
        let toward = Port::Side(lane.side);
        let used = |p: Port| ranking.forward_out(s).any(|f| ports[f] == p);
        let port = if used(toward) && !used(Port::Bottom) { Port::Bottom } else { toward };
        ports[e] = port;
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Neighbors {
    Above,
    Below,
    Both,
}

fn assign_x(graph: &LayeredGraph, edge_offset: &[f32]) -> Vec<f32> {
    let mut x = vec![0.0f32; graph.len()];
    for layer in &graph.layers {
        let mut cur = 0.0;
        for (i, &v) in layer.iter().enumerate() {
            if i > 0 {
                cur += graph.separation(layer[i - 1], v);
            }
            x[v] = cur;
        }
        for &v in layer {
            x[v] -= cur / 2.0;
        }
    }

    let offset = |l: &Link| l.edge.map_or(0.0, |e| edge_offset[e]);
    let desired = |x: &[f32], v: usize, neighbors: Neighbors| {
        let mut sum = 0.0;
        let mut count = 0usize;
        if neighbors != Neighbors::Below {
            for l in &graph.up[v] {
                sum += x[l.to] + offset(l);
                count += 1;
            }
        }
        if neighbors != Neighbors::Above {
            for l in &graph.down[v] {
                sum += x[l.to] - offset(l);
                count += 1;
            }
        }
        (count > 0).then(|| sum / count as f32)
    };

    let mut scratch = PlaceScratch::default();
    for _ in 0..POSITION_SWEEPS {
        for layer in graph.layers.iter().skip(1) {
            graph.place_layer(layer, &mut x, &mut scratch, |x, v| desired(x, v, Neighbors::Above));
        }
        for layer in graph.layers.iter().rev().skip(1) {
            graph.place_layer(layer, &mut x, &mut scratch, |x, v| desired(x, v, Neighbors::Below));
        }
    }
    for layer in &graph.layers {
        graph.place_layer(layer, &mut x, &mut scratch, |x, v| desired(x, v, Neighbors::Both));
    }

    let single_straight = |x: &[f32], links: &[Link]| match links {
        [l] if offset(l) == 0.0 => Some(x[l.to]),
        _ => None,
    };
    for _ in 0..STRAIGHTEN_PASSES {
        for layer in &graph.layers {
            graph.straighten_layer(layer, &mut x, |x, v| {
                single_straight(x, &graph.up[v]).or_else(|| single_straight(x, &graph.down[v]))
            });
        }
        for layer in graph.layers.iter().rev() {
            graph.straighten_layer(layer, &mut x, |x, v| {
                single_straight(x, &graph.down[v]).or_else(|| single_straight(x, &graph.up[v]))
            });
        }
    }
    x
}

#[derive(Clone, Copy)]
struct Pool {
    weight: f32,
    weighted_sum: f32,
    len: usize,
}

impl Pool {
    fn value(&self) -> f32 {
        self.weighted_sum / self.weight
    }

    fn merge(self, other: Pool) -> Pool {
        Pool {
            weight: self.weight + other.weight,
            weighted_sum: self.weighted_sum + other.weighted_sum,
            len: self.len + other.len,
        }
    }
}

#[derive(Default)]
struct PlaceScratch {
    offsets: Vec<f32>,
    pools: Vec<Pool>,
}

impl LayeredGraph {
    fn place_layer(
        &self,
        layer: &[usize],
        x: &mut [f32],
        scratch: &mut PlaceScratch,
        desired: impl Fn(&[f32], usize) -> Option<f32>,
    ) {
        let PlaceScratch { offsets, pools } = scratch;
        offsets.clear();
        pools.clear();
        let mut acc = 0.0;
        for (i, &v) in layer.iter().enumerate() {
            if i > 0 {
                acc += self.separation(layer[i - 1], v);
            }
            offsets.push(acc);
        }
        for (i, &v) in layer.iter().enumerate() {
            let target = desired(x, v).unwrap_or(x[v]) - offsets[i];
            let weight = if self.is_real(v) { 1.0 } else { DUMMY_WEIGHT };
            pools.push(Pool { weight, weighted_sum: weight * target, len: 1 });
            while let [.., prev, last] = pools[..] {
                if prev.value() <= last.value() {
                    break;
                }
                pools.truncate(pools.len() - 2);
                pools.push(prev.merge(last));
            }
        }
        let mut i = 0;
        for pool in pools.iter() {
            let value = pool.value();
            for _ in 0..pool.len {
                x[layer[i]] = value + offsets[i];
                i += 1;
            }
        }
    }

    fn straighten_layer(
        &self,
        layer: &[usize],
        x: &mut [f32],
        target: impl Fn(&[f32], usize) -> Option<f32>,
    ) {
        for (i, &v) in layer.iter().enumerate() {
            let Some(t) = target(x, v) else { continue };
            let lo = match i.checked_sub(1) {
                Some(p) => x[layer[p]] + self.separation(layer[p], v),
                None => f32::NEG_INFINITY,
            };
            let hi = match layer.get(i + 1) {
                Some(&w) => x[w] - self.separation(v, w),
                None => f32::INFINITY,
            };
            if lo <= t && t <= hi {
                x[v] = t;
            }
        }
    }

    fn rank_extents(&self, x: &[f32], n_ranks: usize) -> (Vec<f32>, Vec<f32>) {
        let mut left = vec![f32::INFINITY; n_ranks];
        let mut right = vec![f32::NEG_INFINITY; n_ranks];
        for ((&r, &x), &half_w) in self.rank.iter().zip(x).zip(&self.half_w) {
            left[r] = left[r].min(x - half_w);
            right[r] = right[r].max(x + half_w);
        }
        (left, right)
    }
}

#[derive(Debug, Clone, Copy)]
struct Lane {
    x: f32,
    side: Side,
}

struct BackEdge {
    edge: usize,
    first_rank: usize,
    last_rank: usize,
    lane: Lane,
}

struct PlacedLane {
    first_gap: usize,
    last_gap: usize,
    lane: Lane,
}

fn assign_lanes(
    diagram: &Diagram,
    ranking: &Ranking,
    graph: &LayeredGraph,
    x: &[f32],
) -> Vec<Option<Lane>> {
    let (rank_left, rank_right) = graph.rank_extents(x, ranking.n_ranks);
    let mut back: Vec<BackEdge> = Vec::new();
    for (e, a) in diagram.arrows.iter().enumerate() {
        if !ranking.is_back[e] {
            continue;
        }
        let (rs, rt) = (graph.rank[a.source], graph.rank[a.target]);
        let (lo, hi) = (rt.min(rs), rt.max(rs));
        let left = rank_left[lo..=hi].iter().copied().fold(f32::INFINITY, f32::min);
        let right = rank_right[lo..=hi].iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let mid = (x[a.source] + x[a.target]) / 2.0;
        let (side, base) = if mid - left <= right - mid { (Side::Left, left) } else { (Side::Right, right) };
        let lane = Lane { x: base + side.sign() * LANE_SPACING, side };
        back.push(BackEdge { edge: e, first_rank: lo, last_rank: hi, lane });
    }
    back.sort_by_key(|b| (b.last_rank - b.first_rank, b.edge));

    let mut lanes: Vec<Option<Lane>> = vec![None; diagram.arrows.len()];
    let mut placed: Vec<PlacedLane> = Vec::new();
    let mut conflicts: Vec<f32> = Vec::new();
    for b in &back {
        let (first_gap, last_gap) = (b.first_rank, b.last_rank + 1);
        let side = b.lane.side;
        let dir = side.sign();
        conflicts.clear();
        conflicts.extend(
            placed
                .iter()
                .filter(|p| p.lane.side == side && p.first_gap <= last_gap && first_gap <= p.last_gap)
                .map(|p| p.lane.x),
        );
        conflicts.sort_by(|a, b| (a * dir).total_cmp(&(b * dir)));
        let mut lane_x = b.lane.x;
        for &other in &conflicts {
            if (lane_x - other).abs() < LANE_SPACING {
                lane_x = other + dir * LANE_SPACING;
            }
        }
        let lane = Lane { x: lane_x, side };
        lanes[b.edge] = Some(lane);
        placed.push(PlacedLane { first_gap, last_gap, lane });
    }
    lanes
}

#[derive(Debug, Clone, Copy)]
enum YRef {
    Bottom(usize),
    Mid(usize),
    Top(usize),
    Track { gap: usize, request: usize },
}

struct TrackRequests(Vec<Vec<(f32, f32)>>);

struct Tracks {
    of_request: Vec<Vec<usize>>,
    count: Vec<usize>,
}

impl TrackRequests {
    fn new(n_gaps: usize) -> Self {
        Self(vec![Vec::new(); n_gaps])
    }

    fn request(&mut self, gap: usize, a: f32, b: f32) -> YRef {
        let spans = &mut self.0[gap];
        spans.push((a.min(b), a.max(b)));
        YRef::Track { gap, request: spans.len() - 1 }
    }

    fn assign(&self) -> Tracks {
        let mut of_request = Vec::with_capacity(self.0.len());
        let mut count = Vec::with_capacity(self.0.len());
        for spans in &self.0 {
            let mut by_start: Vec<usize> = (0..spans.len()).collect();
            by_start.sort_by(|&a, &b| spans[a].0.total_cmp(&spans[b].0));
            let mut track_ends: Vec<f32> = Vec::new();
            let mut assigned = vec![0usize; spans.len()];
            for i in by_start {
                let (lo, hi) = spans[i];
                match track_ends.iter().position(|&end| end + TRACK_CLEARANCE < lo) {
                    Some(t) => {
                        track_ends[t] = hi;
                        assigned[i] = t;
                    }
                    None => {
                        assigned[i] = track_ends.len();
                        track_ends.push(hi);
                    }
                }
            }
            count.push(track_ends.len());
            of_request.push(assigned);
        }
        Tracks { of_request, count }
    }
}

struct Router<'a> {
    graph: &'a LayeredGraph,
    x: &'a [f32],
    requests: TrackRequests,
}

impl Router<'_> {
    fn route(&mut self, e: usize, arrow: &Arrow, port: Port, lane: Option<Lane>) -> Vec<(f32, YRef)> {
        let s = arrow.source;
        let mut pts: Vec<(f32, YRef)> = Vec::with_capacity(6);
        let (start_x, side) = match port {
            Port::Bottom => {
                pts.push((self.x[s], YRef::Bottom(s)));
                (self.x[s], None)
            }
            Port::Side(side) => {
                let vx = self.x[s] + side.sign() * self.graph.half_w[s];
                pts.push((vx, YRef::Mid(s)));
                (vx, Some(side))
            }
        };
        match lane {
            Some(lane) => self.route_back(&mut pts, arrow, start_x, side, lane),
            None => self.route_forward(&mut pts, e, arrow, start_x, side),
        }
        pts
    }

    fn route_back(
        &mut self,
        pts: &mut Vec<(f32, YRef)>,
        arrow: &Arrow,
        start_x: f32,
        side: Option<Side>,
        lane: Lane,
    ) {
        let (s, t) = (arrow.source, arrow.target);
        let (x, rank) = (self.x, &self.graph.rank);
        match side {
            Some(side) if side == lane.side && self.graph.side_is_clear(x, s, start_x, lane.x) => {
                pts.push((lane.x, YRef::Mid(s)));
            }
            _ => {
                let mut cur = start_x;
                if let Some(side) = side {
                    cur += side.sign() * SIDE_STUB;
                    pts.push((cur, YRef::Mid(s)));
                }
                let y = self.requests.request(rank[s] + 1, cur, lane.x);
                pts.extend([(cur, y), (lane.x, y)]);
            }
        }
        let y = self.requests.request(rank[t], lane.x, x[t]);
        pts.extend([(lane.x, y), (x[t], y), (x[t], YRef::Top(t))]);
    }

    fn route_forward(
        &mut self,
        pts: &mut Vec<(f32, YRef)>,
        e: usize,
        arrow: &Arrow,
        start_x: f32,
        side: Option<Side>,
    ) {
        let (s, t) = (arrow.source, arrow.target);
        let (x, graph) = (self.x, self.graph);
        let mut cur = start_x;
        if let Some(side) = side {
            let dir = side.sign();
            let next = x[graph.first_hop(e)];
            cur = if (next - cur) * dir >= 0.0 && graph.side_is_clear(x, s, cur, next) {
                next
            } else {
                cur + dir * SIDE_STUB
            };
            pts.push((cur, YRef::Mid(s)));
        }
        for &v in &graph.chains[e][1..] {
            let nx = x[v];
            if (nx - cur).abs() > SAME_X_TOLERANCE {
                let y = self.requests.request(graph.rank[v], cur, nx);
                pts.extend([(cur, y), (nx, y)]);
                cur = nx;
            }
        }
        pts.push((cur, YRef::Top(t)));
    }
}

struct Vertical<'a> {
    rank: &'a [usize],
    sizes: &'a [Vec2],
    tracks: Tracks,
    rank_top: Vec<f32>,
    rank_h: Vec<f32>,
    gap_top: Vec<f32>,
    gap_h: Vec<f32>,
}

impl<'a> Vertical<'a> {
    fn new(rank: &'a [usize], n_ranks: usize, sizes: &'a [Vec2], tracks: Tracks) -> Self {
        let mut rank_h = vec![0.0f32; n_ranks];
        for (&r, size) in rank.iter().zip(sizes) {
            rank_h[r] = rank_h[r].max(size.y);
        }
        let mut gap_top = vec![0.0f32; n_ranks + 1];
        let mut gap_h = vec![0.0f32; n_ranks + 1];
        let mut rank_top = vec![0.0f32; n_ranks];
        let mut y = 0.0;
        for g in 0..=n_ranks {
            let n_tracks = tracks.count[g];
            let needed = (n_tracks + 1) as f32 * TRACK_SPACING;
            let outer = g == 0 || g == n_ranks;
            gap_h[g] = match (outer, n_tracks) {
                (true, 0) => 0.0,
                (true, _) => needed,
                (false, _) => needed.max(RANK_GAP),
            };
            gap_top[g] = y;
            y += gap_h[g];
            if g < n_ranks {
                rank_top[g] = y;
                y += rank_h[g];
            }
        }
        Self { rank, sizes, tracks, rank_top, rank_h, gap_top, gap_h }
    }

    fn center_y(&self, v: usize) -> f32 {
        let r = self.rank[v];
        self.rank_top[r] + self.rank_h[r] / 2.0
    }

    fn resolve(&self, y: YRef) -> f32 {
        match y {
            YRef::Bottom(v) => self.center_y(v) + self.sizes[v].y / 2.0,
            YRef::Mid(v) => self.center_y(v),
            YRef::Top(v) => self.center_y(v) - self.sizes[v].y / 2.0,
            YRef::Track { gap, request } => {
                let track = self.tracks.of_request[gap][request];
                self.gap_top[gap]
                    + (track + 1) as f32 * self.gap_h[gap] / (self.tracks.count[gap] + 1) as f32
            }
        }
    }
}

fn finish_route(points: Vec<Pos2>) -> EdgeRoute {
    let bbox = Rect::from_points(&points);
    let start = points[0];
    let next = points.get(1).copied().unwrap_or(start);
    let leaves_sideways = (start.y - next.y).abs() < HORIZONTAL_TOLERANCE && next.x != start.x;
    let (offset, label_align) = if !leaves_sideways {
        (vec2(LABEL_GAP, LABEL_DROP), Align2::LEFT_TOP)
    } else if next.x > start.x {
        (vec2(LABEL_GAP, -LABEL_RAISE), Align2::LEFT_BOTTOM)
    } else {
        (vec2(-LABEL_GAP, -LABEL_RAISE), Align2::RIGHT_BOTTOM)
    };
    EdgeRoute { points, bbox, label_anchor: start + offset, label_align }
}
