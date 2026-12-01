//! The chart-type picker of Insert ▸ Chart and Chart Design ▸ Change Chart Type: a tile per
//! type with a small sample chart drawn in code (our own shapes and colours), so you can see
//! what you are picking.

use craft::ui::contract::{ActivateOn, Bind, BodyCx, CollectionEvent, SelectMode, ShowCollection as _};
use craft::ui::list::ThumbAspect;
use craft::ui::primitives::{ContentPainterCx, PaintShape, StrokeWidth};
use craft::ui::tile_grid::{CaptionPlace, Tile, TileGrid};
use deckcraft_model::chart::ChartType;
use egui::{CornerRadius, Pos2, Rect, Ui, pos2};

/// One element of a sample, in unit coordinates (0..1, y down) of the sample box. `series`
/// picks the theme's data-series colour.
#[derive(Clone, Debug, PartialEq)]
pub enum Prim {
    Rect { min: [f32; 2], max: [f32; 2], series: usize },
    Line { pts: Vec<[f32; 2]>, series: usize },
    Poly { pts: Vec<[f32; 2]>, series: usize },
    Dot { at: [f32; 2], r: f32, series: usize },
}

impl Prim {
    pub fn points(&self) -> Vec<[f32; 2]> {
        match self {
            Prim::Rect { min, max, .. } => vec![*min, *max],
            Prim::Line { pts, .. } | Prim::Poly { pts, .. } => pts.clone(),
            Prim::Dot { at, .. } => vec![*at],
        }
    }
}

/// How many series colours the samples cycle through.
const SERIES: usize = 3;

/// Bars across `n` categories of `vals[series][category]` (0..1), clustered, stacked or 100 %.
fn bars(vals: &[[f32; 3]], horizontal: bool, stack: Stack) -> Vec<Prim> {
    let cats = 3usize;
    let n = vals.len().max(1);
    let mut out = vec![];
    for c in 0..cats {
        let slot = 1.0 / cats as f32;
        let (c0, c1) = (c as f32 * slot + slot * 0.15, (c as f32 + 1.0) * slot - slot * 0.15);
        let total: f32 = vals.iter().map(|v| v[c]).sum::<f32>().max(1e-3);
        let mut base = 0.0f32;
        for (s, v) in vals.iter().enumerate() {
            let (lo, hi, a, b) = match stack {
                Stack::Clustered => {
                    let w = (c1 - c0) / n as f32;
                    (0.0, v[c], c0 + w * s as f32, c0 + w * (s as f32 + 1.0))
                }
                Stack::Stacked => (base, base + v[c] / 1.6, c0, c1),
                Stack::Percent => (base, base + v[c] / total, c0, c1),
            };
            base = hi;
            out.push(if horizontal {
                Prim::Rect { min: [lo, a], max: [hi, b], series: s }
            } else {
                Prim::Rect { min: [a, 1.0 - hi], max: [b, 1.0 - lo], series: s }
            });
        }
    }
    out
}

#[derive(Clone, Copy)]
enum Stack {
    Clustered,
    Stacked,
    Percent,
}

fn wedges(fracs: &[f32], inner: f32) -> Vec<Prim> {
    let (c, r) = ([0.5f32, 0.5f32], 0.48f32);
    let mut a0 = -std::f32::consts::FRAC_PI_2;
    let mut out = vec![];
    for (s, f) in fracs.iter().enumerate() {
        let a1 = a0 + f * std::f32::consts::TAU;
        let steps = ((f * 32.0).ceil() as usize).max(2);
        let arc =
            |rad: f32| (0..=steps).map(move |k| a0 + (a1 - a0) * k as f32 / steps as f32).map(move |a| [c[0] + rad * a.cos(), c[1] + rad * a.sin()]);
        let mut pts: Vec<[f32; 2]> = arc(r).collect();
        if inner > 0.0 {
            pts.extend(arc(r * inner).collect::<Vec<_>>().into_iter().rev());
        } else {
            pts.push(c);
        }
        out.push(Prim::Poly { pts, series: s % SERIES });
        a0 = a1;
    }
    out
}

fn polyline(ys: &[f32]) -> Vec<[f32; 2]> {
    let n = ys.len().max(2) - 1;
    ys.iter().enumerate().map(|(i, y)| [i as f32 / n as f32, 1.0 - y]).collect()
}

