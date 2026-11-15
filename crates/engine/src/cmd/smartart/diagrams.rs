use super::nodes::Item;
use super::paint::{accent, deco, line_shape, paint, paint_as, text_shape};
use super::{ColorRef, ColorTransform, Diagram, DiagramNode, Fill, Geom, Line, MAX_SHAPES, SchemeSlot, Xfrm};

/// Organization Chart: a tree with elbow connectors; assistants beside their parent (first left of
/// the trunk, then right) on a row of their own between the parent and its other children, each
/// keeping its own subtree; below the top level, children that are all leaves hang in a column.
/// Sibling subtrees pack row by row (each row of the right one GAP clear of the same row of the
/// left one), parents centred over their first and last child. A hanging column sits HANG right of
/// the parent's centre line when the diagram has an assistant, otherwise a quarter box in from the
/// parent's left edge with its trunk near that edge, as PowerPoint draws orgChart1 without a
/// drawing part. The tree is laid out in abstract units, then scaled to fit the frame and centred. `half_circle` draws each node as
/// its text in an open half ring (Half Circle Organization Chart).
pub(super) fn org_chart(d: &Diagram, area: Xfrm) -> Vec<Item> {
    let half_circle = d.kind == "halfCircleOrgChart";
    let name_title = d.kind == "nameTitleOrgChart";
    let nodes = &d.nodes[..d.nodes.len().min(MAX_SHAPES)];
    if nodes.is_empty() {
        return vec![];
    }
    let OrgTree { parent, hang, slot, trunk, row, width, aided } = org_tree(nodes);
    let n = nodes.len();
    let asst = |i: usize| nodes[i].assistant && parent[i].is_some();
    let rows = row.iter().max().copied().unwrap_or(0) + 1;
    let height = rows as f64 * BH + (rows - 1) as f64 * VGAP;
    let (sx, sy) = (area.w / width.max(1.0), area.h / height);
    let scale = sx.min(sy).max(0.0);
    // A chart the frame's width limits spreads its rows apart (boxes keep their size), by up to
    // ROW_STRETCH and no further than the frame's height allows.
    let pitch = (BH + VGAP)
        * if sx < sy { (sx * ROW_STRETCH).min((area.h - BH * scale) / ((rows - 1).max(1) as f64 * (BH + VGAP))).max(scale) } else { scale };
    let span = (rows - 1) as f64 * pitch + BH * scale;
    let ox = area.x + (area.w - width * scale) / 2.0;
    let oy = area.y + (area.h - span) / 2.0;
    let (bw, bh) = (BW * scale, BH * scale);
    let vgap = pitch - bh;
    let boxes: Vec<Xfrm> = (0..n).map(|i| Xfrm::new(ox + (trunk[i] - BW / 2.0) * scale, oy + row[i] as f64 * pitch, bw, bh)).collect();
    let mut out: Vec<Item> = vec![];
    for i in 0..n {
        let Some(p) = parent[i] else { continue };
        let (a, b) = (boxes[p], boxes[i]);
        let pc = a.x + a.w / 2.0;
        if asst(i) || hang[p] {
            // Down the parent's trunk, then a stub into the box's near edge. Without assistants a
            // hanging column's trunk runs near the parent's left edge.
            let my = b.y + b.h / 2.0;
            let pc = if asst(i) || aided { pc } else { a.x + HANG_TRUNK * scale };
            out.push((line_shape((pc, a.y + a.h), (pc, my)), vec![]));
            let ex = if b.x > pc { b.x } else { b.x + b.w };
            out.push((line_shape((pc, my), (ex, my)), vec![]));
        } else {
            let mid = b.y - vgap / 2.0;
            let cc = b.x + b.w / 2.0;
            out.push((line_shape((pc, a.y + a.h), (pc, mid)), vec![]));
            out.push((line_shape((pc.min(cc), mid), (pc.max(cc), mid)), vec![]));
            out.push((line_shape((cc, mid), (cc, b.y)), vec![]));
        }
    }
    for (i, n) in nodes.iter().enumerate() {
        let depth = slot[i] / 2;
        if half_circle {
            // Two half rings round the text: the upper left one in the accent, the lower right one
            // in its tint.
            let x = boxes[i];
            for (k, (a0, a1)) in [(140.0, 310.0), (320.0, 130.0)].into_iter().enumerate() {
                let mut arc = deco("blockArc", x, 0.0);
                arc.geom = Geom::Preset { name: "blockArc".into(), adj: vec![a0 * 60_000.0, a1 * 60_000.0, 4_000.0] };
                paint(d, &mut arc, depth, false);
                if k == 1 {
                    let c = ColorRef::scheme(accent(d, depth)).with(ColorTransform::LumMod(60_000)).with(ColorTransform::LumOff(40_000));
                    arc.fill = Some(Fill::solid(c));
                }
                arc.line = Some(Line { fill: Some(Fill::None), ..Default::default() });
                arc.effects = None;
                out.push((arc, vec![]));
            }
            let mut t = text_shape("rect", x, &[n], true);
            paint(d, &mut t, depth, true);
            t.fill = Some(Fill::None);
            t.line = Some(Line { fill: Some(Fill::None), ..Default::default() });
            out.push((t, vec![i]));
        } else {
            let mut x = boxes[i];
            if name_title {
                // The name in the upper part; the title box overlaps the lower edge.
                x.h *= 0.85;
            }
            let mut sh = text_shape("rect", x, &[n], true);
            paint_as(d, &mut sh, depth, false, if asst(i) { "asst0" } else { "node1" });
            out.push((sh, vec![i]));
            if name_title {
                let tb = Xfrm::new(x.x + x.w * 0.12, x.y + x.h * 0.72, x.w * 0.8, x.h * 0.42);
                let title = DiagramNode { text: n.title.clone(), ..Default::default() };
                let mut t = text_shape("rect", tb, &[&title], true);
                paint(d, &mut t, depth, true);
                t.fill = Some(Fill::solid(ColorRef::scheme(SchemeSlot::Lt1)));
                if let Some(b) = &mut t.text {
                    for p in &mut b.paragraphs {
                        for r in &mut p.runs {
                            r.props.size = Some(11.0);
                        }
                        p.end_props.size = Some(11.0);
                    }
                }
                out.push((t, vec![]));
            }
        }
    }
    out
}

