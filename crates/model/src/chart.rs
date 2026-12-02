//! Charts: an embedded data grid plus type and element options.

use serde::{Deserialize, Serialize};

use crate::style::{ColorRef, Fill, Line};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChartType {
    #[default]
    Column,
    StackedColumn,
    PercentColumn,
    Bar,
    StackedBar,
    PercentBar,
    Line,
    LineMarkers,
    StackedLine,
    PercentLine,
    Area,
    StackedArea,
    PercentArea,
    Pie,
    Doughnut,
    Scatter,
    Bubble,
    Radar,
    /// A radar chart whose plot group reads `c:radarStyle val="marker"` (lines with markers):
    /// drawn as [`ChartType::Radar`] with the automatic markers at every point.
    RadarMarkers,
    FilledRadar,
    Stock,
    Surface,
    Histogram,
    Pareto,
    BoxWhisker,
    Waterfall,
    Funnel,
    Treemap,
    Sunburst,
    /// A filled (choropleth) map of regions coloured by value, kept and drawn from its data; it
    /// is not offered in the chart menus (PowerPoint needs an online map service to make one).
    RegionMap,
    Combo,
}

impl ChartType {
    /// The Office 2016 (`chartEx`) types, offered after [`ChartType::MAIN`] in chart menus.
    pub const OFFICE_2016: [ChartType; 7] = [
        ChartType::Waterfall,
        ChartType::Funnel,
        ChartType::Histogram,
        ChartType::Pareto,
        ChartType::BoxWhisker,
        ChartType::Treemap,
        ChartType::Sunburst,
    ];

    /// Whether the type is saved as a `chartEx` part (with a plain chart as the fallback).
    pub fn is_chartex(self) -> bool {
        Self::OFFICE_2016.contains(&self) || self == ChartType::RegionMap
    }

    pub const MAIN: [ChartType; 12] = [
        ChartType::Column,
        ChartType::Bar,
        ChartType::Line,
        ChartType::Area,
        ChartType::Pie,
        ChartType::Doughnut,
        ChartType::Scatter,
        ChartType::Radar,
        ChartType::Waterfall,
        ChartType::Funnel,
        ChartType::Histogram,
        ChartType::Treemap,
    ];
    pub fn label(self) -> &'static str {
        match self {
            ChartType::Column => "Clustered Column",
            ChartType::StackedColumn => "Stacked Column",
            ChartType::PercentColumn => "100% Stacked Column",
            ChartType::Bar => "Clustered Bar",
            ChartType::StackedBar => "Stacked Bar",
            ChartType::PercentBar => "100% Stacked Bar",
            ChartType::Line => "Line",
            ChartType::LineMarkers => "Line with Markers",
            ChartType::StackedLine => "Stacked Line",
            ChartType::PercentLine => "100% Stacked Line",
            ChartType::Area => "Area",
            ChartType::StackedArea => "Stacked Area",
            ChartType::PercentArea => "100% Stacked Area",
            ChartType::Pie => "Pie",
            ChartType::Doughnut => "Doughnut",
            ChartType::Scatter => "Scatter",
            ChartType::Bubble => "Bubble",
            ChartType::Radar => "Radar",
            ChartType::RadarMarkers => "Radar with Markers",
            ChartType::FilledRadar => "Filled Radar",
            ChartType::Stock => "Stock",
            ChartType::Surface => "Surface",
            ChartType::Histogram => "Histogram",
            ChartType::Pareto => "Pareto",
            ChartType::BoxWhisker => "Box and Whisker",
            ChartType::Waterfall => "Waterfall",
            ChartType::Funnel => "Funnel",
            ChartType::Treemap => "Treemap",
            ChartType::Sunburst => "Sunburst",
            ChartType::RegionMap => "Map",
            ChartType::Combo => "Combo",
        }
    }
    pub fn is_bar_like(self) -> bool {
        matches!(
            self,
            ChartType::Column
                | ChartType::StackedColumn
                | ChartType::PercentColumn
                | ChartType::Bar
                | ChartType::StackedBar
                | ChartType::PercentBar
                | ChartType::Histogram
                | ChartType::Pareto
                | ChartType::Waterfall
        )
    }
    pub fn horizontal(self) -> bool {
        matches!(self, ChartType::Bar | ChartType::StackedBar | ChartType::PercentBar | ChartType::Funnel)
    }
    pub fn stacked(self) -> bool {
        matches!(
            self,
            ChartType::StackedColumn
                | ChartType::StackedBar
                | ChartType::StackedLine
                | ChartType::StackedArea
                | ChartType::PercentLine
                | ChartType::PercentArea
                | ChartType::PercentColumn
                | ChartType::PercentBar
        )
    }
    pub fn percent(self) -> bool {
        matches!(self, ChartType::PercentColumn | ChartType::PercentBar | ChartType::PercentLine | ChartType::PercentArea)
    }
}

/// `c:trendlineType`: the six trendlines DrawingML charts store.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrendlineType {
    Exp,
    #[default]
    Linear,
    Log,
    MovingAvg,
    Poly,
    Power,
}

impl TrendlineType {
    pub fn xml(self) -> &'static str {
        match self {
            TrendlineType::Exp => "exp",
            TrendlineType::Linear => "linear",
            TrendlineType::Log => "log",
            TrendlineType::MovingAvg => "movingAvg",
            TrendlineType::Poly => "poly",
            TrendlineType::Power => "power",
        }
    }
    pub fn from_xml(s: &str) -> Option<Self> {
        Some(match s {
            "exp" => TrendlineType::Exp,
            "linear" => TrendlineType::Linear,
            "log" => TrendlineType::Log,
            "movingAvg" => TrendlineType::MovingAvg,
            "poly" => TrendlineType::Poly,
            "power" => TrendlineType::Power,
            _ => return None,
        })
    }
}

/// One `c:trendline` on a series. Polynomials use `order` (2–6); moving averages use `period`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Trendline {
    pub kind: TrendlineType,
    /// `c:name`, when the file sets one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Polynomial order (`c:order`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<u32>,
    /// Moving-average period (`c:period`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub period: Option<u32>,
    /// Forecast forward and backward, in category units (`c:forward`, `c:backward`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forward: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backward: Option<f64>,
    /// Cross the value axis at this value (`c:intercept`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub intercept: Option<f64>,
    /// Show the equation (`c:dispEq`).
    pub disp_eq: bool,
    /// Show R² (`c:dispRSqr`).
    pub disp_r_sqr: bool,
}

impl Default for Trendline {
    fn default() -> Self {
        Trendline {
            kind: TrendlineType::Linear,
            name: None,
            order: None,
            period: None,
            forward: None,
            backward: None,
            intercept: None,
            disp_eq: false,
            disp_r_sqr: false,
        }
    }
}

/// One point's marker (`c:dPt/c:marker`, ECMA-376 §21.2.2.52): each field set overrides the series'.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PointMarker {
    /// `c:symbol`; "none" hides this point's marker.
    pub symbol: Option<String>,
    /// `c:size`, in points.
    pub size: Option<f64>,
    /// `c:spPr` fill.
    pub fill: Option<Fill>,
    /// `c:spPr/a:ln`.
    pub line: Option<Line>,
}

/// A data label position (`ST_DLblPos`, ECMA-376 Part 1 §21.2.3.11).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LabelPos {
    /// `bestFit`: the application chooses (pie charts).
    BestFit,
    /// `b`: below the point.
    Bottom,
    /// `ctr`: centred on the point (or inside the bar or slice).
    Center,
    /// `inBase`: inside a bar, at its base.
    InBase,
    /// `inEnd`: inside a bar or slice, at its end.
    InEnd,
    /// `l`: left of the point.
    Left,
    /// `outEnd`: outside a bar or slice, past its end.
    OutEnd,
    /// `r`: right of the point (scatter and bubble charts' default).
    Right,
    /// `t`: above the point.
    Top,
}

/// One point's data label override (`c:dLbl`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PointLabel {
    /// `c:dLblPos`; None: the series'.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pos: Option<LabelPos>,
    /// `c:delete val="1"`: this point has no label.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
    /// `c:layout/c:manualLayout` x, y in factor mode: the label's offset from its automatic
    /// position as a fraction of the chart frame's width and height (ECMA-376 Part 1, 21.2.2.95).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<[f64; 2]>,
    /// `c:tx/c:rich`: the label's own text (ECMA-376 Part 1, 21.2.2.215), drawn instead of the
    /// automatic label; empty: the automatic text.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub text: Vec<LabelPiece>,
}

/// One piece of a data label's own text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LabelPiece {
    /// Literal text; `"\n"` separates paragraphs and line breaks.
    Text(String),
    /// An `a:fld` of type `kind` (`VALUE`, `CATEGORYNAME`, `SERIESNAME`, `PERCENTAGE`, ...) with
    /// its cached text.
    Field { kind: String, cached: String },
}

/// The automatic parts a data label's fields resolve to, already formatted.
#[derive(Clone, Copy, Debug, Default)]
pub struct LabelFieldValues<'a> {
    pub value: &'a str,
    pub category: &'a str,
    pub series: &'a str,
    pub percent: &'a str,
}

impl PointLabel {
    /// The label's own text with its fields resolved from `parts` (other field kinds show their
    /// cached text); `None` when the label has no text of its own.
    pub fn resolved_text(&self, parts: &LabelFieldValues<'_>) -> Option<String> {
        if self.text.is_empty() {
            return None;
        }
        let mut out = String::new();
        for piece in &self.text {
            match piece {
                LabelPiece::Text(t) => out.push_str(t),
                LabelPiece::Field { kind, cached } => out.push_str(match kind.as_str() {
                    "VALUE" => parts.value,
                    "CATEGORYNAME" => parts.category,
                    "SERIESNAME" => parts.series,
                    "PERCENTAGE" => parts.percent,
                    _ => cached,
                }),
            }
        }
        Some(out)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Series {
    pub name: String,
    pub values: Vec<Option<f64>>,
    /// X values for scatter/bubble.
    pub x_values: Vec<Option<f64>>,
    pub sizes: Vec<Option<f64>>,
    pub fill: Option<Fill>,
    pub line: Option<Line>,
    /// Per-point fill overrides (pie slices).
    pub point_fills: Vec<(usize, Fill)>,
    /// Slice offset as a percentage of the pie radius (`c:explosion`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explosion: Option<u32>,
    /// Per-point offsets; an explicit zero overrides the series offset.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub point_explosion: Vec<(usize, u32)>,
    pub data_labels: Option<bool>,
    /// The parts this series' own `c:dLbls` shows (series name, category, value, percentage) and
    /// their separator; `None`: the plot group's ([`Chart::label_parts`]) apply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_parts: Option<LabelParts>,
    pub smooth: bool,
    /// Marker symbol; scatter series retain "none" to distinguish hidden markers from defaults.
    pub marker: Option<String>,
    /// Marker size in points (`c:size`, 2..=72); None = the automatic size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marker_size: Option<f64>,
    /// Marker interior (`c:marker/c:spPr` fill); None = the series colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marker_fill: Option<Fill>,
    /// Marker outline (`c:marker/c:spPr/a:ln`); None = the automatic outline.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marker_line: Option<Line>,
    /// The series' data label position (`c:dLbls/c:dLblPos`, ECMA-376 Part 1 §21.2.2.48); None: the chart type's default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_pos: Option<LabelPos>,
    /// Per-point data label overrides (`c:dLbls/c:dLbl`, §21.2.2.47), by point index.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub point_labels: Vec<(usize, PointLabel)>,
    /// The data labels' own text properties (`c:dLbls/c:txPr`, ECMA-376 Part 1 §21.2.2.216): the
    /// series' `c:dLbls`, else the plot group's. Default: the chart's automatic label text.
    #[serde(skip_serializing_if = "AxisLabelText::is_default")]
    pub label_text: AxisLabelText,
    /// Per-point marker overrides (`c:dPt/c:marker`), by point index.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub point_markers: Vec<(usize, PointMarker)>,
    /// Combo charts: this series' own type.
    pub kind: Option<ChartType>,
    pub secondary_axis: bool,
    /// The number format of the series' data labels (Excel code): the labels' own, else the
    /// source data's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number_format: Option<String>,
    /// `number_format` is the labels' own (`c:dLbls/c:numFmt`, not source linked) rather than the
    /// source data's: it then wins over the points' own formats.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub label_format_explicit: bool,
    /// Cached points' own number formats (`c:pt/@formatCode`, ECMA-376 Part 1 §21.2.2.150): point index, code.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub point_formats: Vec<(usize, String)>,
    /// Trendlines (`c:trendline`), in file order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub trendlines: Vec<Trendline>,
    /// `c:errBars` on the values (y bars; a bar chart's run along its value axis).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_bars: Option<ErrorBars>,
}

/// What a data label shows (`c:dLbls`: `c:showSerName`, `c:showCatName`, `c:showVal`,
/// `c:showPercent`, `c:separator`; ECMA-376 Part 1 §21.2.2).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LabelParts {
    pub series_name: bool,
    pub category: bool,
    pub value: bool,
    pub percent: bool,
    /// The text between the parts; `None`: a line break on pies and doughnuts, else ", ".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub separator: Option<String>,
}

impl LabelParts {
    /// Does the label show anything?
    pub fn any(&self) -> bool {
        self.series_name || self.category || self.value || self.percent
    }
}

/// Error bars (`c:errBars`): how far each point's bar reaches below and above it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ErrorBars {
    /// `both`, `plus` or `minus`.
    pub bar_type: String,
    /// `fixedVal`, `percentage`, `stdDev`, `stdErr` or `cust`.
    pub val_type: String,
    pub value: f64,
    /// `cust`: the per-point plus and minus amounts.
    pub plus: Vec<Option<f64>>,
    pub minus: Vec<Option<f64>>,
    pub end_cap: bool,
}

impl Default for ErrorBars {
    fn default() -> Self {
        ErrorBars { bar_type: "both".into(), val_type: "fixedVal".into(), value: 1.0, plus: vec![], minus: vec![], end_cap: true }
    }
}

/// Count, mean and sample standard deviation of a series' finite values (for error bars).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SeriesStats {
    pub n: f64,
    pub mean: f64,
    pub sd: f64,
}

impl SeriesStats {
    pub fn of(values: &[Option<f64>]) -> Self {
        let vals = || values.iter().flatten().copied().filter(|v| v.is_finite());
        let n = vals().count() as f64;
        let mean = vals().sum::<f64>() / n.max(1.0);
        let sd = if n > 1.0 { (vals().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt() } else { 0.0 };
        SeriesStats { n, mean, sd }
    }
}

impl ErrorBars {
    /// Where point `i` (value `v`) of a series with `values` has its bar: (low, high) in data units.
    /// Standard deviation bars stand around the series' mean, as Excel draws them; the others
    /// around the point. `None` for an amount that isn't a finite number.
    pub fn range(&self, values: &[Option<f64>], i: usize, v: f64) -> Option<(f64, f64)> {
        self.range_in(&SeriesStats::of(values), i, v)
    }