/// The sample of chart type `k`.
pub fn sample(k: ChartType) -> Vec<Prim> {
    use ChartType as K;
    let v2 = [[0.55, 0.8, 0.4], [0.35, 0.6, 0.7]];
    match k {
        K::Column | K::Combo => bars(&v2, false, Stack::Clustered),
        K::StackedColumn => bars(&v2, false, Stack::Stacked),
        K::PercentColumn => bars(&v2, false, Stack::Percent),
        K::Bar => bars(&v2, true, Stack::Clustered),
        K::StackedBar => bars(&v2, true, Stack::Stacked),
        K::PercentBar => bars(&v2, true, Stack::Percent),
        K::Line => {
            vec![Prim::Line { pts: polyline(&[0.3, 0.6, 0.45, 0.85]), series: 0 }, Prim::Line { pts: polyline(&[0.15, 0.3, 0.55, 0.4]), series: 1 }]
        }
        // The second series rides on the first.
        K::StackedLine => {
            vec![Prim::Line { pts: polyline(&[0.2, 0.35, 0.3, 0.45]), series: 0 }, Prim::Line { pts: polyline(&[0.45, 0.7, 0.6, 0.85]), series: 1 }]
        }
        // The top series always reaches 100 %.
        K::PercentLine => {
            vec![Prim::Line { pts: polyline(&[0.4, 0.55, 0.3, 0.6]), series: 0 }, Prim::Line { pts: polyline(&[0.98, 0.98, 0.98, 0.98]), series: 1 }]
        }
        K::LineMarkers => {
            let a = polyline(&[0.3, 0.6, 0.45, 0.85]);
            let mut v: Vec<Prim> = a.iter().map(|p| Prim::Dot { at: *p, r: 0.05, series: 0 }).collect();
            v.insert(0, Prim::Line { pts: a, series: 0 });
            v
        }
        K::Area | K::StackedArea => {
            let mut back = polyline(&[0.5, 0.8, 0.6, 0.9]);
            back.extend([[1.0, 1.0], [0.0, 1.0]]);
            let mut front = polyline(&[0.2, 0.4, 0.3, 0.5]);
            front.extend([[1.0, 1.0], [0.0, 1.0]]);
            vec![Prim::Poly { pts: back, series: 0 }, Prim::Poly { pts: front, series: 1 }]
        }
        // The back area fills the whole height.
        K::PercentArea => {
            let back = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
            let mut front = polyline(&[0.45, 0.6, 0.35, 0.55]);
            front.extend([[1.0, 1.0], [0.0, 1.0]]);
            vec![Prim::Poly { pts: back, series: 0 }, Prim::Poly { pts: front, series: 1 }]
        }
        K::Pie => wedges(&[0.45, 0.3, 0.25], 0.0),
        K::Doughnut | K::Sunburst => wedges(&[0.45, 0.3, 0.25], 0.5),
        K::Scatter => [[0.15, 0.7], [0.3, 0.55], [0.45, 0.6], [0.6, 0.35], [0.75, 0.3], [0.88, 0.15]]
            .iter()
            .enumerate()
            .map(|(i, p)| Prim::Dot { at: *p, r: 0.05, series: i % 2 })
            .collect(),
        K::Bubble => [([0.25, 0.6], 0.12), ([0.55, 0.4], 0.18), ([0.8, 0.7], 0.09)]
            .iter()
            .enumerate()
            .map(|(i, (p, r))| Prim::Dot { at: *p, r: *r, series: i })
            .collect(),
        K::Radar | K::RadarMarkers | K::FilledRadar => {
            let ring = |rs: &[f32]| -> Vec<[f32; 2]> {
                rs.iter()
                    .enumerate()
                    .map(|(i, r)| {
                        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / rs.len() as f32;
                        [0.5 + 0.48 * r * a.cos(), 0.5 + 0.48 * r * a.sin()]
                    })
                    .collect()
            };
            let a = ring(&[0.9, 0.6, 0.8, 0.5, 0.7]);
            let b = ring(&[0.5, 0.9, 0.4, 0.8, 0.45]);
            if k == K::FilledRadar {
                vec![Prim::Poly { pts: a, series: 0 }, Prim::Poly { pts: b, series: 1 }]
            } else {
                let close = |mut p: Vec<[f32; 2]>| {
                    if let Some(f) = p.first().copied() {
                        p.push(f);
                    }
                    p
                };
                let mut v = vec![Prim::Line { pts: close(a.clone()), series: 0 }, Prim::Line { pts: close(b), series: 1 }];
                if k == K::RadarMarkers {
                    v.extend(a.iter().map(|p| Prim::Dot { at: *p, r: 0.05, series: 0 }));
                }
                v
            }
        }
        K::Waterfall => {
            // Start, two rises, a fall, the total.
            let steps = [(0.0, 0.4, 0), (0.4, 0.6, 2), (0.6, 0.75, 2), (0.75, 0.55, 1), (0.0, 0.55, 0)];
            steps
                .iter()
                .enumerate()
                .map(|(i, (a, b, s)): (usize, &(f32, f32, usize))| {
                    let x0 = i as f32 / 5.0 + 0.03;
                    Prim::Rect { min: [x0, 1.0 - a.max(*b)], max: [x0 + 0.14, 1.0 - a.min(*b)], series: *s }
                })
                .collect()
        }
        K::Funnel => [0.95, 0.75, 0.55, 0.35]
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let y = i as f32 * 0.25;
                Prim::Rect { min: [0.5 - w / 2.0, y + 0.02], max: [0.5 + w / 2.0, y + 0.23], series: 0 }
            })
            .collect(),
        K::Histogram | K::Pareto => {
            let hs = [0.3, 0.75, 0.95, 0.6, 0.25];
            let mut v: Vec<Prim> = hs
                .iter()
                .enumerate()
                .map(|(i, h)| Prim::Rect { min: [i as f32 / 5.0, 1.0 - h], max: [(i + 1) as f32 / 5.0 - 0.01, 1.0], series: 0 })
                .collect();
            if k == K::Pareto {
                v.push(Prim::Line { pts: polyline(&[0.35, 0.6, 0.8, 0.93, 1.0]), series: 1 });
            }
            v
        }
        K::Treemap | K::RegionMap => vec![
            Prim::Rect { min: [0.0, 0.0], max: [0.58, 1.0], series: 0 },
            Prim::Rect { min: [0.6, 0.0], max: [1.0, 0.58], series: 1 },
            Prim::Rect { min: [0.6, 0.6], max: [0.79, 1.0], series: 2 },
            Prim::Rect { min: [0.81, 0.6], max: [1.0, 1.0], series: 1 },
        ],
        K::BoxWhisker | K::Stock => {
            let boxes = [(0.2, 0.35, 0.65, 0.8), (0.5, 0.15, 0.45, 0.6), (0.8, 0.3, 0.55, 0.9)];
            let mut v = vec![];
            for (x, lo, hi, whisk) in boxes {
                v.push(Prim::Line { pts: vec![[x, 1.0 - whisk], [x, 1.0 - lo + 0.1]], series: 0 });
                v.push(Prim::Rect { min: [x - 0.08, 1.0 - hi], max: [x + 0.08, 1.0 - lo], series: if k == K::Stock { 1 } else { 0 } });
            }
            v
        }
        K::Surface => {
            let mut v = vec![];
            for (s, ys) in [[0.2, 0.45, 0.3, 0.5], [0.45, 0.7, 0.55, 0.8]].iter().enumerate() {
                let mut pts = polyline(ys);
                pts.extend([[1.0, 1.0], [0.0, 1.0]]);
                v.push(Prim::Poly { pts, series: s });
            }
            v
        }
    }
}