/// An organisation chart: one box per node, rows by level, each subtree as wide as its leaves.
pub(super) fn hierarchy(d: &Diagram, area: Xfrm, horizontal: bool) -> Vec<Item> {
    let nodes = &d.nodes[..d.nodes.len().min(MAX_SHAPES)];
    if nodes.is_empty() {
        return vec![];
    }
    let mut parent: Vec<Option<usize>> = vec![None; nodes.len()];
    let mut stack: Vec<usize> = vec![];
    for (i, n) in nodes.iter().enumerate() {
        while stack.last().is_some_and(|&p| nodes[p].level >= n.level) {
            stack.pop();
        }
        parent[i] = stack.last().copied();
        stack.push(i);
    }
    let kids = |i: Option<usize>| -> Vec<usize> { (0..nodes.len()).filter(|&k| parent[k] == i).collect() };
    let mut leaves = vec![0usize; nodes.len()];
    for i in (0..nodes.len()).rev() {
        let k = kids(Some(i));
        leaves[i] = if k.is_empty() { 1 } else { k.iter().map(|&c| leaves[c]).sum() };
    }
    let depth: Vec<usize> = (0..nodes.len())
        .map(|i| {
            let (mut d, mut p) = (0, parent[i]);
            while let Some(q) = p {
                d += 1;
                p = parent[q];
            }
            d
        })
        .collect();
    let rows = depth.iter().max().copied().unwrap_or(0) + 1;
    let total: usize = kids(None).iter().map(|&r| leaves[r]).sum::<usize>().max(1);
    // Horizontal Hierarchy: the same tree turned a quarter, levels from left to right.
    let (span, across) = if horizontal { (area.h, area.w) } else { (area.w, area.h) };
    let cell_w = span / total as f64;
    let row_h = across / rows as f64;
    let (bw, bh) = if horizontal { (cell_w * 0.8, row_h * 0.7) } else { (cell_w * 0.85, row_h * 0.6) };
    // Left edge (in leaves) of each node's span.
    let mut left = vec![0usize; nodes.len()];
    let mut next_root = 0;
    for i in 0..nodes.len() {
        let mut start = match parent[i] {
            None => {
                let s = next_root;
                next_root += leaves[i];
                s
            }
            Some(p) => left[p],
        };
        if let Some(p) = parent[i] {
            for s in kids(Some(p)) {
                if s == i {
                    break;
                }
                start += leaves[s];
            }
        }
        left[i] = start;
    }
    let boxes: Vec<Xfrm> = (0..nodes.len())
        .map(|i| {
            let c = (left[i] as f64 + leaves[i] as f64 / 2.0) * cell_w;
            let r = depth[i] as f64 * row_h + (row_h - bh) / 2.0;
            if horizontal { Xfrm::new(area.x + r, area.y + c - bw / 2.0, bh, bw) } else { Xfrm::new(area.x + c - bw / 2.0, area.y + r, bw, bh) }
        })
        .collect();
    let mut out: Vec<Item> = nodes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let mut sh = text_shape("roundRect", boxes[i], &[n], true);
            paint(d, &mut sh, depth[i], false);
            (sh, vec![i])
        })
        .collect();
    for i in 0..nodes.len() {
        if let Some(p) = parent[i] {
            let (a, b) = (boxes[p], boxes[i]);
            let (p, q) = if horizontal {
                ((a.x + a.w, a.y + a.h / 2.0), (b.x, b.y + b.h / 2.0))
            } else {
                ((a.x + a.w / 2.0, a.y + a.h), (b.x + b.w / 2.0, b.y))
            };
            out.push((line_shape(p, q), vec![]));
        }
    }
    out
}