    /// [`ErrorBars::range`] with the series' statistics worked out once ([`SeriesStats::of`]), so
    /// drawing every point of a long series stays linear.
    pub fn range_in(&self, stats: &SeriesStats, i: usize, v: f64) -> Option<(f64, f64)> {
        let SeriesStats { n, mean, sd } = *stats;
        let (centre, minus, plus) = match self.val_type.as_str() {
            "percentage" => (v, (v * self.value / 100.0).abs(), (v * self.value / 100.0).abs()),
            "stdDev" => (mean, sd * self.value, sd * self.value),
            "stdErr" => (v, sd / n.max(1.0).sqrt(), sd / n.max(1.0).sqrt()),
            "cust" => (v, self.minus.get(i).copied().flatten().unwrap_or(0.0), self.plus.get(i).copied().flatten().unwrap_or(0.0)),
            _ => (v, self.value, self.value),
        };
        let (lo, hi) = match self.bar_type.as_str() {
            "plus" => (centre, centre + plus),
            "minus" => (centre - minus, centre),
            _ => (centre - minus, centre + plus),
        };
        (lo.is_finite() && hi.is_finite()).then_some((lo, hi))
    }
}

/// Text sizes in points a chart style part (`cs:chartStyle`) gives its elements (`cs:defRPr@sz`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StyleTextSizes {
    pub title: Option<f64>,
    pub legend: Option<f64>,
    pub data_label: Option<f64>,
    pub category_axis: Option<f64>,
    pub value_axis: Option<f64>,
}

impl StyleTextSizes {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The size of the axis labels and legend: the value axis', else the category axis', else the
    /// legend's.
    pub fn labels(&self) -> Option<f64> {
        self.value_axis.or(self.category_axis).or(self.legend)
    }
}

/// A chart-local theme part. Original XML retains unmodelled fonts and effects exactly.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartThemeOverride {
    pub colors: Option<deckcraft_color::ColorScheme>,
    pub raw: Vec<u8>,
}

/// Default tick-label text properties from an axis's `c:txPr`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AxisLabelText {
    /// Degrees clockwise on screen, limited to -90..90 for axis labels.
    pub rotation: Option<f64>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub typeface: Option<String>,
    pub size: Option<f64>,
    pub color: Option<ColorRef>,
}

impl AxisLabelText {
    fn is_default(&self) -> bool {
        self == &Self::default()
    }
}

/// A time unit of a date axis (ST_TimeUnit, ECMA-376 Part 1 §21.2.3.48).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TimeUnit {
    Days,
    Months,
    Years,
}

impl TimeUnit {
    /// The unit for an ST_TimeUnit value (`days`, `months`, `years`).
    pub fn from_ooxml(s: &str) -> Option<Self> {
        match s {
            "days" => Some(Self::Days),
            "months" => Some(Self::Months),
            "years" => Some(Self::Years),
            _ => None,
        }
    }

    /// The ST_TimeUnit value for this unit.
    pub fn as_ooxml(self) -> &'static str {
        match self {
            Self::Days => "days",
            Self::Months => "months",
            Self::Years => "years",
        }
    }
}

/// The date-specific settings of a date category axis (`c:dateAx`); `None` fields are automatic.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DateAxis {
    pub base_time_unit: Option<TimeUnit>,
    pub major_unit: Option<f64>,
    pub major_time_unit: Option<TimeUnit>,
    pub minor_unit: Option<f64>,
    pub minor_time_unit: Option<TimeUnit>,
    pub auto: Option<bool>,
    pub lbl_offset: Option<u32>,
}

/// A combo chart's horizontal secondary value axis (ECMA-376 Part 1, 21.2.2.226 `c:valAx`): the x
/// axis of its scatter series on the secondary axes. `None` bounds and unit are automatic.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SecondaryXAxis {
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub major: Option<f64>,
    /// No labels (`c:delete`, or `c:tickLblPos val="none"`).
    pub hidden: bool,
    /// The axis sits above the plot (`axPos="t"`), else below it.
    pub top: bool,
}

/// A manually placed plot area (ECMA-376 Part 1, 21.2.2.95 `c:manualLayout`): its left and top
/// edges and its width and height, each a fraction of the chart frame.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualLayout {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// What the rectangle bounds (21.2.2.97 `c:layoutTarget`).
    pub target: ManualLayoutTarget,
}

/// `c:layoutTarget`: `inner` is the plot inside its axes (tick labels and axis titles sit outside
/// it); `outer` (the default) includes the tick labels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ManualLayoutTarget {
    #[default]
    Outer,
    Inner,
}

impl ManualLayout {
    /// Every value finite, the size positive and the rectangle inside the frame.
    pub fn is_valid(self) -> bool {
        [self.x, self.y, self.width, self.height].into_iter().all(|v| v.is_finite() && (0.0..=1.0).contains(&v))
            && self.x + self.width <= 1.0
            && self.y + self.height <= 1.0
            && self.width > 0.0
            && self.height > 0.0
    }
}

/// `ST_DisplayBlanksAs` (ECMA-376 Part 1 §21.2.3.11): how a series point without a value is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DispBlanks {
    /// The line breaks at the point; nothing is drawn for it.
    Gap,
    /// The line joins the points either side.
    Span,
    /// The point is drawn as the value 0.
    Zero,
}

impl DispBlanks {
    /// The `ST_DisplayBlanksAs` value; `None` for an unknown one.
    pub fn parse(v: &str) -> Option<Self> {
        match v {
            "gap" => Some(DispBlanks::Gap),
            "span" => Some(DispBlanks::Span),
            "zero" => Some(DispBlanks::Zero),
            _ => None,
        }
    }

    /// The `ST_DisplayBlanksAs` value.
    pub fn as_str(self) -> &'static str {
        match self {
            DispBlanks::Gap => "gap",
            DispBlanks::Span => "span",
            DispBlanks::Zero => "zero",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Chart {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme_override: Option<ChartThemeOverride>,
    pub kind: ChartType,
    pub title: Option<String>,
    pub categories: Vec<String>,
    pub series: Vec<Series>,
    /// Additional plotted extent for a derived rendering frame, independent of fixed axis bounds.
    #[serde(skip)]
    pub frame_value_extent: Option<(f64, f64)>,
    pub legend: Option<String>,
    /// `c:legend/c:overlay`: the legend is drawn over the plot instead of shrinking it.
    pub legend_overlay: bool,
    /// `c:plotArea/c:layout/c:manualLayout` in edge mode: the plot's rectangle as fractions of the
    /// chart frame; `None`: the automatic layout.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manual_layout: Option<ManualLayout>,
    /// `c:title/c:layout/c:manualLayout` in edge mode: the title box's left and top as fractions of
    /// the chart frame's width and height (the box keeps its automatic size); `None`: the automatic
    /// position.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_position: Option<(f64, f64)>,
    /// `c:legend/c:legendEntry`: entries whose text has its own size, weight or colour, over
    /// the legend's.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub legend_entries: Vec<LegendEntry>,
    /// Text size in points of the axis labels and legend (from their `c:txPr`, else the chart's);
    /// `None`: the file gives none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_size: Option<f64>,
    #[serde(skip_serializing_if = "AxisLabelText::is_default")]
    pub cat_label_text: AxisLabelText,
    #[serde(skip_serializing_if = "AxisLabelText::is_default")]
    pub val_label_text: AxisLabelText,
    /// Title text size in points (its rich text or `c:txPr`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_size: Option<f64>,
    /// The whole chart's text size in points (`c:chartSpace/c:txPr`), which a title without a
    /// size of its own is drawn 1.2 times; `None`: the file gives none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chart_text_size: Option<f64>,
    /// `c:dispBlanksAs` (ECMA-376 Part 1 §21.2.2.42): how a point without a value is drawn;
    /// `None`: the file gives none and the chart type's default applies
    /// ([`Chart::blanks_for`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disp_blanks: Option<DispBlanks>,
    /// Whether the title is bold (`b` on its first run, else on its paragraph defaults); `None`:
    /// the file says nothing and the title is drawn bold (an Office 2016 chart's title is regular
    /// then, so its reader always sets this).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_bold: Option<bool>,
    /// Whether the title is italic (`i` on its first run, else on its paragraph defaults); `None`:
    /// the file says nothing (upright).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_italic: Option<bool>,
    /// The legend's own text size in points (`c:legend/c:txPr`, ECMA-376 Part 1 §21.2.2.93);
    /// `None`: the legend sets none and is drawn at [`Chart::text_size`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legend_text_size: Option<f64>,
    /// `c:legend/c:layout/c:manualLayout` in edge mode (ECMA-376 Part 1 §21.2.2.95): the legend's
    /// box as fractions of the chart frame (`target` unused); `None`: the automatic place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legend_layout: Option<ManualLayout>,
    pub data_labels: bool,
    /// The parts the plot group's `c:dLbls` shows and their separator; `None`: the value only,
    /// when [`Chart::data_labels`] is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_parts: Option<LabelParts>,
    pub gridlines: bool,
    /// `c:minorGridlines` on the value axis: five to a major unit, between the major ones.
    pub minor_gridlines: bool,
    /// The file's own line for the major gridlines (`c:majorGridlines/c:spPr/a:ln`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gridline_line: Option<Line>,
    /// The file's own line for the minor gridlines.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minor_gridline_line: Option<Line>,
    /// `c:majorGridlines` on the category axis (or a scatter chart's X value axis), ECMA-376
    /// Part 1 §21.2.2.100: lines across the plot at the category boundaries (at the X ticks of a
    /// scatter chart); vertical, or horizontal on a horizontal bar chart.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cat_gridlines: bool,
    /// `c:minorGridlines` on that axis (§21.2.2.111).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cat_minor_gridlines: bool,
    /// The file's own line for the category axis' major gridlines.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cat_gridline_line: Option<Line>,
    /// The file's own line for the category axis' minor gridlines.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cat_minor_gridline_line: Option<Line>,
    /// The value axis' `c:crossBetween val="midCat"` on a category chart: its category axis
    /// crosses at the category centres, so the category gridlines run through them.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cat_cross_mid: bool,
    /// The file's own category axis line (`c:catAx/c:spPr/a:ln`; `a:noFill`: no line).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cat_axis_line: Option<Line>,
    /// The file's own value axis line (`c:valAx/c:spPr/a:ln`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub val_axis_line: Option<Line>,
    /// The category (or scatter X) axis' tick marks (`c:majorTickMark` / `c:minorTickMark`);
    /// `None` (charts made here): no category ticks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cat_ticks: Option<AxisTicks>,
    /// The value axis' tick marks; `None` (charts made here): the implicit outside ticks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub val_ticks: Option<AxisTicks>,
    /// The value axis crosses at category centres (`c:crossBetween val="midCat"`): category ticks
    /// sit on the categories rather than between them.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cat_ticks_mid: bool,
    /// Imported from a file: gridlines, axes and text without formatting of their own take
    /// PowerPoint's implicit defaults (dark grey lines with tick marks, text in `tx1`) instead of
    /// the look of the charts PowerPoint 2013 and later make.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub implicit_format: bool,
    pub axis_titles: (Option<String>, Option<String>),
    /// Chart style number (1–48) and colour palette (`colorful1`, `monochrome3`…).
    pub style: u32,
    pub palette: String,
    pub plot_fill: Option<Fill>,
    pub chart_fill: Option<Fill>,
    /// The chart area's outline (`c:chartSpace/c:spPr/a:ln`), drawn centred on its edge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chart_line: Option<Line>,
    pub text_color: Option<ColorRef>,
    /// The title's own text colour (its first run's, else its paragraph defaults', else its
    /// `c:txPr`); `None`: the title is drawn in [`Chart::text_color`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_color: Option<ColorRef>,
    /// The title's rich-text runs when they differ in weight, slant or size (`c:title/c:tx/c:rich`);
    /// empty when the title has one style, drawn then from `title` and the `title_*` fields.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub title_runs: Vec<TitleRun>,
    pub hole_size: f64,
    pub gap_width: f64,
    pub overlap: f64,
    pub vary_colors: bool,
    /// A bubble chart's `c:bubbleScale`: the largest bubble's size as a percentage of the
    /// default (0..300); `None` is 100.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bubble_scale: Option<f64>,
    /// `c:sizeRepresents val="w"`: a bubble's diameter, not its area, is proportional to its size.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bubble_size_width: bool,
    /// `c:showNegBubbles`: bubbles with a negative or zero size are drawn (as an outline).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub show_neg_bubbles: bool,
    pub y_min: Option<f64>,
    pub y_max: Option<f64>,
    /// The value axis' major unit, when the chart fixes it.
    pub y_major: Option<f64>,
    /// `c:scaling/c:logBase`: the value axis is logarithmic in this base (2–1000).
    pub y_log_base: Option<f64>,
    /// The value axis' number format (an Excel format code such as `#,##0` or `0.0%`).
    pub y_format: Option<String>,
    /// The value axis is deleted (`c:delete`): no labels, though gridlines may stay.
    pub y_hidden: bool,
    /// The category axis' labels are hidden (`c:tickLblPos val="none"` or `c:delete`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub x_hidden: bool,
    /// A 3-D chart's series axis labels are hidden (`c:serAx` with `c:tickLblPos val="none"` or `c:delete`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub series_axis_hidden: bool,
    /// The category axis runs backwards (`c:orientation val="maxMin"`): right to left, or on a
    /// horizontal bar chart top to bottom (the default puts the first category at the bottom).
    pub cat_reversed: bool,
    /// The category axis is a date axis (`c:dateAx`, ECMA-376 Part 1 §21.2.2.39) with these time units.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cat_date_axis: Option<DateAxis>,
    /// The category axis labels' distance from the axis (`c:lblOffset`, ECMA-376 Part 1 §21.2.2.94),
    /// a percentage of the default distance, 0..=1000; `None` is the default, 100.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cat_label_offset: Option<u32>,
    /// `c:catAx/c:tickLblSkip`: label every n-th category (0, n, 2n, ...); `None` = automatic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cat_label_skip: Option<u32>,
    /// `c:catAx/c:tickMarkSkip`: a major tick mark every n-th category boundary; `None` = every one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cat_mark_skip: Option<u32>,
    /// The value axis runs backwards (`c:orientation val="maxMin"`): its maximum at the top, or
    /// on a horizontal bar chart at the left.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub y_reversed: bool,
    /// Where the category (or scatter X) axis meets the value axis (its `c:crosses`/`c:crossesAt`).
    #[serde(skip_serializing_if = "AxisCrossing::is_auto_zero")]
    pub cat_crosses: AxisCrossing,
    /// Where the value (Y) axis meets the category or X axis.
    #[serde(skip_serializing_if = "AxisCrossing::is_auto_zero")]
    pub val_crosses: AxisCrossing,
    /// A combo chart's secondary value axis runs backwards.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub y2_reversed: bool,
    /// A combo chart's secondary value axis: bounds, major unit and number format.
    pub y2_min: Option<f64>,
    pub y2_max: Option<f64>,
    pub y2_major: Option<f64>,
    pub y2_format: Option<String>,
    pub y2_hidden: bool,
    /// A combo chart's horizontal secondary value axis: the x axis of a scatter group plotted on
    /// the secondary axes (a `c:valAx` with `axPos` `t` or `b`). `None`: the chart has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x2_axis: Option<SecondaryXAxis>,
    /// The chart's language (`c:lang`, e.g. `ru-RU`): digit grouping and decimal mark.
    pub lang: Option<String>,
    /// A waterfall's total points (`cx:subtotals`): bars that stand on the axis and restart
    /// the running total, instead of floating.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub subtotals: Vec<usize>,
    /// A waterfall's connector lines (`cx:visibility connectorLines`): a thin line from each
    /// bar's end to the next bar.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub waterfall_connectors: bool,
    /// The category axis shows tick labels but the chart has no category data: each point is
    /// labelled by its 1-based index, as PowerPoint does.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub index_categories: bool,
    /// Default text sizes from the chart's style part (`cs:chartStyle`), used where the chart
    /// itself sets none.
    #[serde(skip_serializing_if = "StyleTextSizes::is_empty")]
    pub style_text_sizes: StyleTextSizes,
    /// Outer category levels (a treemap's or sunburst's hierarchy, or a multi-level category
    /// axis), innermost first (the leaves' parents, then theirs…), each with one label per
    /// category. A blank label continues the one before it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub category_levels: Vec<Vec<String>>,
    /// `c:catAx/c:noMultiLvlLbl`: a multi-level category axis draws only its leaf labels.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_multi_level_labels: bool,
    /// The sheet reference (`c:f`) of imported multi-level categories, kept for saving.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_levels_ref: Option<String>,
    /// The categories' number format (`c:catAx/c:numFmt` when not source-linked, else the
    /// category cache's `c:formatCode`): a date format labels numeric categories as dates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_format: Option<String>,
    /// `c:date1904`: date serials count from 1904-01-01 instead of 1900.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub date1904: bool,
    /// Box and whisker quartiles by the inclusive method (QUARTILE.INC) instead of exclusive.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub inclusive_quartiles: bool,
    /// A stock chart's up/down bars (`c:upDownBars`): open-high-low-close, the box between
    /// the first and last series, hollow when the price rose.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub up_down_bars: bool,
    /// A histogram's bin count (`cx:binCount`); with neither this nor `bin_size` the bins are
    /// automatic (Scott's rule, as Excel does).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bin_count: Option<u32>,
    /// A histogram's bin width (`cx:binSize`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bin_size: Option<f64>,
    /// The 3-D view of a 3-D chart (`c:view3D`, with the plot group's depth settings); `None`
    /// for a 2-D chart. 3-D column, bar and area charts (`c:bar3DChart`, `c:area3DChart`) and 3-D pies set it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view3d: Option<View3d>,
    /// A surface chart's wireframe flag and value band formats (`c:wireframe`, `c:bandFmts`,
    /// ECMA-376 Part 1 §21.2.2.203/204); `None`: none given (filled bands, automatic colours).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub surface: Option<SurfaceStyle>,
    /// Original chart XML part kept for round-trip of unmodelled options.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw: Option<String>,
    /// The chart was too large to model: `raw` and `kept` are written back unchanged on save.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub verbatim: bool,
    /// Package parts the original chart still points at (embedded workbook, styles, drawings).
    /// The PPTX writer clears this before comparing modelled state. Native saves keep it too.
    #[serde(skip_serializing_if = "ChartKept::is_empty")]
    pub kept: ChartKept,
    /// Shapes drawn on the chart (`c:userShapes`), in document order, drawn above the chart.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub user_shapes: Vec<ChartUserShape>,
    /// Where the data sits in the chart's workbook, and the data as read from there. Unlike
    /// `raw`, edits keep it: a PPTX save compares the chart data with it to keep the workbook, or
    /// to update only the cells that changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ChartSource>,
}

/// The data of an imported chart as its chart part cached it, with the workbook formulas each
/// series reads it from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChartSource {
    /// The series read X values (scatter and bubble charts) rather than categories.
    pub xy: bool,
    pub categories: Vec<String>,
    pub series: Vec<SeriesSource>,
}

/// One series of a [`ChartSource`]: its data as read, and its formulas (`Sheet1!$B$2:$B$5`).
/// A formula is `None` when the chart part held the data as a literal, or had none.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SeriesSource {
    pub name: String,
    pub values: Vec<Option<f64>>,
    pub x_values: Vec<Option<f64>>,
    pub sizes: Vec<Option<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_ref: Option<String>,
    /// Categories, or X values.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub categories_ref: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub values_ref: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sizes_ref: Option<String>,
}