/// Paints `prims` into `r` (with a little margin) in the theme's data-series colours.
pub fn paint(cx: &ContentPainterCx, r: Rect, prims: &[Prim]) {
    let r = r.shrink(3.0);
    let at = |p: [f32; 2]| -> Pos2 { pos2(r.min.x + p[0] * r.width(), r.min.y + p[1] * r.height()) };
    cx.with_draw(|draw| {
        let col = |s: usize| draw.role(|c| c.data.series[s % c.data.series.len()]);
        for p in prims {
            match p {
                Prim::Rect { min, max, series } => {
                    draw.fill(&PaintShape::Rect(Rect::from_two_pos(at(*min), at(*max)), CornerRadius::ZERO), col(*series));
                }
                Prim::Line { pts, series } => {
                    draw.stroke(&PaintShape::Path(pts.iter().map(|p| at(*p)).collect()), StrokeWidth::Medium, col(*series));
                }
                Prim::Poly { pts, series } => {
                    draw.fill(&PaintShape::Polygon(pts.iter().map(|p| at(*p)).collect()), col(*series));
                }
                Prim::Dot { at: p, r: rad, series } => {
                    draw.fill(&PaintShape::Circle(at(*p), rad * r.width().min(r.height())), col(*series));
                }
            }
        }
    });
}