// Abstract units (PowerPoint's proportions for orgChart1): box, sibling gap, row gap and the
// indent of a hanging child's left edge from its parent's centre line (diagrams with an
// assistant). Without assistants a hanging child's left edge is HANG_IN (about a quarter box) from
// the parent's left edge and its trunk HANG_TRUNK (about a tenth) from it. The result is scaled to
// the frame.
// PowerPoint visible fill + half the 2 pt outline on every side. DrawingML's
// centred outline (ECMA-376 Part 1, 20.1.2.2.24) otherwise covers the measured fill.
// Preserve centre pitches and hanging-column/trunk positions while growing the boxes.
const BW: f64 = 104.5 + 2.0;
const BH: f64 = 51.5 + 2.0;
const GAP: f64 = 24.5 - 2.0;
const VGAP: f64 = 24.25 - 2.0;
const HANG: f64 = 16.75 - 1.0;
const HANG_IN: f64 = 26.5;
const HANG_TRUNK: f64 = 10.25 + 1.0;
// How far apart rows may spread when the frame's width limits the chart: PowerPoint's orgChart1
// row pitch over the width-fitted one (measured: a three-row, five-column chart in a 648 x 356 pt
// frame has a 91.8 pt pitch where the width fit gives 78.9 pt).
const ROW_STRETCH: f64 = 1.164;

/// A subtree's horizontal extent (lo, hi) on each row, from its own row down, about its trunk.
type Contour = Vec<(f64, f64)>;

/// The smallest shift that keeps `c` at least GAP right of `acc` on every row both reach.
fn clear_of(acc: &[(f64, f64)], c: &[(f64, f64)]) -> f64 {
    let x = acc.iter().zip(c).map(|(a, b)| a.1 + GAP - b.0).fold(f64::NEG_INFINITY, f64::max);
    if x.is_finite() { x } else { 0.0 }
}