/// A shape drawn on a chart (a `cdr:relSizeAnchor` or `cdr:absSizeAnchor` of the chart's drawing
/// part, ECMA-376 Part 1 §21.3), placed by fractions of the chart's graphic frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartUserShape {
    /// Left edge as a fraction of the chart frame's width (0..1 for a shape inside it).
    pub x: f64,
    /// Top edge as a fraction of the chart frame's height.
    pub y: f64,
    /// Width as a fraction of the chart frame's width.
    pub width: f64,
    /// Height as a fraction of the chart frame's height.
    pub height: f64,
    /// The shape itself. Its `xfrm` keeps flips and rotation; the renderer places it at the
    /// fractions above.
    pub shape: crate::Shape,
}

/// An axis tick mark kind (ST_TickMark, ECMA-376 Part 1 §21.2.3.48).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TickMark {
    None,
    In,
    Out,
    /// Across the axis line (the schema default when the element is absent).
    #[default]
    Cross,
}

impl TickMark {
    pub fn from_ooxml(v: &str) -> Option<Self> {
        match v.trim() {
            "none" => Some(Self::None),
            "in" => Some(Self::In),
            "out" => Some(Self::Out),
            "cross" => Some(Self::Cross),
            _ => None,
        }
    }

    pub fn to_ooxml(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::In => "in",
            Self::Out => "out",
            Self::Cross => "cross",
        }
    }
}

/// An axis' major and minor tick marks (`c:majorTickMark`, §21.2.2.95; `c:minorTickMark`, §21.2.2.111).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AxisTicks {
    pub major: TickMark,
    pub minor: TickMark,
}

/// Where an axis meets the axis it crosses (`c:crosses`, ECMA-376 §21.2.2.33, or
/// `c:crossesAt`, §21.2.2.34), as a value on that other axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AxisCrossing {
    /// At zero when zero is in the other axis' range, else at its nearer end.
    #[default]
    AutoZero,
    /// At the other axis' minimum.
    Min,
    /// At the other axis' maximum.
    Max,
    /// At this value of the other axis.
    At(f64),
}

impl AxisCrossing {
    pub fn is_auto_zero(&self) -> bool {
        *self == AxisCrossing::AutoZero
    }

    /// The crossing an axis element gives: `c:crossesAt` (finite) wins, then `c:crosses`.
    pub fn from_xml(crosses: Option<&str>, crosses_at: Option<f64>) -> Self {
        match (crosses_at.filter(|v| v.is_finite()), crosses) {
            (Some(v), _) => AxisCrossing::At(v),
            (None, Some("min")) => AxisCrossing::Min,
            (None, Some("max")) => AxisCrossing::Max,
            _ => AxisCrossing::AutoZero,
        }
    }

    /// The value on an axis running `lo..=hi` where the crossing falls.
    pub fn value(self, lo: f64, hi: f64) -> f64 {
        let v = match self {
            AxisCrossing::AutoZero => 0.0,
            AxisCrossing::Min => lo,
            AxisCrossing::Max => hi,
            AxisCrossing::At(v) if v.is_finite() => v,
            AxisCrossing::At(_) => 0.0,
        };
        // Not `f64::clamp`, which panics when `lo > hi` or a bound is NaN.
        let v = if v < lo { lo } else { v };
        if v > hi { hi } else { v }
    }
}

/// The shape of a 3-D bar (`c:shape`, ECMA-376 §21.2.2.177).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BarShape {
    #[default]
    Box,
    Cylinder,
    Cone,
    ConeToMax,
    Pyramid,
    PyramidToMax,
}

impl BarShape {
    /// The shape named by a `c:shape` value; `None` for an unknown one.
    pub fn from_xml(v: &str) -> Option<Self> {
        Some(match v {
            "box" => BarShape::Box,
            "cylinder" => BarShape::Cylinder,
            "cone" => BarShape::Cone,
            "coneToMax" => BarShape::ConeToMax,
            "pyramid" => BarShape::Pyramid,
            "pyramidToMax" => BarShape::PyramidToMax,
            _ => return None,
        })
    }

    pub fn to_xml(self) -> &'static str {
        match self {
            BarShape::Box => "box",
            BarShape::Cylinder => "cylinder",
            BarShape::Cone => "cone",
            BarShape::ConeToMax => "coneToMax",
            BarShape::Pyramid => "pyramid",
            BarShape::PyramidToMax => "pyramidToMax",
        }
    }
}

/// A surface chart's look (`c:surfaceChart` / `c:surface3DChart`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SurfaceStyle {
    /// `c:wireframe`: only the band boundaries (contour) or the mesh (3-D) are stroked, unfilled.
    pub wireframe: bool,
    /// `c:bandFmts`: the bands with their own formatting; the others take automatic colours.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bands: Vec<BandFormat>,
}

/// One value band's formatting (`c:bandFmt`, §21.2.2.13). Band 0 is the lowest value band.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BandFormat {
    pub idx: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<Fill>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<Line>,
}

/// How a 3-D chart is seen (`c:view3D`, ECMA-376 §21.2.2.228) and how deep its plot is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct View3d {
    /// Tilt in degrees (`c:rotX`, -90..90): positive looks down on the plot.
    pub rot_x: f64,
    /// Turn in degrees (`c:rotY`, 0..360): positive looks from the right.
    pub rot_y: f64,
    /// Field of view in half-degrees (`c:perspective`, 0..240): 30 is 15 degrees.
    pub perspective: f64,
    /// `c:rAngAx`: the axes stay at right angles (an oblique view, no perspective).
    pub right_angle_axes: bool,
    /// Depth as a percentage of a bar's width (`c:depthPercent`, 20..2000).
    pub depth_percent: f64,
    /// Gap between depth rows as a percentage of a bar's depth (`c:gapDepth`, 0..500).
    pub gap_depth: f64,
    pub bar_shape: BarShape,
    /// `c:grouping val="standard"`: each series stands in its own row going back in depth.
    pub series_rows: bool,
}

impl Default for View3d {
    /// PowerPoint's view when `c:view3D` gives nothing but the perspective.
    fn default() -> Self {
        View3d {
            rot_x: 15.0,
            rot_y: 20.0,
            perspective: 30.0,
            right_angle_axes: false,
            depth_percent: 100.0,
            gap_depth: 150.0,
            bar_shape: BarShape::Box,
            series_rows: false,
        }
    }
}

/// One run of a chart title whose runs differ in style: its text and its effective weight, slant
/// and size in points (the run's own, else its paragraph defaults'; `None`: the title's).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TitleRun {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    /// The run starts a new paragraph (a new line) of the title.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub new_paragraph: bool,
}

/// One legend entry's own text (`c:legendEntry/c:txPr`), what it sets winning over the legend's,
/// or its deletion from the legend (`c:legendEntry/c:delete`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LegendEntry {
    /// The entry's place in the legend, from 0 (`c:idx`).
    pub idx: u32,
    /// The file deletes this entry from the legend (`c:legendEntry/c:delete`); the series is
    /// still plotted.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
    /// Text size in points.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<ColorRef>,
}

/// One relationship of a chart part, with the target string as it was written.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartRel {
    pub id: String,
    pub rel_type: String,
    pub target: String,
    /// Absolute name of the part an internal relationship reaches (matches a `ChartPart::name`
    /// up to case); empty for external ones. The writer renames kept parts and uses this to
    /// point the relationship at the new name.
    pub part: String,
    pub external: bool,
}

/// A part reached from a chart (the workbook, a drawing, an image it uses).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartPart {
    /// Absolute part name (`ppt/embeddings/Workbook.xlsx`).
    pub name: String,
    pub content_type: String,
    /// Runtime bytes; older native files stored these inline in the manifest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bytes: Vec<u8>,
    /// Native ZIP member while encoding/decoding. The native reader consumes this reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_entry: Option<String>,
}

/// Sidecar for an unchanged chart: relationships and the parts they reach.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChartKept {
    pub rels: Vec<ChartRel>,
    pub parts: Vec<ChartPart>,
}

impl ChartKept {
    fn is_empty(&self) -> bool {
        self.rels.is_empty() && self.parts.is_empty()
    }
    /// The workbook that holds the chart data (the target of `c:externalData`): the embedded
    /// package, or an older embedded OLE object. `None` when the chart has none, or links to an
    /// outside file.
    pub fn workbook(&self) -> Option<&ChartPart> {
        let norm = |n: &str| n.trim_start_matches('/').to_ascii_lowercase();
        let rel = self.rels.iter().find(|r| !r.external && (r.rel_type.ends_with("/package") || r.rel_type.ends_with("/oleObject")))?;
        self.parts.iter().find(|p| norm(&p.name) == norm(&rel.part))
    }
}