/// Shows `kinds` as a grid of tiles (sample above, name below), marking `selected`; returns the
/// type clicked and asks the menu to close.
pub fn picker(ui: &mut Ui, cx: &mut BodyCx<'_>, kinds: &[ChartType], selected: Option<ChartType>) -> Option<ChartType> {
    let keys: Vec<usize> = (0..kinds.len()).collect();
    let source = craft::behavior::keyed(&keys, |i| *i).with_text(|i| kinds.get(*i).map_or("", |k| k.label()).into());
    let current = selected.and_then(|s| kinds.iter().position(|k| *k == s)).map(craft::behavior::Selection::single).unwrap_or_default();
    let out = TileGrid::new("Chart types")
        .natural_height(true)
        .card_columns(4)
        .aspect(4.0 / 3.0)
        .caption(CaptionPlace::Below)
        .selection(Bind::given(current))
        .select(SelectMode::Single)
        .activate(ActivateOn::Click)
        .slow_click_rename(false)
        .show_items(ui, &source, &mut |i, _| match kinds.get(*i).copied() {
            Some(k) => Tile::new(k.label()).thumb(ThumbAspect::new(4, 3), move |cx, rect| paint(cx, rect, &sample(k))),
            None => Tile::new(""),
        });
    let picked = out.response.events.iter().find_map(|e| match e {
        CollectionEvent::Activate(i) => kinds.get(*i).copied(),
        _ => None,
    });
    if picked.is_some() {
        cx.request_close();
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    use ChartType as K;

    /// Every chart type, in declaration order.
    const ALL: [ChartType; 31] = [
        K::Column,
        K::StackedColumn,
        K::PercentColumn,
        K::Bar,
        K::StackedBar,
        K::PercentBar,
        K::Line,
        K::LineMarkers,
        K::StackedLine,
        K::PercentLine,
        K::Area,
        K::StackedArea,
        K::PercentArea,
        K::Pie,
        K::Doughnut,
        K::Scatter,
        K::Bubble,
        K::Radar,
        K::RadarMarkers,
        K::FilledRadar,
        K::Stock,
        K::Surface,
        K::Histogram,
        K::Pareto,
        K::BoxWhisker,
        K::Waterfall,
        K::Funnel,
        K::Treemap,
        K::Sunburst,
        K::RegionMap,
        K::Combo,
    ];

    /// Where `k` sits in [`ALL`]: the match has no wildcard, so a new `ChartType` stops this
    /// compiling until it is listed (and so sampled).
    fn position(k: ChartType) -> usize {
        match k {
            K::Column => 0,
            K::StackedColumn => 1,
            K::PercentColumn => 2,
            K::Bar => 3,
            K::StackedBar => 4,
            K::PercentBar => 5,
            K::Line => 6,
            K::LineMarkers => 7,
            K::StackedLine => 8,
            K::PercentLine => 9,
            K::Area => 10,
            K::StackedArea => 11,
            K::PercentArea => 12,
            K::Pie => 13,
            K::Doughnut => 14,
            K::Scatter => 15,
            K::Bubble => 16,
            K::Radar => 17,
            K::RadarMarkers => 18,
            K::FilledRadar => 19,
            K::Stock => 20,
            K::Surface => 21,
            K::Histogram => 22,
            K::Pareto => 23,
            K::BoxWhisker => 24,
            K::Waterfall => 25,
            K::Funnel => 26,
            K::Treemap => 27,
            K::Sunburst => 28,
            K::RegionMap => 29,
            K::Combo => 30,
        }
    }

    #[test]
    fn all_lists_every_chart_type() {
        for (i, k) in ALL.iter().enumerate() {
            assert_eq!(position(*k), i, "{k:?}");
        }
    }

    #[test]
    fn every_chart_type_has_a_sample_inside_its_box() {
        for k in ALL {
            let s = sample(k);
            assert!(!s.is_empty(), "{k:?}");
            for p in s.iter().flat_map(|p| p.points()) {
                assert!(p.iter().all(|v| v.is_finite() && (-1e-4..=1.0001).contains(v)), "{k:?}: {p:?}");
            }
        }
    }

    #[test]
    fn the_main_types_look_different_from_each_other() {
        let main = ChartType::MAIN;
        for (i, a) in main.iter().enumerate() {
            for b in main.iter().skip(i + 1) {
                assert_ne!(sample(*a), sample(*b), "{a:?} and {b:?} share a sample");
            }
        }
    }
}
