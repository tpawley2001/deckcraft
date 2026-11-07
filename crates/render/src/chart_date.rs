//! A date category axis (`c:dateAx`, ECMA-376 Part 1 §21.2.2.39) with date-serial categories is
//! a time scale, as PowerPoint draws it: the axis runs from the first date to one base unit past
//! the last, each point sits in the middle of its base unit (day, month or year), and the labels
//! step by a major time unit rather than one per point.

use deckcraft_model::Chart;
use deckcraft_model::chart::{ChartType, TimeUnit};
use deckcraft_model::numfmt::{date_serial, serial_date};

/// The largest serial with a date (9999-12-31) in the 1900 date system.
const MAX_SERIAL: f64 = 2_958_466.0;
/// The 1904 date system starts this many days after the 1900 one.
const DATE1904_OFFSET: i64 = 1462;
/// Labels a date axis may have: a hostile major unit cannot make millions of them.
const MAX_TICKS: i64 = 1000;

/// A date axis' base-unit layout of the categories.
pub(crate) struct DateAxisLayout {
    base: TimeUnit,
    /// The first date's base-unit index and its serial (1900 system).
    first: i64,
    start: i64,
    /// Base units the axis covers: first date to last, inclusive.
    pub(crate) units: usize,
    /// Each category's base-unit offset from the first date.
    pos: Vec<f64>,
}

/// A major tick: its base-unit offset from the first date, and its label.
#[derive(Debug, PartialEq)]
pub(crate) struct DateTick {
    pub(crate) pos: f64,
    pub(crate) label: String,
}

/// The base-unit index of a serial: the day, the month (counted from year 0) or the year.
fn unit_index(base: TimeUnit, serial: i64) -> i64 {
    match base {
        TimeUnit::Days => serial,
        TimeUnit::Months => {
            let (y, m, _) = serial_date(serial);
            y * 12 + i64::from(m) - 1
        }
        TimeUnit::Years => serial_date(serial).0,
    }
}

/// Approximate days in a unit, to compare steps in different units.
fn unit_days(u: TimeUnit) -> f64 {
    match u {
        TimeUnit::Days => 1.0,
        TimeUnit::Months => 30.4375,
        TimeUnit::Years => 365.25,
    }
}

fn rank(u: TimeUnit) -> u8 {
    match u {
        TimeUnit::Days => 0,
        TimeUnit::Months => 1,
        TimeUnit::Years => 2,
    }
}

/// The serial of the first of month `months` (counted from year 0), on `day` or the month's last
/// day when it is shorter.
fn month_serial(months: i64, day: u32) -> i64 {
    let (y, m) = (months.div_euclid(12), months.rem_euclid(12) as u32 + 1);
    let first = date_serial(y, m, 1);
    let next = if m == 12 { date_serial(y + 1, 1, 1) } else { date_serial(y, m + 1, 1) };
    let len = (next - first).max(1);
    first + (i64::from(day.max(1)) - 1).min(len - 1)
}

impl DateAxisLayout {
    /// The layout when `c` has a date axis, draws its categories along it (2-D line, area, column
    /// and bar charts) and every non-empty category is a date serial; `None` keeps the text axis.
    pub(crate) fn of(c: &Chart) -> Option<Self> {
        let axis = c.cat_date_axis.as_ref()?;
        let kinds_ok = |k: ChartType| {
            matches!(
                k,
                ChartType::Column
                    | ChartType::StackedColumn
                    | ChartType::PercentColumn
                    | ChartType::Bar
                    | ChartType::StackedBar
                    | ChartType::PercentBar
                    | ChartType::Line
                    | ChartType::LineMarkers
                    | ChartType::StackedLine
                    | ChartType::PercentLine
                    | ChartType::Area
                    | ChartType::StackedArea
                    | ChartType::PercentArea
            )
        };
        let ok = if c.kind == ChartType::Combo { c.series.iter().all(|s| kinds_ok(c.series_kind(s))) } else { kinds_ok(c.kind) };
        if !ok || c.view3d.is_some() {
            return None;
        }
        let offset = if c.date1904 { DATE1904_OFFSET } else { 0 };
        let mut serials = Vec::with_capacity(c.categories.len());
        for t in &c.categories {
            let t = t.trim();
            if t.is_empty() {
                serials.push(None);
                continue;
            }
            let v = t.parse::<f64>().ok()?.floor();
            if !(0.0..MAX_SERIAL - DATE1904_OFFSET as f64).contains(&v) {
                return None;
            }
            serials.push(Some(v as i64 + offset));
        }
        let base = axis.base_time_unit.unwrap_or(TimeUnit::Days);
        let idx: Vec<Option<i64>> = serials.iter().map(|s| s.map(|s| unit_index(base, s))).collect();
        let first = idx.iter().flatten().copied().min()?;
        let last = idx.iter().flatten().copied().max()?;
        let start = serials.iter().flatten().copied().min()?;
        let units = usize::try_from(last - first + 1).ok()?;
        let pos = idx.iter().map(|i| i.map_or(0.0, |i| (i - first) as f64)).collect();
        Some(Self { base, first, start, units, pos })
    }