impl Default for Chart {
    fn default() -> Self {
        Chart {
            theme_override: None,
            kind: ChartType::Column,
            title: Some("Chart Title".into()),
            categories: vec![],
            series: vec![],
            frame_value_extent: None,
            disp_blanks: None,
            legend: Some("b".into()),
            legend_overlay: false,
            manual_layout: None,
            title_position: None,
            legend_entries: vec![],
            text_size: None,
            cat_label_text: AxisLabelText::default(),
            val_label_text: AxisLabelText::default(),
            title_size: None,
            chart_text_size: None,
            title_bold: None,
            title_italic: None,
            legend_text_size: None,
            legend_layout: None,
            data_labels: false,
            label_parts: None,
            gridlines: true,
            minor_gridlines: false,
            gridline_line: None,
            minor_gridline_line: None,
            cat_gridlines: false,
            cat_minor_gridlines: false,
            cat_gridline_line: None,
            cat_minor_gridline_line: None,
            cat_cross_mid: false,
            cat_axis_line: None,
            val_axis_line: None,
            cat_ticks: None,
            val_ticks: None,
            cat_ticks_mid: false,
            implicit_format: false,
            axis_titles: (None, None),
            style: 2,
            palette: "colorful1".into(),
            plot_fill: None,
            chart_fill: None,
            chart_line: None,
            text_color: None,
            title_color: None,
            title_runs: Vec::new(),
            hole_size: 0.5,
            gap_width: 2.19,
            overlap: -0.27,
            vary_colors: false,
            bubble_scale: None,
            bubble_size_width: false,
            show_neg_bubbles: false,
            y_min: None,
            y_max: None,
            y_major: None,
            y_log_base: None,
            y_format: None,
            y_hidden: false,
            x_hidden: false,
            series_axis_hidden: false,
            cat_reversed: false,
            cat_date_axis: None,
            cat_label_offset: None,
            cat_label_skip: None,
            cat_mark_skip: None,
            y_reversed: false,
            cat_crosses: AxisCrossing::AutoZero,
            val_crosses: AxisCrossing::AutoZero,
            y2_reversed: false,
            y2_min: None,
            y2_max: None,
            y2_major: None,
            y2_format: None,
            y2_hidden: false,
            x2_axis: None,
            lang: None,
            subtotals: vec![],
            waterfall_connectors: false,
            index_categories: false,
            style_text_sizes: StyleTextSizes::default(),
            category_levels: vec![],
            no_multi_level_labels: false,
            category_levels_ref: None,
            category_format: None,
            date1904: false,
            inclusive_quartiles: false,
            up_down_bars: false,
            bin_count: None,
            bin_size: None,
            view3d: None,
            surface: None,
            raw: None,
            verbatim: false,
            kept: ChartKept::default(),
            user_shapes: vec![],
            source: None,
        }
    }
}

impl Chart {
    /// How a blank point of a series drawn as `kind` is shown: the file's `c:dispBlanksAs` when
    /// that chart type supports it, else the type's default ([MS-OI29500] 2.1.1452). Stacked
    /// lines and areas, and 3-D areas, support only `zero`; bars, pies, 3-D lines and standard
    /// areas support `gap` and `zero`; standard lines, scatter, bubble and radar charts all three.
    pub fn blanks_for(&self, kind: ChartType) -> DispBlanks {
        let three_d = self.view3d.is_some();
        let (span, gap) = match kind {
            ChartType::StackedLine | ChartType::PercentLine | ChartType::StackedArea | ChartType::PercentArea => (false, false),
            ChartType::Area => (false, !three_d),
            ChartType::Line | ChartType::LineMarkers => (!three_d, true),
            ChartType::Scatter | ChartType::Bubble | ChartType::Radar | ChartType::RadarMarkers | ChartType::FilledRadar => (true, true),
            _ => (false, true),
        };
        let default = if gap { DispBlanks::Gap } else { DispBlanks::Zero };
        match self.disp_blanks.unwrap_or(default) {
            DispBlanks::Span if span => DispBlanks::Span,
            DispBlanks::Gap if gap => DispBlanks::Gap,
            DispBlanks::Zero => DispBlanks::Zero,
            _ => default,
        }
    }

    fn sample_treemap_sunburst(kind: ChartType) -> Self {
        let mut c = Chart {
            kind,
            categories: ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug"].iter().map(ToString::to_string).collect(),
            category_levels: vec![["Q1", "Q1", "Q1", "Q2", "Q2", "Q2", "Q3", "Q3"].iter().map(ToString::to_string).collect()],
            vary_colors: true,
            ..Default::default()
        };
        let v = [4.2, 2.8, 3.6, 4.7, 2.6, 4.1, 1.9, 3.0];
        c.series.push(Series { name: "Series 1".into(), values: v.iter().map(|x| Some(*x)).collect(), ..Default::default() });
        c
    }

    fn sample_observation_chart(kind: ChartType) -> Self {
        let obs = [12.0, 15.0, 17.0, 18.0, 21.0, 22.0, 22.0, 24.0, 25.0, 27.0, 28.0, 31.0, 33.0, 36.0, 41.0, 48.0];
        let n_series = if kind == ChartType::BoxWhisker { 2 } else { 1 };
        let categories = if kind == ChartType::BoxWhisker {
            (0..obs.len()).map(|i| if i % 2 == 0 { "Group A" } else { "Group B" }.to_string()).collect()
        } else {
            vec![]
        };
        let mut c =
            Chart { kind, categories, gridlines: true, legend: (kind == ChartType::BoxWhisker).then(|| "b".to_string()), ..Default::default() };
        for s in 0..n_series {
            c.series.push(Series {
                name: format!("Series {}", s + 1),
                values: obs.iter().map(|v| Some(v + s as f64 * 6.0)).collect(),
                ..Default::default()
            });
        }
        c
    }

    fn sample_stock() -> Self {
        let mut c = Chart {
            kind: ChartType::Stock,
            categories: ["Mon", "Tue", "Wed", "Thu", "Fri"].iter().map(ToString::to_string).collect(),
            ..Default::default()
        };
        let hlc = [("High", [55.0, 57.0, 57.0, 58.0, 58.0]), ("Low", [11.0, 12.0, 13.0, 11.0, 25.0]), ("Close", [25.0, 38.0, 50.0, 35.0, 43.0])];
        for (name, v) in hlc {
            c.series.push(Series { name: name.into(), values: v.iter().map(|x| Some(*x)).collect(), ..Default::default() });
        }
        c
    }

    /// The sample data a new chart starts with (our own numbers).
    pub fn sample(kind: ChartType) -> Self {
        if matches!(kind, ChartType::Treemap | ChartType::Sunburst) {
            return Self::sample_treemap_sunburst(kind);
        }
        if matches!(kind, ChartType::Histogram | ChartType::Pareto | ChartType::BoxWhisker) {
            return Self::sample_observation_chart(kind);
        }
        if kind == ChartType::Stock {
            return Self::sample_stock();
        }
        let cats = ["Q1", "Q2", "Q3", "Q4"];
        let data = [[4.2, 2.6, 2.1], [2.8, 4.1, 2.4], [3.6, 1.9, 3.3], [4.7, 3.0, 5.1]];
        let mut c = Chart { kind, categories: cats.iter().map(ToString::to_string).collect(), ..Default::default() };
        let n_series =
            if matches!(kind, ChartType::Pie | ChartType::Doughnut | ChartType::Funnel | ChartType::Waterfall | ChartType::Treemap) { 1 } else { 3 };
        for s in 0..n_series {
            c.series.push(Series {
                name: format!("Series {}", s + 1),
                values: data.iter().map(|row| row.get(s).copied()).collect(),
                x_values: if kind == ChartType::Scatter { (1..=4).map(|x| Some(x as f64)).collect() } else { vec![] },
                ..Default::default()
            });
        }
        c.vary_colors = n_series == 1;
        if kind == ChartType::Combo {
            // Columns with the last series as a line, as PowerPoint's combo starts.
            for (i, s) in c.series.iter_mut().enumerate() {
                s.kind = Some(if i + 1 == n_series { ChartType::Line } else { ChartType::Column });
            }
        }
        c
    }
    /// A series' own chart type: its own in a combo chart (columns when it names none), else the
    /// chart's.
    pub fn series_kind(&self, s: &Series) -> ChartType {
        match (self.kind, s.kind) {
            (ChartType::Combo, Some(k)) if k != ChartType::Combo => k,
            (ChartType::Combo, _) => ChartType::Column,
            (k, _) => k,
        }
    }

    /// Whether a series is plotted against the secondary value axis (combo charts only).
    pub fn on_secondary(&self, s: &Series) -> bool {
        self.kind == ChartType::Combo && s.secondary_axis
    }

    /// The value range of one value axis: the primary axis (`y_min`/`y_max` apply), or a combo
    /// chart's secondary axis. A combo chart stacks only its stacked series. `None` when no series
    /// uses that axis.
    pub fn axis_range(&self, secondary: bool) -> Option<(f64, f64)> {
        if self.kind != ChartType::Combo {
            return (!secondary).then(|| self.value_range());
        }
        let (lo, hi) = self.plotted_extent(secondary)?;
        let (lo, hi) = (lo.min(0.0), hi.max(0.0));
        Some(if secondary { (lo, hi) } else { (self.y_min.unwrap_or(lo), self.y_max.unwrap_or(hi)) })
    }

    /// The smallest and largest value plotted against one value axis: plain values as they are,
    /// stacked series as running sums from zero, 100 % series as 0–1. `(0, 0)` without finite
    /// values; `None` when no series uses the axis.
    fn plotted_extent(&self, secondary: bool) -> Option<(f64, f64)> {
        if self.kind == ChartType::Waterfall {
            return (!secondary).then(|| self.value_range());
        }
        let ser: Vec<&Series> = self.series.iter().filter(|s| self.on_secondary(s) == secondary).collect();
        if ser.is_empty() {
            return (!secondary && self.kind != ChartType::Combo).then_some((0.0, 0.0));
        }
        let mut ext = (f64::INFINITY, f64::NEG_INFINITY);
        let has_stacked_or_percent = ser.iter().any(|s| {
            let k = self.series_kind(s);
            k.stacked() || k.percent()
        });
        let percent = if has_stacked_or_percent {
            self.fold_stacked(&ser, &mut ext)
        } else {
            for s in &ser {
                for v in s.values.iter().flatten().copied().filter(|v| v.is_finite()) {
                    widen(&mut ext, v);
                }
            }
            false
        };
        if !percent {
            self.fold_trendlines(&ser, &mut ext);
        }
        if let Some((lo, hi)) = self.frame_value_extent.filter(|(lo, hi)| !secondary && lo.is_finite() && hi.is_finite()) {
            widen(&mut ext, lo);
            widen(&mut ext, hi);
        }
        if percent {
            ext.0 = ext.0.min(0.0);
            ext.1 = ext.1.max(1.0);
        }
        let (lo, hi) = ext;
        Some(if lo <= hi { (lo, hi) } else { (0.0, 0.0) })
    }

    /// Widens `ext` by the points of the stacked and 100 % series in `ser`; returns whether a
    /// 100 % series is among them.
    fn fold_stacked(&self, ser: &[&Series], ext: &mut (f64, f64)) -> bool {
        let mut percent = false;
        let n = ser.iter().map(|s| s.values.len()).max().unwrap_or(0);
        let budget = (ser.len() * n).min(10_000_000);
        let n_clamped = if ser.is_empty() { 0 } else { n.min(budget / ser.len()) };
        for i in 0..n_clamped {
            let (mut p, mut m, mut stacked) = (0.0, 0.0, false);
            for s in ser {
                let k = self.series_kind(s);
                let Some(v) = s.values.get(i).copied().flatten().filter(|v| v.is_finite()) else { continue };
                if k.percent() {
                    percent = true;
                } else if k.stacked() {
                    stacked = true;
                    if v >= 0.0 { p += v } else { m += v }
                } else {
                    widen(ext, v);
                }
            }
            if stacked {
                ext.1 = ext.1.max(p);
                ext.0 = ext.0.min(m);
            }
        }
        percent
    }

    /// Widens `ext` by the trendlines of the series in `ser` that are not stacked.
    fn fold_trendlines(&self, ser: &[&Series], ext: &mut (f64, f64)) {
        for s in ser {
            if self.series_kind(s).stacked() {
                continue;
            }
            for y in s.trendline_ys(crate::trendline::series_is_scatter(self.series_kind(s))) {
                widen(ext, y);
            }
        }
    }