/// Widens `dst` by `src` moved down `drow` rows and right by `dx`.
fn merge(dst: &mut Contour, src: &[(f64, f64)], drow: usize, dx: f64) {
    for (k, &(lo, hi)) in src.iter().enumerate() {
        let r = drow + k;
        while dst.len() <= r {
            dst.push((f64::INFINITY, f64::NEG_INFINITY));
        }
        if let Some(e) = dst.get_mut(r) {
            *e = (e.0.min(lo + dx), e.1.max(hi + dx));
        }
    }
}

/// The overall (lo, hi) of a contour.
fn bounds(c: &[(f64, f64)]) -> (f64, f64) {
    c.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), &(a, b)| (l.min(a), h.max(b)))
}

/// Packs contours left to right on one row; returns each one's trunk offset (the first at 0) and
/// the packed contour.
fn pack(items: &[&[(f64, f64)]]) -> (Vec<f64>, Contour) {
    let mut acc: Contour = vec![];
    let mut xs = vec![];
    for c in items {
        let x = if acc.is_empty() { 0.0 } else { clear_of(&acc, c) };
        merge(&mut acc, c, 0, x);
        xs.push(x);
    }
    (xs, acc)
}

/// An organization chart's tree, laid out in abstract units: each node's parent, whether its
/// children hang, its paint level, its trunk x and its row; `width` is the whole tree's width.
struct OrgTree {
    parent: Vec<Option<usize>>,
    hang: Vec<bool>,
    slot: Vec<usize>,
    trunk: Vec<f64>,
    row: Vec<usize>,
    width: f64,
    /// Whether any node is an assistant (picks where hanging columns sit).
    aided: bool,
}

fn org_tree(nodes: &[DiagramNode]) -> OrgTree {
    let mut parent: Vec<Option<usize>> = vec![None; nodes.len()];
    let mut stack: Vec<usize> = vec![];
    for (i, n) in nodes.iter().enumerate() {
        while stack.last().is_some_and(|&p| nodes[p].level >= n.level) {
            stack.pop();
        }
        parent[i] = stack.last().copied();
        stack.push(i);
    }
    let n = nodes.len();
    let asst = |i: usize| nodes[i].assistant && parent[i].is_some();
    // Children of each node: `staff` the ordinary ones, `aides` the assistants.
    let mut staff: Vec<Vec<usize>> = vec![vec![]; n];
    let mut aides: Vec<Vec<usize>> = vec![vec![]; n];
    let mut depth = vec![0usize; n];
    // Paint level: assistants take their parent's colour step, as the row-slot scheme did.
    let mut slot = vec![0usize; n];
    for i in 0..n {
        if let Some(p) = parent[i] {
            depth[i] = depth[p] + 1;
            if asst(i) {
                aides[p].push(i);
                slot[i] = slot[p] + 1;
            } else {
                staff[p].push(i);
                slot[i] = slot[p] + 2;
            }
        }
    }
    // Below the top level, children that are all leaves hang in a column instead of a row, unless
    // the parent's branch style is `std` (a plain row).
    let hang: Vec<bool> = (0..n)
        .map(|i| {
            nodes[i].hier_branch.as_deref() != Some("std")
                && depth[i] >= 1
                && !staff[i].is_empty()
                && staff[i].iter().all(|&c| staff[c].is_empty() && aides[c].is_empty())
        })
        .collect();
    let aided = (0..n).any(asst);
    let (rel, cont) = org_extents(&staff, &aides, &hang, aided);
    // Top-level trees pack side by side like siblings.
    let roots: Vec<usize> = (0..n).filter(|&i| parent[i].is_none()).collect();
    let (root_x, all) = pack(&roots.iter().filter_map(|&r| cont.get(r).map(Vec::as_slice)).collect::<Vec<_>>());
    let (lo, hi) = bounds(&all);
    let (lo, hi) = if lo.is_finite() && hi.is_finite() { (lo, hi) } else { (-BW / 2.0, BW / 2.0) };
    // Top-down: trunk positions and rows. An assistant takes the row under its parent; the other
    // children go one row lower when there are assistants.
    let mut trunk = vec![0.0f64; n];
    let mut row = vec![0usize; n];
    let width = hi - lo;
    for (&r, &x) in roots.iter().zip(&root_x) {
        trunk[r] = x - lo;
    }
    for i in 0..n {
        if let Some(p) = parent[i] {
            trunk[i] = trunk[p] + rel[i];
        }
        let base = row[i] + if aides[i].is_empty() { 1 } else { 2 };
        for &a in &aides[i] {
            row[a] = row[i] + 1;
        }
        for (k, &c) in staff[i].iter().enumerate() {
            row[c] = if hang[i] { base + k } else { base };
        }
    }
    OrgTree { parent, hang, slot, trunk, row, width, aided }
}