    /// Category `i`'s base-unit offset from the first date (0 for a blank or missing category).
    pub(crate) fn pos(&self, i: usize) -> f64 {
        self.pos.get(i).copied().unwrap_or(0.0)
    }

    /// The major unit: the file's, else the smallest of days {1, 2, 7, 14}, months {1, 2, 3, 6}
    /// and years {1, 2, 5, 10, 20, 50, ...}, in the base unit or coarser, whose spacing at
    /// `unit_pt` points per base unit is wider than the widest label.
    pub(crate) fn major(&self, c: &Chart, unit_pt: f64, widest: f64) -> (TimeUnit, i64) {
        let axis = c.cat_date_axis.as_ref();
        if let Some(n) = axis.and_then(|a| a.major_unit).filter(|n| n.is_finite() && *n >= 0.5) {
            let unit = axis.and_then(|a| a.major_time_unit).filter(|u| rank(*u) >= rank(self.base)).unwrap_or(self.base);
            return (unit, n.round().min(1e6) as i64);
        }
        let mut candidates: Vec<(TimeUnit, i64)> = [(TimeUnit::Days, 1), (TimeUnit::Days, 2), (TimeUnit::Days, 7), (TimeUnit::Days, 14)].into();
        candidates.extend([1, 2, 3, 6].map(|n| (TimeUnit::Months, n)));
        let mut y = 1;
        while y <= 10_000 {
            candidates.extend([1, 2, 5].map(|n| (TimeUnit::Years, n * y)));
            y *= 10;
        }
        candidates
            .into_iter()
            .filter(|(u, _)| rank(*u) >= rank(self.base))
            .find(|(u, n)| unit_days(*u) * *n as f64 / unit_days(self.base) * unit_pt > widest)
            .unwrap_or((TimeUnit::Years, 10_000))
    }

    /// The major ticks every `step` `unit`s from the first date, labelled with the category format.
    pub(crate) fn ticks(&self, c: &Chart, (unit, step): (TimeUnit, i64)) -> Vec<DateTick> {
        let step = step.max(1);
        let (y0, m0, d0) = serial_date(self.start);
        let months0 = y0 * 12 + i64::from(m0) - 1;
        // Ticks on a month or year step fall on the first's day of the month, or the 1st when
        // the base unit is coarser than days.
        let day = if self.base == TimeUnit::Days { d0 } else { 1 };
        let mut out = vec![];
        for k in 0..MAX_TICKS {
            let Some(n) = k.checked_mul(step) else { break };
            let serial = match unit {
                TimeUnit::Days => self.start.saturating_add(n),
                TimeUnit::Months => month_serial(months0.saturating_add(n), day),
                TimeUnit::Years => {
                    let month = if self.base == TimeUnit::Years { 0 } else { i64::from(m0) - 1 };
                    month_serial(y0.saturating_add(n).saturating_mul(12).saturating_add(month), day)
                }
            };
            if serial as f64 >= MAX_SERIAL {
                break;
            }
            let pos = unit_index(self.base, serial) - self.first;
            if pos < 0 || pos as f64 >= self.units as f64 {
                break;
            }
            out.push(DateTick { pos: pos as f64, label: label(c, serial) });
        }
        out
    }
}