    /// A waterfall's bars as (from, to) on the value axis: each point floats from the running
    /// total, a total point stands on zero and sets it.
    pub fn waterfall_bars(&self) -> Vec<(f64, f64)> {
        let Some(s) = self.series.first() else { return vec![] };
        let mut run = 0.0;
        s.values
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let v = v.unwrap_or(0.0);
                if self.subtotals.contains(&i) {
                    run = v;
                    (0.0, v)
                } else {
                    let from = run;
                    run += v;
                    (from, run)
                }
            })
            .collect()
    }

    /// A value axis' scale — (min, max, major unit) — with at most `max_intervals` intervals:
    /// the bounds and unit the chart fixes, else Office's automatic ones ([`axis_scale`](fn@axis_scale)).
    /// `None` when no series uses the axis.
    pub fn axis_scale(&self, secondary: bool, max_intervals: usize) -> Option<(f64, f64, f64)> {
        let (lo, hi) = self.plotted_extent(secondary)?;
        let (fmin, fmax, major) = if secondary { (self.y2_min, self.y2_max, self.y2_major) } else { (self.y_min, self.y_max, self.y_major) };
        let full_percent = !secondary && self.kind.percent();
        // PowerPoint's 3-D columns and bars end at the data maximum rounded to the major unit.
        let three_d_bar = !secondary
            && self.view3d.is_some()
            && matches!(self.kind, ChartType::Column | ChartType::StackedColumn | ChartType::Bar | ChartType::StackedBar);
        let scale = axis_scale(lo, hi, fmin, fmax, major, max_intervals, !full_percent);
        // Keep the major-unit choice: removing the padding must not introduce extra half-unit ticks.
        Some(if three_d_bar { axis_scale(lo, hi, fmin, fmax, Some(scale.2), max_intervals, false) } else { scale })
    }

    /// A combo chart's horizontal secondary value axis' scale — (min, max, major unit) — over the x
    /// values of its scatter and bubble series on the secondary axes (points without x values are
    /// numbered 1, 2, 3…), from zero as a scatter chart's x axis, with the bounds and unit the file
    /// fixes. `None` without such an axis or such points.
    pub fn secondary_x_scale(&self, max_intervals: usize) -> Option<(f64, f64, f64)> {
        let ax = self.x2_axis.as_ref().filter(|_| self.kind == ChartType::Combo)?;
        let mut range: Option<(f64, f64)> = None;
        for s in self.series.iter().filter(|s| self.on_secondary(s) && matches!(self.series_kind(s), ChartType::Scatter | ChartType::Bubble)) {
            let any_x = s.x_values.iter().flatten().next().is_some();
            let xs: Box<dyn Iterator<Item = f64> + '_> =
                if any_x { Box::new(s.x_values.iter().flatten().copied()) } else { Box::new((1..=s.values.len()).map(|i| i as f64)) };
            for x in xs.filter(|x| x.is_finite()) {
                range = Some(range.map_or((x, x), |(a, b)| (a.min(x), b.max(x))));
            }
        }
        let (lo, hi) = range?;
        Some(axis_scale(lo.min(0.0), hi, ax.min, ax.max, ax.major, max_intervals, true))
    }

    /// A logarithmic value axis' scale in exponents — (min, max, unit), so its labels are
    /// `base^min`, `base^(min+unit)`… — covering the positive values: whole powers, as PowerPoint
    /// and LibreOffice draw them. `None` when the axis isn't logarithmic or nothing is positive.
    pub fn log_axis_scale(&self, max_intervals: usize) -> Option<(f64, f64, f64)> {
        let b = self.y_log_base.filter(|b| b.is_finite() && *b >= 2.0)?;
        let vals = self.series.iter().filter(|s| !self.on_secondary(s)).flat_map(|s| s.values.iter().flatten().copied());
        let (lo, hi) = vals
            .filter(|v| v.is_finite() && *v > 0.0)
            .fold(None, |r: Option<(f64, f64)>, v| Some(r.map_or((v, v), |(a, z)| (a.min(v), z.max(v)))))?;
        let e = |v: f64| v.log(b);
        let lo = self.y_min.filter(|v| *v > 0.0).map_or(e(lo).floor(), e);
        let hi = self.y_max.filter(|v| *v > 0.0).map_or(e(hi).ceil(), e).max(lo + 1.0);
        let unit = ((hi - lo) / max_intervals.max(1) as f64).ceil().max(1.0);
        Some((lo, lo + ((hi - lo) / unit).ceil() * unit, unit))
    }

    /// The language chart numbers (axis, data and percentage labels) are formatted in: the app's
    /// number locale, as PowerPoint does, not the chart's `c:lang`, which only records the editing
    /// language and is still read and written unchanged. There is no app number-locale setting
    /// yet, so this is `None`: `.` decimal mark and `,` digit grouping.
    pub fn number_lang(&self) -> Option<&str> {
        None
    }

    /// A value axis label in the axis' number format and the app's number locale.
    pub fn axis_label(&self, secondary: bool, v: f64) -> String {
        let code = if secondary { &self.y2_format } else { &self.y_format };
        // A 100 % stacked chart's value axis counts in percent unless the file says otherwise.
        let code = match code.as_deref() {
            None | Some("General") if !secondary && self.kind.percent() => "0%",
            c => c.unwrap_or("General"),
        };
        crate::numfmt::format(code, v, self.number_lang())
    }

    /// The data label text of point `idx` of scatter or bubble series `s`: the parts its labels
    /// show (series name, the point's X value as its category name, its Y value) joined by their
    /// separator, default ", "; `None` when the series shows no labels or the point has no value.
    pub fn xy_label_text(&self, s: &Series, idx: usize) -> Option<String> {
        let y = (*s.values.get(idx)?)?;
        if !self.series_data_labels(s) {
            return None;
        }
        if let Some(own) = self.own_label_text(s, idx, &self.point_data_label(s, idx, y)) {
            return Some(own);
        }
        let value_only = LabelParts { value: true, ..Default::default() };
        let parts = s.label_parts.as_ref().or(self.label_parts.as_ref()).unwrap_or(&value_only);
        let mut out: Vec<String> = Vec::with_capacity(3);
        if parts.series_name && !s.name.is_empty() {
            out.push(s.name.clone());
        }
        if parts.category {
            // Points of a series without X values are numbered 1, 2, 3…
            let x = if s.x_values.iter().flatten().next().is_some() { s.x_values.get(idx).copied().flatten() } else { Some((idx + 1) as f64) };
            if let Some(x) = x {
                out.push(crate::numfmt::format("General", x, self.number_lang()));
            }
        }
        if parts.value {
            out.push(self.point_data_label(s, idx, y));
        }
        if out.is_empty() {
            return None;
        }
        Some(out.join(parts.separator.as_deref().unwrap_or(", ")))
    }

    /// A data label of series `s`: its number format, else its axis', in the app's number locale.
    pub fn data_label(&self, s: &Series, v: f64) -> String {
        let axis = if self.on_secondary(s) { &self.y2_format } else { &self.y_format };
        let code = s.number_format.as_ref().or(axis.as_ref());
        crate::numfmt::format(code.map_or("General", String::as_str), v, self.number_lang())
    }

    /// The data label of point `idx` of series `s`, in that point's own number format when it has one.
    pub fn point_data_label(&self, s: &Series, idx: usize, v: f64) -> String {
        if !s.label_format_explicit
            && let Some((_, code)) = s.point_formats.iter().find(|(i, code)| *i == idx && !code.is_empty())
        {
            return crate::numfmt::format(code, v, self.number_lang());
        }
        self.data_label(s, v)
    }

    /// Point `idx`'s share of series `s`' positive values, formatted as a pie's percentage label.
    fn share_label(&self, s: &Series, idx: usize) -> String {
        let v = s.values.get(idx).copied().flatten();
        let total: f64 = s.values.iter().flatten().filter(|v| v.is_finite() && **v > 0.0).sum();
        let share = match v {
            Some(v) if v.is_finite() && v > 0.0 && total > 0.0 => v / total,
            _ => 0.0,
        };
        let code = s.number_format.as_deref().filter(|f| s.label_format_explicit && f.contains('%')).unwrap_or("0%");
        crate::numfmt::format(code, share, self.number_lang())
    }

    /// The text of point `idx`'s own label (`c:dLbl/c:tx`) in series `s`, its fields resolved,
    /// `value` being the point's automatic value label; `None` when the point's label has no text
    /// of its own or is deleted.
    pub fn own_label_text(&self, s: &Series, idx: usize, value: &str) -> Option<String> {
        let l = s.point_labels.iter().find(|(i, _)| *i == idx).map(|(_, l)| l).filter(|l| !l.deleted && !l.text.is_empty())?;
        let category = if matches!(self.series_kind(s), ChartType::Scatter | ChartType::Bubble) {
            // Points of a series without X values are numbered 1, 2, 3…
            let x = if s.x_values.iter().flatten().next().is_some() { s.x_values.get(idx).copied().flatten() } else { Some((idx + 1) as f64) };
            x.map(|x| crate::numfmt::format("General", x, self.number_lang())).unwrap_or_default()
        } else {
            self.categories.get(idx).cloned().unwrap_or_default()
        };
        let percent = self.share_label(s, idx);
        l.resolved_text(&LabelFieldValues { value, category: &category, series: &s.name, percent: &percent })
    }

    /// The data label of point `idx` of series `series` on a pie, doughnut or 3-D pie: the parts the
    /// labels ask for (series name, category name, value, percentage) joined by their separator.
    pub fn pie_label_text(&self, series: usize, idx: usize) -> Option<String> {
        let s = self.series.get(series)?;
        let v = *s.values.get(idx)?;
        if !self.series_data_labels(s) {
            return None;
        }
        let value_only = LabelParts { value: true, ..Default::default() };
        let parts = s.label_parts.as_ref().or(self.label_parts.as_ref()).unwrap_or(&value_only);
        if !parts.any() {
            return None;
        }
        let value = v.map(|v| self.point_data_label(s, idx, v)).unwrap_or_default();
        if let Some(own) = self.own_label_text(s, idx, &value) {
            return Some(own);
        }
        let mut out: Vec<String> = Vec::with_capacity(4);
        if parts.series_name {
            out.push(s.name.clone());
        }
        if parts.category {
            out.push(self.categories.get(idx).cloned().unwrap_or_default());
        }
        if parts.value {
            out.push(value);
        }
        if parts.percent {
            out.push(self.share_label(s, idx));
        }
        let pie = matches!(self.kind, ChartType::Pie | ChartType::Doughnut);
        let sep = parts.separator.as_deref().unwrap_or(if pie { "\n" } else { ", " });
        Some(out.join(sep))
    }

    /// Does series `s` show its data labels? The series' own `c:dLbls/c:showVal` wins — an
    /// explicit `false` hides them even when the chart-wide setting is on (#868).
    pub fn series_data_labels(&self, s: &Series) -> bool {
        s.data_labels.unwrap_or(self.data_labels)
    }

    fn waterfall_value_range(&self) -> (f64, f64) {
        let mut lo: f64 = 0.0;
        let mut hi: f64 = 0.0;
        for (a, b) in self.waterfall_bars() {
            lo = lo.min(a.min(b));
            hi = hi.max(a.max(b));
        }
        (lo, hi)
    }

    fn stacked_value_range(&self, n: usize) -> (f64, f64) {
        // Sums per category, from the values the series hold (an absent one adds nothing).
        let (mut pos, mut neg) = (vec![0.0f64; n], vec![0.0f64; n]);
        for s in &self.series {
            for (i, v) in s.values.iter().enumerate().take(n) {
                let v = v.unwrap_or(0.0);
                if v >= 0.0 {
                    pos[i] += v;
                } else {
                    neg[i] += v;
                }
            }
        }
        let hi = pos.iter().fold(0.0f64, |a, &p| a.max(p));
        let lo = neg.iter().fold(0.0f64, |a, &m| a.min(m));
        (lo, hi)
    }

    /// Value range across series (stacked sums for stacked types).
    pub fn value_range(&self) -> (f64, f64) {
        if self.kind == ChartType::Waterfall {
            return self.waterfall_value_range();
        }
        let n = self.categories.len().max(self.series.iter().map(|s| s.values.len()).max().unwrap_or(0));
        let (mut lo, mut hi) = if self.kind.stacked() {
            self.stacked_value_range(n)
        } else {
            let mut l: f64 = 0.0;
            let mut h: f64 = 0.0;
            for s in &self.series {
                for v in s.values.iter().flatten() {
                    if v.is_finite() {
                        h = h.max(*v);
                        l = l.min(*v);
                    }
                }
            }
            (l, h)
        };
        if self.kind.percent() {
            return (0.0, 1.0);
        }
        if !self.kind.stacked() {
            for s in &self.series {
                for y in s.trendline_ys(crate::trendline::series_is_scatter(self.series_kind(s))) {
                    hi = hi.max(y);
                    lo = lo.min(y);
                }
            }
        }
        (self.y_min.unwrap_or(lo), self.y_max.unwrap_or(hi))
    }
}

/// The (min, max, major unit) of an axis over the data range [lo, hi]: `fmin`/`fmax`/`major`
/// where the chart fixes them; otherwise Office's automatic limits, rounded out to the smallest
/// 1-2-5 unit giving at most `max_intervals` intervals:
/// The data range [lo, hi] an axis covers, clamped to ±1e100; (0, 1) without finite values.
///
/// - **Maximum:** `hi + (hi − lo)/20` (with `headroom`), rounded up to the unit.
/// - **Minimum:** zero when every value is ≥ 0 and `lo` is below 5/6 of `hi`; otherwise
///   `lo − (hi − lo)/20`, rounded down to the unit, so values bunched high get an axis that starts
///   near them.
/// - All-negative values mirror this: the axis ends at zero when `hi` is above 5/6 of `lo`.
///   Mixed signs get headroom at both ends.
fn axis_data_range(lo: f64, hi: f64) -> (f64, f64) {
    if lo.is_finite() && hi.is_finite() { (lo.min(hi).clamp(-1e100, 1e100), lo.max(hi).clamp(-1e100, 1e100)) } else { (0.0, 1.0) }
}

/// Office's automatic (min, max) of the data range [lo, hi]. "How chart axis limits are determined",
/// as Jon Peltier summarises it: 5 % of the data range past the data, and zero when the values don't
/// sit within the top sixth of their largest magnitude. A single value is measured from zero.
fn auto_limits(lo: f64, hi: f64, headroom: bool) -> (f64, f64) {
    let flat = hi - lo <= 1e-12 * lo.abs().max(hi.abs());
    let pad = if !headroom {
        0.0
    } else if flat {
        hi.abs() / 20.0
    } else {
        (hi - lo) / 20.0
    };
    let auto_lo = if lo >= 0.0 && (flat || lo < hi * 5.0 / 6.0) { 0.0 } else { lo - pad };
    let auto_hi = if hi <= 0.0 && (flat || hi > lo * 5.0 / 6.0) { 0.0 } else { hi + pad };
    (auto_lo, auto_hi)
}

/// The ends of a span too small to show: with one fixed limit on the far side of the data, the
/// automatic end gives way; otherwise the span is one `unit` wide.
fn flat_span_ends(fmin: Option<f64>, fmax: Option<f64>, lo: f64, hi: f64, unit: f64) -> (f64, f64) {
    match (fmin, fmax) {
        (None, Some(_)) => (if hi > 0.0 { 0.0 } else { hi - hi.abs().max(unit) }, hi),
        (Some(_), None) if lo < 0.0 => (lo, 0.0),
        _ => (lo, lo + unit),
    }
}

/// The major step: `major` when it gives at most 1000 intervals, else the smallest 1-2-5 step
/// that fits `n` intervals over [lo, hi].
fn axis_step(major: Option<f64>, lo: f64, hi: f64, n: f64, unit: f64) -> f64 {
    match major.filter(|m| *m > 0.0 && (hi - lo) / m <= 1000.0) {
        Some(m) => m,
        None => {
            let mut step = 10f64.powf(((hi - lo) / n).log10().floor());
            // Subnormal spans underflow to a zero (or non-finite) step: fall back to the unit.
            if !(step > 0.0 && step.is_finite()) {
                step = unit;
            }
            let mut k = 0;
            // 1, 2, 5, 10, 20… × the magnitude until the intervals fit.
            while ((hi / step).ceil() - (lo / step).floor()) > n && k < 30 {
                step *= if matches!(k % 3, 1) { 2.5 } else { 2.0 };
                k += 1;
            }
            step
        }
    }
}

pub fn axis_scale(
    lo: f64,
    hi: f64,
    fmin: Option<f64>,
    fmax: Option<f64>,
    major: Option<f64>,
    max_intervals: usize,
    headroom: bool,
) -> (f64, f64, f64) {
    // Values past ±1e100 aren't axis values; clamping keeps the arithmetic finite.
    let fin = |v: Option<f64>| v.filter(|v| v.is_finite()).map(|v| v.clamp(-1e100, 1e100));
    let (fmin, fmax) = (fin(fmin), fin(fmax));
    let (lo, hi) = axis_data_range(lo, hi);
    let (auto_lo, auto_hi) = auto_limits(lo, hi, headroom);
    let (mut lo, mut hi) = (fmin.unwrap_or(auto_lo), fmax.unwrap_or(auto_hi));
    let mag = lo.abs().max(hi.abs());
    // Relative to the data's magnitude, so tiny values don't count as flat; all-zero falls back to 1.
    let unit = if mag == 0.0 { 1.0 } else { mag };
    if hi - lo <= 1e-12 * mag {
        (lo, hi) = flat_span_ends(fmin, fmax, lo, hi, unit);
    }
    let n = max_intervals.clamp(1, 50) as f64;
    let step = axis_step(fin(major), lo, hi, n, unit);
    let min = fmin.unwrap_or((lo / step + 1e-9).floor() * step);
    let max = fmax.unwrap_or((hi / step - 1e-9).ceil() * step).max(min + step);
    (min, max, step)
}