/// Bottom-up: each subtree's contour about its own trunk and each child's trunk offset from its
/// parent's. Children always follow their parent in the outline, and rows below a node are fixed by
/// the tree's shape (assistants one row down, other children one row lower when there are
/// assistants, a hanging column one row per child).
fn org_extents(staff: &[Vec<usize>], aides: &[Vec<usize>], hang: &[bool], aided: bool) -> (Vec<f64>, Vec<Contour>) {
    let n = staff.len();
    let mut cont: Vec<Contour> = vec![vec![]; n];
    let mut rel = vec![0.0f64; n];
    for i in (0..n).rev() {
        let mut me: Contour = vec![(-BW / 2.0, BW / 2.0)];
        let base = if aides[i].is_empty() { 1 } else { 2 };
        let mut block: Option<(f64, f64)> = None;
        if hang[i] {
            let off = if aided { HANG + BW / 2.0 } else { HANG_IN };
            for (k, &c) in staff[i].iter().enumerate() {
                rel[c] = off;
                merge(&mut me, &[(off - BW / 2.0, off + BW / 2.0)], base + k, 0.0);
            }
            block = Some((off - BW / 2.0, off + BW / 2.0));
        } else if !staff[i].is_empty() {
            let kids: Vec<Contour> = staff[i].iter().map(|&c| cont.get_mut(c).map(std::mem::take).unwrap_or_default()).collect();
            let (xs, acc) = pack(&kids.iter().map(Vec::as_slice).collect::<Vec<_>>());
            let mid = (xs.first().copied().unwrap_or(0.0) + xs.last().copied().unwrap_or(0.0)) / 2.0;
            for (&c, &x) in staff[i].iter().zip(&xs) {
                rel[c] = x - mid;
            }
            merge(&mut me, &acc, base, -mid);
            let (a, b) = bounds(&acc);
            block = Some((a - mid, b - mid));
        }
        // Assistants alternate left then right of the trunk, packed outwards; one with a subtree
        // of its own also keeps clear of the children below.
        let (mut left_edge, mut right_edge) = (-GAP / 2.0, GAP / 2.0);
        for (k, &a) in aides[i].iter().enumerate() {
            let sub = cont.get_mut(a).map(std::mem::take).unwrap_or_default();
            let ext = bounds(&sub);
            let deep = !staff[a].is_empty() || !aides[a].is_empty();
            if k % 2 == 0 {
                let mut r = left_edge;
                if let (true, Some((b0, _))) = (deep, block) {
                    r = r.min(b0 - GAP);
                }
                rel[a] = r - ext.1;
                left_edge = rel[a] + ext.0 - GAP;
            } else {
                let mut l = right_edge;
                if let (true, Some((_, b1))) = (deep, block) {
                    l = l.max(b1 + GAP);
                }
                rel[a] = l - ext.0;
                right_edge = rel[a] + ext.1 + GAP;
            }
            merge(&mut me, &sub, 1, rel[a]);
        }
        if let Some(c) = cont.get_mut(i) {
            *c = me;
        }
    }
    (rel, cont)
}