/// A serial (1900 system) as the chart labels its categories.
fn label(c: &Chart, serial: i64) -> String {
    let own = if c.date1904 { serial - DATE1904_OFFSET } else { serial };
    match c.category_format.as_deref().filter(|f| deckcraft_model::numfmt::is_date_format(f)) {
        Some(code) => deckcraft_model::numfmt::format(code, serial as f64, c.lang.as_deref()),
        None => own.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deckcraft_model::chart::DateAxis;

    fn chart(cats: &[&str], base: Option<TimeUnit>) -> Chart {
        let mut c = Chart::sample(ChartType::Line);
        c.categories = cats.iter().map(|s| (*s).to_string()).collect();
        c.category_format = Some("m/d/yy".into());
        c.cat_date_axis = Some(DateAxis { base_time_unit: base, auto: Some(true), ..Default::default() });
        c
    }

    /// The measured PowerPoint chart: seven dates over 50 days, 529.45 pt of plot.
    const MEASURED: [&str; 7] = ["25204", "25205", "25215", "25223", "25233", "25244", "25254"];

    #[test]
    fn points_sit_in_the_middle_of_their_day() {
        let c = chart(&MEASURED, None);
        let l = DateAxisLayout::of(&c).unwrap();
        assert_eq!(l.units, 51);
        let unit = 529.45 / 51.0;
        let want = [66.45, 76.80, 180.60, 263.64, 367.56, 481.68, 585.51];
        for (i, w) in want.iter().enumerate() {
            let x = 61.26 + (l.pos(i) + 0.5) * unit;
            assert!((x - w).abs() < 0.1, "point {i}: {x} vs {w}");
        }
    }

    #[test]
    fn automatic_major_unit_is_seven_days_for_wide_labels() {
        let c = chart(&MEASURED, None);
        let l = DateAxisLayout::of(&c).unwrap();
        let unit = 529.45 / 51.0;
        let major = l.major(&c, unit, 59.5);
        assert_eq!(major, (TimeUnit::Days, 7));
        // Narrow labels fit every other day, tiny ones every day.
        assert_eq!(l.major(&c, unit, 15.0), (TimeUnit::Days, 2));
        assert_eq!(l.major(&c, unit, 5.0), (TimeUnit::Days, 1));
        let ticks = l.ticks(&c, major);
        let labels: Vec<&str> = ticks.iter().map(|t| t.label.as_str()).collect();
        assert_eq!(labels, ["1/1/69", "1/8/69", "1/15/69", "1/22/69", "1/29/69", "2/5/69", "2/12/69", "2/19/69"]);
        // Each label is centred on the middle of its day.
        let centre = |t: &DateTick| 61.26 + (t.pos + 0.5) * unit;
        assert!((centre(&ticks[0]) - 66.46).abs() < 0.1);
        assert!((centre(&ticks[1]) - 139.13).abs() < 0.1);
    }

    #[test]
    fn explicit_major_unit_wins() {
        let mut c = chart(&MEASURED, None);
        if let Some(a) = c.cat_date_axis.as_mut() {
            a.major_unit = Some(1.0);
            a.major_time_unit = Some(TimeUnit::Months);
        }
        let l = DateAxisLayout::of(&c).unwrap();
        let major = l.major(&c, 10.0, 59.5);
        assert_eq!(major, (TimeUnit::Months, 1));
        let ticks = l.ticks(&c, major);
        assert_eq!(ticks, vec![DateTick { pos: 0.0, label: "1/1/69".into() }, DateTick { pos: 31.0, label: "2/1/69".into() }]);
    }

    #[test]
    fn month_base_shares_a_slot_per_month() {
        // 1/1/69, 1/20/69, 3/5/69.
        let c = chart(&["25204", "25223", "25267"], Some(TimeUnit::Months));
        let l = DateAxisLayout::of(&c).unwrap();
        assert_eq!(l.units, 3);
        assert_eq!([l.pos(0), l.pos(1), l.pos(2)], [0.0, 0.0, 2.0]);
        let ticks = l.ticks(&c, (TimeUnit::Months, 1));
        let labels: Vec<&str> = ticks.iter().map(|t| t.label.as_str()).collect();
        assert_eq!(labels, ["1/1/69", "2/1/69", "3/1/69"]);
    }

    #[test]
    fn text_or_hostile_categories_keep_the_text_axis() {
        assert!(DateAxisLayout::of(&chart(&["North", "25204"], None)).is_none());
        assert!(DateAxisLayout::of(&chart(&["1e300", "25204"], None)).is_none());
        assert!(DateAxisLayout::of(&chart(&["NaN"], None)).is_none());
        assert!(DateAxisLayout::of(&chart(&[], None)).is_none());
        let mut c = chart(&["25204"], None);
        c.cat_date_axis = None;
        assert!(DateAxisLayout::of(&c).is_none());
    }

    #[test]
    fn a_huge_span_and_tiny_major_unit_stay_bounded() {
        let mut c = chart(&["1", "2950000"], None);
        if let Some(a) = c.cat_date_axis.as_mut() {
            a.major_unit = Some(1.0);
        }
        let l = DateAxisLayout::of(&c).unwrap();
        let major = l.major(&c, 0.0001, 50.0);
        assert!(l.ticks(&c, major).len() <= MAX_TICKS as usize);
        let a = chart(&["1", "2950000"], None);
        let auto = DateAxisLayout::of(&a).unwrap();
        let ticks = auto.ticks(&a, auto.major(&a, 0.0001, 50.0));
        assert!(!ticks.is_empty() && ticks.len() <= MAX_TICKS as usize);
    }
}