/// How many major intervals PowerPoint's automatic unit allows on a value axis `axis_len` points long
/// whose tick labels are `label_pt` points.
///
/// A vertical axis needs room for every tick label at about 1.2 times its size: with `n` intervals
/// there are `n + 1` labels, so it allows `floor(axis_len / (1.18 * label_pt)) - 1` intervals, at
/// least 1 (PowerPoint then draws only the ends, e.g. "0" and "10") and at most 10. `axis_len` is the
/// distance between the lowest and highest tick-label centres. The factor is fitted to PowerPoint's
/// renders: above 1.156 (a 228.8 pt axis with 18 pt labels keeps 9 intervals) and at most 1.19 (a
/// 235.6 pt bubble-chart axis with 18 pt labels gets 10). A horizontal axis (a horizontal bar
/// chart's value axis, a scatter chart's x axis) allows one interval per 3.0 label heights,
/// `floor(axis_len / (3.0 * label_pt))`, at least 2 and at most 10. Fitted to PowerPoint's renders
/// with 18 pt labels unless noted:
///
/// - a 317.9 pt scatter x axis over 0.7..2.6 draws 0..3 by 1, not by 0.5 (factor above 2.943);
/// - a 273.9 pt axis over 2.5..4.3 draws 0..5 by 1 (factor at most 3.043);
/// - a 273.9 pt axis whose data needs 0..6 draws it by 2, not by 1 (factor above 2.82);
/// - a 320.9 pt axis with maximum 9.0 draws 0..10 by 2;
/// - a 556 pt axis with 12 pt labels draws 0..6 by 1, so at most 10.
///
/// Degenerate inputs give 2.
pub fn value_axis_max_intervals(axis_len: f64, label_pt: f64, horizontal: bool) -> usize {
    let pitch = if horizontal { 3.0 } else { 1.18 };
    let n = axis_len / (label_pt * pitch);
    if !(axis_len.is_finite() && label_pt.is_finite() && axis_len > 0.0 && label_pt > 0.0 && n.is_finite()) {
        return 2;
    }
    if horizontal {
        n.floor().clamp(2.0, 10.0) as usize
    } else {
        // n + 1 labels must fit, so one interval fewer than label slots.
        (n.floor() - 1.0).clamp(1.0, 10.0) as usize
    }
}

/// How many automatic major intervals a vertical value axis gets in a 3-D chart drawn in perspective,
/// from the projected distance between its first and last tick labels. Each of the `n + 1`
/// labels needs 1.6 times its point size. In measured PowerPoint PDF exports with 18 pt labels,
/// a 132.5 pt span allows three intervals (0..60 by 20 for stacked data reaching 44), while
/// a roughly 185 pt column axis keeps five (0..5 by 1). Degenerate inputs give 2.
pub fn value_axis_max_intervals_3d(label_span: f64, label_pt: f64) -> usize {
    let slots = label_span / (1.6 * label_pt);
    if !(label_span.is_finite() && label_pt.is_finite() && label_span > 0.0 && label_pt > 0.0 && slots.is_finite()) {
        return 2;
    }
    (slots.floor() - 1.0).clamp(1.0, 10.0) as usize
}

/// "Nice" axis scale: (min, max, major step) covering [lo, hi].
pub fn nice_scale(lo: f64, hi: f64) -> (f64, f64, f64) {
    let (lo, hi) = if lo.is_finite() && hi.is_finite() { (lo.min(hi), lo.max(hi)) } else { (0.0, 1.0) };
    let data_mag = lo.abs().max(hi.abs());
    let span = if hi - lo <= 1e-12 * data_mag { data_mag } else { hi - lo };
    let span = if span == 0.0 { 1.0 } else { span };
    let raw = span / 5.0;
    let mag = 10f64.powf(raw.log10().floor());
    let norm = raw / mag;
    let step = if norm <= 1.0 {
        1.0
    } else if norm <= 2.0 {
        2.0
    } else if norm <= 2.5 {
        2.5
    } else if norm <= 5.0 {
        5.0
    } else {
        10.0
    } * mag;
    // Subnormal spans underflow to a zero or NaN step: use the span itself.
    let step = if step > 0.0 && step.is_finite() { step } else { span };
    let min = (lo / step).floor() * step;
    let max = (hi / step).ceil() * step;
    let max = if (max - min).abs() <= 1e-12 * data_mag { min + step } else { max };
    (min, max, step)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiny_data_keeps_its_own_scale() {
        let (min, max, step) = axis_scale(1e-13, 5e-13, None, None, None, 8, true);
        assert!(min == 0.0 && (5e-13..1e-11).contains(&max), "{min} {max} {step}");
        assert!(step > 0.0 && step < 1e-11);
        let (min, max, step) = nice_scale(1e-13, 5e-13);
        assert!(min <= 1e-13 && (5e-13..1e-11).contains(&max) && step < 1e-11, "{min} {max} {step}");
        assert_eq!(axis_scale(0.0, 0.0, None, None, None, 8, true).1, 1.0);
    }

    #[test]
    fn subnormal_data_gives_a_finite_scale() {
        let (min, max, step) = axis_scale(0.0, 5e-324, None, None, None, 8, true);
        assert!(min.is_finite() && max.is_finite() && step.is_finite(), "{min} {max} {step}");
        assert!(step > 0.0 && max >= min, "{min} {max} {step}");
        let (min, max, step) = nice_scale(0.0, f64::from_bits(1));
        assert!(min.is_finite() && max.is_finite() && step > 0.0 && step.is_finite() && max > min, "{min} {max} {step}");
    }

    #[test]
    fn a_combo_scatters_secondary_x_axis_numbers_points_without_x() {
        let mut c = Chart::sample(ChartType::Column);
        c.kind = ChartType::Combo;
        c.series.truncate(2);
        c.series[0].kind = Some(ChartType::Column);
        c.series[1].kind = Some(ChartType::Scatter);
        c.series[1].secondary_axis = true;
        c.series[1].x_values = vec![];
        c.series[1].values = vec![Some(44.0), Some(77.0), Some(79.0), Some(20.0)];
        assert_eq!(c.secondary_x_scale(8), None, "no secondary x axis");
        c.x2_axis = Some(SecondaryXAxis { top: true, ..Default::default() });
        assert_eq!(c.secondary_x_scale(8), Some((0.0, 5.0, 1.0)));
        c.x2_axis = Some(SecondaryXAxis { max: Some(10.0), major: Some(2.0), ..Default::default() });
        assert_eq!(c.secondary_x_scale(8), Some((0.0, 10.0, 2.0)));
    }

    #[test]
    fn log_axes_run_over_whole_powers() {
        let mut c = Chart::sample(ChartType::Line);
        c.series.truncate(1);
        c.series[0].values = vec![Some(1.0), Some(10.0), Some(1000.0), Some(50000.0)];
        assert_eq!(c.log_axis_scale(8), None);
        c.y_log_base = Some(10.0);
        assert_eq!(c.log_axis_scale(8), Some((0.0, 5.0, 1.0)));
        assert_eq!(c.log_axis_scale(2), Some((0.0, 6.0, 3.0)));
    }

    /// #868: a series' own label setting wins; an unset series takes the chart-wide one.
    #[test]
    fn series_data_labels_override_the_chart_wide_setting() {
        let mut c = Chart::sample(ChartType::Column);
        c.data_labels = false;
        let mut s = c.series[0].clone();
        assert!(!c.series_data_labels(&s), "unset series follows the chart");
        s.data_labels = Some(true);
        assert!(c.series_data_labels(&s), "a series that asks for labels gets them");
        c.data_labels = true;
        s.data_labels = Some(false);
        assert!(!c.series_data_labels(&s), "an explicit series false hides them anyway");
    }

    #[test]
    fn error_bar_ranges() {
        let vals = [Some(3.0), Some(5.0), Some(2.0), Some(4.0)];
        let mut e = ErrorBars::default();
        assert_eq!(e.range(&vals, 0, 3.0), Some((2.0, 4.0)));
        e.val_type = "percentage".into();
        e.value = 20.0;
        assert_eq!(e.range(&vals, 1, 5.0), Some((4.0, 6.0)));
        e.bar_type = "plus".into();
        assert_eq!(e.range(&vals, 1, 5.0), Some((5.0, 6.0)));
        e = ErrorBars { val_type: "cust".into(), plus: vec![Some(0.5)], minus: vec![Some(1.5)], ..Default::default() };
        assert_eq!(e.range(&vals, 0, 3.0), Some((1.5, 3.5)));
        e = ErrorBars { val_type: "stdDev".into(), ..Default::default() };
        let (lo, hi) = e.range(&vals, 0, 3.0).unwrap();
        assert!((lo + hi - 7.0).abs() < 1e-9 && (hi - lo - 2.0 * 1.2909944487358056).abs() < 1e-9);
    }

    #[test]
    fn nice_scale_covers() {
        let (a, b, s) = nice_scale(0.0, 5.1);
        assert!(a <= 0.0 && b >= 5.1 && s > 0.0);
        let (a, b, _) = nice_scale(f64::NAN, 3.0);
        assert!(a.is_finite() && b.is_finite());
        let (a, b, _) = nice_scale(7.0, 7.0);
        assert!(b > a);
    }

    #[test]
    fn automatic_axis_scales_like_powerpoint() {
        // Weekly spend up to ~715 000 on a plot with room for 9 intervals: 0–800 000 by 100 000.
        assert_eq!(axis_scale(0.0, 715_000.0, None, None, None, 9, true), (0.0, 800_000.0, 100_000.0));
        // Clicks up to 6 600: 0–7 000 by 1 000.
        assert_eq!(axis_scale(0.0, 6_600.0, None, None, None, 9, true), (0.0, 7_000.0, 1_000.0));
        // Fewer intervals fit on a short axis.
        assert_eq!(axis_scale(0.0, 6_600.0, None, None, None, 4, true), (0.0, 8_000.0, 2_000.0));
        // Negative data gets room below; fixed bounds and unit are kept.
        let (min, max, _) = axis_scale(-30.0, 100.0, None, None, None, 8, true);
        assert!(min <= -30.0 && max >= 105.0);
        assert_eq!(axis_scale(0.0, 715_000.0, Some(100_000.0), Some(750_000.0), Some(50_000.0), 9, true), (100_000.0, 750_000.0, 50_000.0));
        // 100 % stacked stays at 0–1 without headroom.
        assert_eq!(axis_scale(0.0, 1.0, None, None, None, 5, false), (0.0, 1.0, 0.2));
        // Nonsense never loops or divides by zero.
        for (lo, hi) in [(f64::NAN, 1.0), (5.0, 5.0), (0.0, 0.0), (-1e300, 1e300)] {
            let (a, b, s) = axis_scale(lo, hi, None, None, Some(0.0), 0, true);
            assert!(a.is_finite() && b.is_finite() && s > 0.0 && b > a, "{lo} {hi}: {a} {b} {s}");
        }
    }

    fn column(values: &[f64]) -> Chart {
        let series = Series { name: "Sales".into(), values: values.iter().map(|v| Some(*v)).collect(), ..Default::default() };
        Chart { categories: (0..values.len()).map(|i| format!("C{i}")).collect(), series: vec![series], ..Default::default() }
    }

    /// The primary axis of a chart with room for ten intervals.
    fn scale(c: &Chart) -> (f64, f64, f64) {
        c.axis_scale(false, 10).unwrap_or_default()
    }

    /// Office's documented automatic limits (#144), with room for ten intervals.
    #[test]
    fn automatic_axis_matches_office() {
        // #144: 42.1 / 18.7 / 6.3 → 0–45 in steps of 5, not 0–50 in steps of 10.
        assert_eq!(scale(&column(&[42.1, 18.7, 6.3])), (0.0, 45.0, 5.0));
        // PowerPoint's default chart data (max 5): 0–6 in steps of 1.
        let mut c = column(&[4.3, 2.5, 3.5, 4.5]);
        c.series.push(Series { values: [2.4, 4.4, 1.8, 2.8].map(Some).to_vec(), ..Default::default() });
        c.series.push(Series { values: [2.0, 2.0, 3.0, 5.0].map(Some).to_vec(), ..Default::default() });
        assert_eq!(scale(&c), (0.0, 6.0, 1.0));
        // A maximum of 100 (or 10) gets 5 % headroom, which rounds up to the next major unit.
        assert_eq!(scale(&column(&[100.0, 40.0])), (0.0, 120.0, 20.0));
        assert_eq!(scale(&column(&[10.0, 3.0])), (0.0, 12.0, 2.0));
        // Peltier's example: 2.95 + 2.95/20 ≈ 3.1 rounds up to 3.5.
        assert_eq!(scale(&column(&[2.95, 0.0])), (0.0, 3.5, 0.5));
    }

    #[test]
    fn automatic_axis_minimum() {
        // Below 5/6 of the maximum the axis starts at zero; at or above it, a unit below
        // min − (max − min)/20.
        assert_eq!(scale(&column(&[59.0, 49.0])).0, 0.0);
        assert_eq!(scale(&column(&[59.0, 50.0])), (48.0, 60.0, 2.0));
        assert_eq!(scale(&column(&[85.0, 92.0, 97.0])), (84.0, 98.0, 2.0));
        // All-negative data mirrors it: the axis ends at zero, or near the data.
        assert_eq!(scale(&column(&[-42.1, -18.7, -6.3])), (-45.0, 0.0, 5.0));
        assert_eq!(scale(&column(&[-59.0, -49.0])).1, 0.0);
        assert_eq!(scale(&column(&[-59.0, -50.0])), (-60.0, -48.0, 2.0));
        // Mixed signs get headroom at both ends.
        assert_eq!(scale(&column(&[42.1, -18.7])), (-30.0, 50.0, 10.0));
        // Stacked bars build up from zero, so their axis keeps it.
        let mut s = column(&[85.0, 92.0]);
        s.kind = ChartType::StackedColumn;
        assert_eq!(scale(&s).0, 0.0);
        // A combo chart's secondary axis follows the same rule.
        let mut c = Chart::sample(ChartType::Combo);
        c.series.truncate(2);
        c.series[0].values = vec![Some(200_000.0), Some(310_000.0)];
        c.series[1].kind = Some(ChartType::Line);
        c.series[1].values = vec![Some(7_000.0), Some(7_400.0)];
        c.series[1].secondary_axis = true;
        assert_eq!(c.axis_scale(false, 10), Some((0.0, 350_000.0, 50_000.0)));
        assert_eq!(c.axis_scale(true, 10), Some((6_950.0, 7_450.0, 50.0)));
    }

    #[test]
    fn fixed_axis_limits_are_kept() {
        let mut c = column(&[42.1, 18.7, 6.3]);
        c.y_max = Some(50.0);
        assert_eq!(scale(&c), (0.0, 50.0, 5.0));
        c.y_min = Some(10.0);
        c.y_max = None;
        assert_eq!(scale(&c), (10.0, 45.0, 5.0));
        // A fixed limit beyond the data: the automatic end gives way to it.
        let mut c = column(&[85.0, 92.0, 97.0]);
        c.y_max = Some(50.0);
        assert_eq!(scale(&c), (0.0, 50.0, 5.0));
        let mut c = column(&[-50.0, -48.0]);
        c.y_min = Some(-10.0);
        assert_eq!(scale(&c), (-10.0, 0.0, 1.0));
    }

    #[test]
    fn percent_axis_is_zero_to_one() {
        let mut p = column(&[42.1, 18.7, 6.3]);
        p.kind = ChartType::PercentColumn;
        assert_eq!(scale(&p), (0.0, 1.0, 0.1));
        assert_eq!(p.axis_scale(false, 5), Some((0.0, 1.0, 0.2)));
    }

    #[test]
    fn degenerate_axes_are_finite() {
        for (a, b) in [(0.0, 0.0), (7.0, 7.0), (-7.0, -7.0), (f64::NAN, 3.0), (f64::INFINITY, 1.0), (-f64::MAX, f64::MAX), (0.0, 1e-320)] {
            let (min, max, step) = scale(&column(&[a, b]));
            assert!(min.is_finite() && max > min && step > 0.0, "{a} {b}: {min} {max} {step}");
        }
        let (min, max, _) = scale(&column(&[7.0, 7.0]));
        assert!(min == 0.0 && max > 7.0);
        assert_eq!(scale(&column(&[])), (0.0, 1.0, 0.1));
        for (fmin, fmax) in [(Some(5.0), Some(5.0)), (Some(5.0), Some(1.0)), (Some(f64::NAN), Some(f64::INFINITY)), (Some(-1e300), None)] {
            let (a, b, s) = axis_scale(0.0, 1.0, fmin, fmax, None, 10, true);
            assert!(a.is_finite() && b.is_finite() && b > a && s > 0.0, "{fmin:?} {fmax:?}: {a} {b} {s}");
        }
    }

    #[test]
    fn general_labels_keep_every_digit_the_data_has() {
        // #324: labels were rounded to one decimal ("100000.0" for 99999.99).
        for kind in [ChartType::Column, ChartType::Pie, ChartType::Doughnut, ChartType::Line, ChartType::Scatter] {
            let c = Chart::sample(kind);
            let s = &c.series[0];
            for (v, want) in
                [(1220.82, "1220.82"), (99999.99, "99999.99"), (1500.05, "1500.05"), (1500.0, "1500"), (1234.567, "1234.567"), (999.99, "999.99")]
            {
                assert_eq!(c.data_label(s, v), want, "{kind:?}");
            }
        }
        // Small ranges keep distinct value-axis ticks (0.123 used to give 0, 0.0, 0.1, 0.1…).
        let c = Chart::sample(ChartType::Column);
        let ticks: Vec<String> = (0..=5).map(|i| c.axis_label(false, f64::from(i) * 0.025)).collect();
        assert_eq!(ticks, ["0", "0.025", "0.05", "0.075", "0.1", "0.125"]);
    }

    #[test]
    fn a_forecast_grows_the_value_axis() {
        let mut c = Chart::sample(ChartType::Line);
        c.series.truncate(1);
        c.series[0].values = vec![Some(3.0), Some(5.0), Some(7.0), Some(9.0)];
        let before = c.value_range().1;
        c.series[0].trendlines.push(Trendline { forward: Some(1.0), ..Default::default() });
        let after = c.value_range().1;
        assert!(after > before && after >= 11.0 - 1e-6, "{before} {after}");
    }

    #[test]
    fn axis_labels_use_the_format_and_language() {
        let mut c = Chart::sample(ChartType::Column);
        c.y_format = Some(r#"_-* #\ ##0\ "₽"_-;\-* #\ ##0\ "₽"_-;_-* "-"??\ "₽"_-;_-@_-"#.into());
        // Numbers follow the app's locale, not the chart's `c:lang` (as PowerPoint).
        c.lang = Some("ru-RU".into());
        let code = c.y_format.clone().unwrap_or_default();
        assert_eq!(c.axis_label(false, 800_000.0), crate::numfmt::format(&code, 800_000.0, None));
        assert_eq!(c.axis_label(false, 0.0), "- ₽");
        // No format: General.
        assert_eq!(c.axis_label(true, 2.5), "2.5");
        c.lang = None;
        assert_eq!(c.axis_label(true, 2.5), "2.5");
        // Data labels: the series' format, else the axis'.
        c.lang = Some("ru-RU".into());
        c.series[0].number_format = Some(r#"#,##0\ "₽""#.into());
        assert_eq!(c.data_label(&c.series[0], 516_600_000.0), "516,600,000 ₽");
        assert_eq!(c.data_label(&c.series[1], 0.0), "- ₽");
    }

    #[test]
    fn hidden_category_axis_survives_json() {
        let mut c = Chart::sample(ChartType::Column);
        assert!(serde_json::to_value(&c).ok().is_some_and(|v| v.get("xHidden").is_none()), "false is skipped");
        c.x_hidden = true;
        let back = serde_json::to_string(&c).ok().and_then(|s| serde_json::from_str::<Chart>(&s).ok());
        assert!(back.is_some_and(|b| b.x_hidden));
    }

    #[test]
    fn percent_line_area_types_and_axes() {
        for (kind, name, label) in
            [(ChartType::PercentLine, "percentLine", "100% Stacked Line"), (ChartType::PercentArea, "percentArea", "100% Stacked Area")]
        {
            assert!(kind.stacked() && kind.percent());
            assert_eq!(kind.label(), label);
            assert_eq!(serde_json::to_value(kind).ok(), Some(serde_json::json!(name)));
            let c = Chart::sample(kind);
            assert_eq!(c.value_range(), (0.0, 1.0));
            assert_eq!(c.axis_label(false, 1.0), "100%");
        }
    }

    #[test]
    fn full_percent_axes_count_in_percent() {
        let mut c = Chart::sample(ChartType::PercentColumn);
        assert_eq!(c.axis_label(false, 0.5), "50%");
        c.y_format = Some("0.0%".into());
        assert_eq!(c.axis_label(false, 0.5), "50.0%");
        let c = Chart::sample(ChartType::Column);
        assert_eq!(c.axis_label(false, 0.5), "0.5");
    }

    #[test]
    fn combo_axis_ranges() {
        // Spend in columns on the primary axis, clicks as a line on the secondary one.
        let mut c = Chart::sample(ChartType::Combo);
        c.series.truncate(2);
        c.series[0].kind = Some(ChartType::Column);
        c.series[0].values = vec![Some(200_000.0), Some(310_000.0)];
        c.series[1].kind = Some(ChartType::Line);
        c.series[1].values = vec![Some(6_000.0), Some(7_400.0)];
        c.series[1].secondary_axis = true;
        assert_eq!(c.axis_range(false), Some((0.0, 310_000.0)));
        assert_eq!(c.axis_range(true), Some((0.0, 7_400.0)));
        assert_eq!(c.series_kind(&c.series[1]), ChartType::Line);
        // Without a secondary series there is no secondary axis; a non-combo chart never has one.
        c.series[1].secondary_axis = false;
        assert_eq!(c.axis_range(true), None);
        let col = Chart::sample(ChartType::Column);
        assert_eq!(col.axis_range(false), Some(col.value_range()));
        assert_eq!(col.axis_range(true), None);
        assert!(!col.on_secondary(&col.series[0]));
    }

    #[test]
    fn sample_ranges() {
        let c = Chart::sample(ChartType::StackedColumn);
        let (_, hi) = c.value_range();
        assert!(hi > 10.0);
        assert_eq!(Chart::sample(ChartType::Pie).series.len(), 1);
    }
}

/// One histogram bin: `[lo, hi]` (the first bin is closed on both sides, later ones open on the
/// left, as Excel bins) and how many observations fall in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bin {
    pub lo: f64,
    pub hi: f64,
    pub count: usize,
}

/// Bins a histogram has at most (a hostile bin size cannot make millions).
pub const MAX_BINS: usize = 1000;

/// A box and whisker summary of one group: quartiles by Excel's exclusive method, whiskers at
/// the furthest points within 1.5 IQR of the box, and the points beyond them.
#[derive(Clone, Debug, PartialEq)]
pub struct BoxStats {
    pub low: f64,
    pub q1: f64,
    pub median: f64,
    pub q3: f64,
    pub high: f64,
    pub mean: f64,
    pub outliers: Vec<f64>,
}

impl Chart {
    /// The first series' finite observations.
    fn observations(&self) -> Vec<f64> {
        self.series.first().map(|s| s.values.iter().flatten().copied().filter(|v| v.is_finite()).collect()).unwrap_or_default()
    }

    /// The histogram's bins over the first series: by `bin_size`, else `bin_count`, else
    /// Scott's rule (3.49·σ·n^(-1/3)). Empty without observations.
    pub fn histogram_bins(&self) -> Vec<Bin> {
        let mut v = self.observations();
        if v.is_empty() {
            return vec![];
        }
        v.sort_by(f64::total_cmp);
        let (lo, hi) = (v[0], v[v.len() - 1]);
        let span = hi - lo;
        let n = v.len() as f64;
        let width = if let Some(w) = self.bin_size.filter(|w| w.is_finite() && *w > 0.0) {
            w
        } else if let Some(k) = self.bin_count.filter(|k| *k > 0) {
            span / f64::from(k)
        } else {
            let mean = v.iter().sum::<f64>() / n;
            let sd = (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0)).sqrt();
            3.49 * sd / n.cbrt()
        };
        let fixed = self.bin_count.filter(|k| *k > 0).filter(|_| self.bin_size.filter(|w| w.is_finite() && *w > 0.0).is_none());
        let count = if span <= 0.0 || !width.is_finite() || width <= 0.0 {
            1
        } else if let Some(k) = fixed {
            (k as usize).clamp(1, MAX_BINS)
        } else {
            ((span / width).ceil() as usize).clamp(1, MAX_BINS)
        };
        let width = if count == 1 && (span <= 0.0 || !width.is_finite() || width <= 0.0) { span.max(1.0) } else { width.max(span / MAX_BINS as f64) };
        let mut bins: Vec<Bin> = (0..count).map(|i| Bin { lo: lo + width * i as f64, hi: lo + width * (i + 1) as f64, count: 0 }).collect();
        for x in v {
            // (lo, hi] bins, the first one also holding the minimum.
            let mut i = (((x - lo) / width).ceil() as usize).saturating_sub(1).min(count - 1);
            // The division can round across an edge: settle on the bin whose stored bounds hold x.
            while i > 0 && x <= bins[i - 1].hi {
                i -= 1;
            }
            while i + 1 < count && x > bins[i].hi {
                i += 1;
            }
            if let Some(b) = bins.get_mut(i) {
                b.count += 1;
            }
        }
        bins
    }

    /// A histogram (or Pareto) as the chart that draws it: a column chart of the bin counts with
    /// touching columns, labelled by bin range. A Pareto sorts the bins by count and adds the
    /// cumulative percentage as a line on a 0–100 % secondary axis.
    pub fn histogram_view(&self) -> Chart {
        let mut bins = self.histogram_bins();
        let pareto = self.kind == ChartType::Pareto;
        if pareto {
            bins.sort_by_key(|b| std::cmp::Reverse(b.count));
        }
        let fmt = |v: f64| {
            let r = (v * 100.0).round() / 100.0;
            if (r - r.round()).abs() < 1e-9 { format!("{}", r.round() as i64) } else { format!("{r}") }
        };
        let first_lo = bins.iter().map(|b| b.lo).fold(f64::INFINITY, f64::min);
        let mut v = Chart {
            kind: if pareto { ChartType::Combo } else { ChartType::Column },
            categories: bins
                .iter()
                .map(|b| if b.lo <= first_lo { format!("[{}, {}]", fmt(b.lo), fmt(b.hi)) } else { format!("({}, {}]", fmt(b.lo), fmt(b.hi)) })
                .collect(),
            series: vec![],
            gap_width: 0.0,
            raw: None,
            verbatim: false,
            subtotals: vec![],
            ..self.clone()
        };
        let name = self.series.first().map(|s| s.name.clone()).unwrap_or_default();
        let base = self.series.first().cloned().unwrap_or_default();
        v.series.push(Series {
            name,
            values: bins.iter().map(|b| Some(b.count as f64)).collect(),
            kind: pareto.then_some(ChartType::Column),
            number_format: None,
            label_format_explicit: false,
            point_formats: vec![],
            ..base
        });
        if pareto {
            let total = bins.iter().map(|b| b.count).sum::<usize>().max(1) as f64;
            let mut run = 0.0;
            v.series.push(Series {
                name: "Cumulative %".into(),
                values: bins
                    .iter()
                    .map(|b| {
                        run += b.count as f64;
                        Some(run / total)
                    })
                    .collect(),
                kind: Some(ChartType::Line),
                secondary_axis: true,
                data_labels: Some(false),
                ..Default::default()
            });
            v.y2_min = Some(0.0);
            v.y2_max = Some(1.0);
            v.y2_major = Some(0.2);
            v.y2_format = Some("0%".into());
        }
        v.vary_colors = false;
        v
    }

    /// The box chart's groups (distinct category labels in order of appearance; one unnamed
    /// group without categories) and, per series, each group's summary (None when it has no
    /// points).
    ///
    /// Each value is put in its group's bucket once (groups are found by name in a map), and the
    /// series x groups result is held to [`MAX_BOX_CELLS`]: groups past it are left out.
    pub fn box_groups(&self) -> (Vec<String>, Vec<Vec<Option<BoxStats>>>) {
        let max_groups = (MAX_BOX_CELLS / self.series.len().max(1)).max(1);
        let mut groups: Vec<String> = Vec::new();
        let mut index: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        for c in &self.categories {
            if !index.contains_key(c.as_str()) && groups.len() < max_groups {
                index.insert(c, groups.len());
                groups.push(c.clone());
            }
        }
        if groups.is_empty() {
            groups.push(String::new());
            index.insert("", 0);
        }
        // A value past the categories belongs to the unnamed group, when there is one.
        let past_end = index.get("").copied();
        let stats = self
            .series
            .iter()
            .map(|s| {
                let mut buckets: Vec<Vec<f64>> = vec![Vec::new(); groups.len()];
                for (i, v) in s.values.iter().enumerate() {
                    let Some(v) = v.filter(|v| v.is_finite()) else { continue };
                    let g = match self.categories.get(i) {
                        Some(c) => index.get(c.as_str()).copied(),
                        None => past_end,
                    };
                    if let Some(b) = g.and_then(|g| buckets.get_mut(g)) {
                        b.push(v);
                    }
                }
                buckets.into_iter().map(|pts| box_stats_by(pts, self.inclusive_quartiles)).collect()
            })
            .collect();
        (groups, stats)
    }
}

/// Most series x group summaries [`Chart::box_groups`] makes.
pub const MAX_BOX_CELLS: usize = 1_000_000;

/// Widens the (min, max) extent `ext` to include `v`.
fn widen(ext: &mut (f64, f64), v: f64) {
    ext.0 = ext.0.min(v);
    ext.1 = ext.1.max(v);
}

/// Excel's QUARTILE.EXC position `p·(n+1)` (1-based) on sorted data, clamped to the ends.
fn quantile_exc(v: &[f64], p: f64) -> f64 {
    let n = v.len();
    let pos = (p * (n as f64 + 1.0)).clamp(1.0, n as f64);
    let i = pos.floor() as usize;
    let frac = pos - i as f64;
    let a = v[i.saturating_sub(1).min(n - 1)];
    let b = v[i.min(n - 1)];
    a + (b - a) * frac
}

/// Excel's QUARTILE.INC position `p·(n-1)` (0-based) on sorted data.
fn quantile_inc(v: &[f64], p: f64) -> f64 {
    let n = v.len();
    let pos = (p * (n as f64 - 1.0)).clamp(0.0, (n - 1) as f64);
    let i = pos.floor() as usize;
    let a = v[i.min(n - 1)];
    let b = v[(i + 1).min(n - 1)];
    a + (b - a) * (pos - i as f64)
}

/// The summary of one group's points, with exclusive quartiles.
pub fn box_stats(pts: Vec<f64>) -> Option<BoxStats> {
    box_stats_by(pts, false)
}

/// The summary of one group's points; `inclusive` picks QUARTILE.INC over QUARTILE.EXC.
pub fn box_stats_by(mut pts: Vec<f64>, inclusive: bool) -> Option<BoxStats> {
    if pts.is_empty() {
        return None;
    }
    pts.sort_by(f64::total_cmp);
    let q = |p: f64| if inclusive { quantile_inc(&pts, p) } else { quantile_exc(&pts, p) };
    let (q1, median, q3) = (q(0.25), q(0.5), q(0.75));
    let iqr = q3 - q1;
    let (lo_fence, hi_fence) = (q1 - 1.5 * iqr, q3 + 1.5 * iqr);
    let inside: Vec<f64> = pts.iter().copied().filter(|v| *v >= lo_fence && *v <= hi_fence).collect();
    let low = inside.first().copied().unwrap_or(q1).min(q1);
    let high = inside.last().copied().unwrap_or(q3).max(q3);
    let mean = pts.iter().sum::<f64>() / pts.len() as f64;
    let outliers = pts.iter().copied().filter(|v| *v < lo_fence || *v > hi_fence).collect();
    Some(BoxStats { low, q1, median, q3, high, mean, outliers })
}

/// A node of a treemap or sunburst hierarchy: its label, the total of the leaves under it, and
/// its children (none for a leaf, which names its category index).
#[derive(Clone, Debug, PartialEq)]
pub struct TreeNode {
    pub name: String,
    pub value: f64,
    pub leaf: Option<usize>,
    pub children: Vec<TreeNode>,
}

/// Levels of hierarchy a chart may have (a hostile file cannot nest deeper).
pub const MAX_LEVELS: usize = 16;

impl Chart {
    /// The label of category `i` as PowerPoint shows it: the category text, or, for numeric
    /// categories with a date/time format (`category_format`), the formatted date. Empty when out
    /// of range.
    pub fn category_label(&self, i: usize) -> String {
        let Some(text) = self.categories.get(i) else { return String::new() };
        if let Some(code) = self.category_format.as_deref().filter(|c| crate::numfmt::is_date_format(c))
            && let Ok(v) = text.trim().parse::<f64>()
            && v.is_finite()
        {
            // The 1904 system starts 1462 days after the 1900 one.
            return crate::numfmt::format(code, if self.date1904 { v + 1462.0 } else { v }, self.lang.as_deref());
        }
        text.clone()
    }

    /// The first series as a hierarchy: top-level nodes, each holding the consecutive
    /// categories that share its label, down to the leaves. Without outer levels every
    /// category is a top-level leaf. Negative and missing values count as zero.
    pub fn category_tree(&self) -> Vec<TreeNode> {
        let Some(s) = self.series.first() else { return vec![] };
        let n = self.categories.len().max(s.values.len());
        let levels: Vec<&Vec<String>> = self.category_levels.iter().take(MAX_LEVELS).collect();
        // Each leaf's path from the top level down, blanks filled from the row above.
        // Labels are shared, not copied: an outer label given once stands for every leaf under it.
        use std::rc::Rc;
        let empty: Rc<str> = Rc::from("");
        let mut last: Vec<Rc<str>> = vec![empty.clone(); levels.len()];
        let paths: Vec<Vec<Rc<str>>> = (0..n)
            .map(|i| {
                let mut path = Vec::with_capacity(levels.len() + 1);
                for (d, lv) in levels.iter().enumerate().rev() {
                    let l = lv.get(i).map(|x| x.trim()).unwrap_or("");
                    if !l.is_empty() {
                        last[d] = Rc::from(l);
                        // A new outer label starts fresh inner groups.
                        for inner in last.iter_mut().take(d) {
                            *inner = empty.clone();
                        }
                    }
                    path.push(last[d].clone());
                }
                path.push(self.categories.get(i).map_or_else(|| empty.clone(), |c| Rc::from(c.as_str())));
                path
            })
            .collect();
        let value = |i: usize| s.values.get(i).copied().flatten().filter(|v| v.is_finite()).unwrap_or(0.0).max(0.0);
        fn build(rows: &[(usize, &[std::rc::Rc<str>])], value: &dyn Fn(usize) -> f64) -> Vec<TreeNode> {
            let mut out: Vec<TreeNode> = Vec::new();
            let mut i = 0;
            while i < rows.len() {
                let (idx, path) = rows[i];
                if path.len() <= 1 {
                    out.push(TreeNode {
                        name: path.first().map(|p| p.to_string()).unwrap_or_default(),
                        value: value(idx),
                        leaf: Some(idx),
                        children: vec![],
                    });
                    i += 1;
                    continue;
                }
                let head = &path[0];
                let mut j = i;
                while j < rows.len() && rows[j].1.len() > 1 && &rows[j].1[0] == head {
                    j += 1;
                }
                let sub: Vec<(usize, &[std::rc::Rc<str>])> = rows[i..j].iter().map(|(k, p)| (*k, &p[1..])).collect();
                let children = build(&sub, value);
                out.push(TreeNode { name: head.to_string(), value: children.iter().map(|c| c.value).sum(), leaf: None, children });
                i = j;
            }
            out
        }
        let rows: Vec<(usize, &[Rc<str>])> = paths.iter().enumerate().map(|(i, p)| (i, p.as_slice())).collect();
        build(&rows, &value)
    }
}

#[cfg(test)]
mod chartex_tests {
    use super::*;

    fn obs(v: &[f64]) -> Chart {
        Chart {
            kind: ChartType::Histogram,
            series: vec![Series { values: v.iter().map(|x| Some(*x)).collect(), ..Default::default() }],
            ..Default::default()
        }
    }

    #[test]
    fn histogram_bins_by_count_size_and_scott() {
        let mut c = obs(&[1.0, 2.0, 2.0, 3.0, 4.0, 5.0, 9.0]);
        c.bin_count = Some(4);
        let b = c.histogram_bins();
        assert_eq!(b.len(), 4);
        assert_eq!((b[0].lo, b[0].hi), (1.0, 3.0));
        // (lo, hi] bins with the minimum in the first: 1, 2, 2, 3 | 4, 5 | - | 9.
        assert_eq!(b.iter().map(|b| b.count).collect::<Vec<_>>(), vec![4, 2, 0, 1]);
        c.bin_count = None;
        c.bin_size = Some(5.0);
        assert_eq!(c.histogram_bins().iter().map(|b| b.count).collect::<Vec<_>>(), vec![6, 1]);
        c.bin_size = None;
        let auto = c.histogram_bins();
        assert!(!auto.is_empty() && auto.iter().map(|b| b.count).sum::<usize>() == 7);
        // A tiny bin size is capped; one value gives one bin.
        c.bin_size = Some(1e-12);
        assert!(c.histogram_bins().len() <= MAX_BINS);
        assert_eq!(obs(&[3.0]).histogram_bins(), vec![Bin { lo: 3.0, hi: 4.0, count: 1 }]);
        assert!(obs(&[]).histogram_bins().is_empty());
    }

    #[test]
    fn histogram_fixed_bin_count_is_exact_despite_float_rounding() {
        let mut c = obs(&[0.0, 1.0, 2.1]);
        c.bin_count = Some(7);
        assert_eq!(c.histogram_bins().len(), 7);
    }

    #[test]
    fn histogram_value_on_a_bin_edge_counts_in_that_bin() {
        let mut c = obs(&[0.0, 2.1, 3.0]);
        c.bin_size = Some(0.3);
        let bins = c.histogram_bins();
        let own = bins.iter().find(|b| b.lo < 2.1 && 2.1 <= b.hi).expect("a bin holds 2.1");
        assert_eq!(own.count, 1, "2.1 must be counted in ({}, {}]", own.lo, own.hi);
        assert_eq!(bins.iter().map(|b| b.count).sum::<usize>(), 3);
    }

    #[test]
    fn pareto_view_sorts_bins_and_adds_the_cumulative_line() {
        let mut c = obs(&[1.0, 5.0, 5.0, 5.0, 9.0, 9.0]);
        c.kind = ChartType::Pareto;
        c.bin_count = Some(3);
        let v = c.histogram_view();
        assert_eq!(v.kind, ChartType::Combo);
        assert_eq!(v.series[0].values, vec![Some(3.0), Some(2.0), Some(1.0)]);
        let cum = &v.series[1];
        assert!(cum.secondary_axis && cum.kind == Some(ChartType::Line));
        assert_eq!(cum.values.last(), Some(&Some(1.0)));
        assert_eq!(v.categories[0], "(3.67, 6.33]");
    }

    #[test]
    fn box_stats_use_exclusive_quartiles_and_fence_outliers() {
        let b = box_stats(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 100.0]).unwrap();
        // QUARTILE.EXC on 8 points: positions 2.25, 4.5, 6.75.
        assert_eq!((b.q1, b.median, b.q3), (2.25, 4.5, 6.75));
        assert_eq!(b.outliers, vec![100.0]);
        assert_eq!((b.low, b.high), (1.0, 7.0));
        assert!(box_stats(vec![]).is_none());
        let one = box_stats(vec![5.0]).unwrap();
        assert_eq!((one.low, one.q1, one.median, one.q3, one.high), (5.0, 5.0, 5.0, 5.0, 5.0));
    }

    #[test]
    fn inclusive_quartiles_follow_quartile_inc() {
        let b = box_stats_by(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 100.0], true).unwrap();
        // QUARTILE.INC on 8 points: positions 1.75, 3.5, 5.25 (0-based).
        assert_eq!((b.q1, b.median, b.q3), (2.75, 4.5, 6.25));
    }

    #[test]
    fn category_tree_groups_runs_and_fills_blank_parents() {
        let mut c = Chart::sample(ChartType::Treemap);
        let t = c.category_tree();
        assert_eq!(t.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["Q1", "Q2", "Q3"]);
        assert_eq!(t[0].children.len(), 3);
        assert_eq!(t[0].children[1].leaf, Some(1));
        assert!((t[0].value - (4.2 + 2.8 + 3.6)).abs() < 1e-9);
        // Blank parents continue the label above; two outer levels nest.
        c.category_levels = vec![
            vec!["a".into(), "".into(), "b".into(), "".into(), "c".into(), "".into(), "".into(), "".into()],
            vec!["H1".into(), "".into(), "".into(), "".into(), "H2".into(), "".into(), "".into(), "".into()],
        ];
        let t = c.category_tree();
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].children.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(t[1].children[0].children.len(), 4);
        // No levels: every category is a leaf.
        c.category_levels.clear();
        assert!(c.category_tree().iter().all(|n| n.leaf.is_some()));
    }

    #[test]
    fn large_box_hierarchy_and_stacked_charts_take_linear_work() {
        // 50,000 distinct categories in one series: grouped through a map, one pass.
        let n = 50_000;
        let mut c = Chart::sample(ChartType::BoxWhisker);
        c.series.truncate(1);
        c.categories = (0..n).map(|i| format!("g{i}")).collect();
        c.series[0].values = (0..n).map(|i| Some(i as f64)).collect();
        let (groups, stats) = c.box_groups();
        assert_eq!((groups.len(), stats[0].len()), (n, n));
        assert!(stats[0].iter().all(Option::is_some));
        // 2,000 series cap the groups so the result stays within MAX_BOX_CELLS.
        c.series = vec![c.series[0].clone(); 2000];
        let (groups, stats) = c.box_groups();
        assert_eq!(groups.len(), MAX_BOX_CELLS / 2000);
        assert!(stats.iter().all(|s| s.len() == groups.len()));
        // One long outer label over 50,000 leaves is shared, not copied per leaf.
        let mut t = Chart::sample(ChartType::Treemap);
        t.series.truncate(1);
        t.categories = (0..n).map(|i| format!("c{i}")).collect();
        t.series[0].values = (0..n).map(|_| Some(1.0)).collect();
        let mut outer = vec![String::new(); n];
        outer[0] = "o".repeat(1 << 16);
        t.category_levels = vec![outer];
        let tree = t.category_tree();
        assert_eq!(tree.len(), 1);
        assert_eq!(tree[0].children.len(), n);
        // Stacked sums over many sparse series.
        let mut st = Chart::sample(ChartType::StackedBar);
        st.categories = (0..n).map(|i| i.to_string()).collect();
        st.series = (0..2000).map(|k| Series { values: vec![Some(1.0); if k == 0 { n } else { 1 }], ..Default::default() }).collect();
        assert!(st.value_range().1 >= 2000.0, "{:?}", st.value_range());
    }

    #[test]
    fn box_groups_follow_category_labels() {
        let c = Chart::sample(ChartType::BoxWhisker);
        let (groups, stats) = c.box_groups();
        assert_eq!(groups, vec!["Group A".to_string(), "Group B".to_string()]);
        assert_eq!(stats.len(), 2);
        assert!(stats.iter().all(|s| s.len() == 2 && s.iter().all(Option::is_some)));
    }
}
