use serde::{Deserialize, Serialize};

/// Marks value-axis settings computed by presentlib before writing a locked native axis.
pub const REFERENCE_LINE_EXT_URI: &str = "https://presentlib.com/ooxml/reference-line";
pub const COMPUTED_AXIS_EXT_URI: &str = "https://presentlib.com/ooxml/computed-axis";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartKind {
    Bar,
    Column,
    StackedBar,
    StackedColumn,
    StackedBar100,
    StackedColumn100,
    Line,
    Area,
    StackedArea,
    Pie,
    Doughnut,
    Scatter,
    Bubble,
    Radar,
    Combo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeriesKind {
    Column,
    Line,
    Area,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrendlineKind {
    Linear,
    Exponential,
    Logarithmic,
    Polynomial(u32),
    Power,
    MovingAverage(u32),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrendlineSpec {
    pub kind: TrendlineKind,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default = "default_true")]
    pub dashed: bool,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub display_eq: bool,
    #[serde(default)]
    pub display_r2: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AxisPos {
    Bottom,
    Left,
    Top,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AxisScale {
    #[default]
    Linear,
    Log,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TickMark {
    #[default]
    None,
    Inside,
    Outside,
    Cross,
}

impl TickMark {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "none" | "off" | "false" => Some(Self::None),
            "in" | "inside" => Some(Self::Inside),
            "out" | "outside" => Some(Self::Outside),
            "cross" | "both" => Some(Self::Cross),
            _ => None,
        }
    }

    pub fn ooxml_val(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Inside => "in",
            Self::Outside => "out",
            Self::Cross => "cross",
        }
    }

    pub fn html_name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Inside => "inside",
            Self::Outside => "outside",
            Self::Cross => "cross",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AxisAutoscale {
    /// Emit resolved numeric bounds and intervals so browser preview and PowerPoint match.
    #[default]
    Locked,
    /// Omit unauthored bounds and intervals in OOXML so PowerPoint rescales on Edit Data.
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridlineDash {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

impl GridlineDash {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "solid" => Some(Self::Solid),
            "dash" | "dashed" => Some(Self::Dashed),
            "dot" | "dotted" | "sysdot" => Some(Self::Dotted),
            _ => None,
        }
    }

    pub fn ooxml_val(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Dashed => "dash",
            Self::Dotted => "sysDot",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GridlineStyle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_pt: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dash: Option<GridlineDash>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkerStyle {
    None,
    Circle,
    Square,
    Diamond,
    Triangle,
    Auto,
}

impl MarkerStyle {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "none" | "off" | "false" => Some(Self::None),
            "circle" | "dot" => Some(Self::Circle),
            "square" => Some(Self::Square),
            "diamond" => Some(Self::Diamond),
            "triangle" => Some(Self::Triangle),
            "auto" | "true" => Some(Self::Auto),
            _ => None,
        }
    }

    pub fn ooxml_val(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Circle => "circle",
            Self::Square => "square",
            Self::Diamond => "diamond",
            Self::Triangle => "triangle",
            Self::Auto => "auto",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartAxis {
    pub pos: AxisPos,
    pub title: Option<String>,
    pub visible: bool,
    pub gridlines: bool,
    pub min: Option<f64>,
    pub max: Option<f64>,
    #[serde(default)]
    pub scale: AxisScale,
    pub log_base: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub major_unit: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_interval: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minor_unit: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub major_tick_mark: Option<TickMark>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minor_tick_mark: Option<TickMark>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub major_gridlines: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minor_gridlines: Option<bool>,
    #[serde(default)]
    pub autoscale: AxisAutoscale,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gridline_style: Option<GridlineStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minor_gridline_style: Option<GridlineStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<crate::document::SourceElement>,
}

impl Default for ChartAxis {
    fn default() -> Self {
        Self {
            pos: AxisPos::Left,
            title: None,
            visible: true,
            gridlines: true,
            min: None,
            max: None,
            scale: AxisScale::Linear,
            log_base: None,
            format: None,
            major_unit: None,
            label_interval: None,
            minor_unit: None,
            major_tick_mark: None,
            minor_tick_mark: None,
            major_gridlines: None,
            minor_gridlines: None,
            autoscale: AxisAutoscale::Locked,
            gridline_style: None,
            minor_gridline_style: None,
            source: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReferenceLine {
    pub axis: AxisPos,
    pub value: f64,
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_size_pt: Option<f32>,
    pub color: Option<String>,
    #[serde(default = "default_true")]
    pub dashed: bool,
}

impl ReferenceLine {
    pub fn label_size(&self) -> f32 {
        self.label_size_pt.unwrap_or(8.5)
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LegendPos {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartLegend {
    pub visible: bool,
    pub pos: LegendPos,
}

impl Default for ChartLegend {
    fn default() -> Self {
        Self {
            visible: true,
            pos: LegendPos::Bottom,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct DataLabels {
    pub visible: bool,
    pub color: Option<String>,
    pub show_percent: bool,
    pub format: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LineLabelPosition {
    Above,
    Below,
    Left,
    Right,
}

impl LineLabelPosition {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "above" | "t" => Some(Self::Above),
            "below" | "b" => Some(Self::Below),
            "left" | "l" => Some(Self::Left),
            "right" | "r" => Some(Self::Right),
            _ => None,
        }
    }

    pub fn ooxml(self) -> &'static str {
        match self {
            Self::Above => "t",
            Self::Below => "b",
            Self::Left => "l",
            Self::Right => "r",
        }
    }

    pub fn html(self) -> &'static str {
        match self {
            Self::Above => "above",
            Self::Below => "below",
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PlotArea {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Editable label offset from a chart data point in points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartCallout {
    pub series: usize,
    pub point: usize,
    pub dx: f32,
    pub dy: f32,
    pub text: String,
}

fn deserialize_points<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Vec<f64>, D::Error> {
    Ok(Vec::<Option<f64>>::deserialize(input)?
        .into_iter()
        .map(|value| value.unwrap_or(f64::NAN))
        .collect())
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ChartSeries {
    pub name: String,
    pub color: Option<String>,
    /// Y values (or slice values for pie/doughnut).
    #[serde(deserialize_with = "deserialize_points")]
    pub values: Vec<f64>,
    /// Optional X coordinates for scatter/bubble charts.
    #[serde(deserialize_with = "deserialize_points")]
    pub x_values: Vec<f64>,
    /// Optional bubble sizes for bubble charts.
    #[serde(deserialize_with = "deserialize_points")]
    pub sizes: Vec<f64>,
    /// Optional per-series override for data labels.
    pub show_values: Option<bool>,
    pub label_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_position: Option<LineLabelPosition>,
    pub format: Option<String>,
    /// Optional 0-based point indices to selectively show data labels for.
    #[serde(default)]
    pub label_points: Vec<usize>,
    /// Optional per-series visualization kind (used in combo charts).
    #[serde(default)]
    pub kind: Option<SeriesKind>,
    /// Plot this series against the secondary right-hand Y-axis.
    #[serde(default)]
    pub secondary_axis: bool,
    /// Optional trendlines attached to this series.
    #[serde(default)]
    pub trendlines: Vec<TrendlineSpec>,
    /// Optional native error bars (Cartesian charts only).
    #[serde(default)]
    pub error_bars: Option<ErrorBars>,
    /// Horizontal error bars on scatter charts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_error_bars: Option<ErrorBars>,
    /// Optional marker symbol override for line/scatter/combo series.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker: Option<MarkerStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connect_points: Option<bool>,
    /// Curve the stroke joining points in a line or scatter series.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub smooth: bool,
}

impl ChartSeries {
    pub fn point_label_position(&self, chart: &ChartSpec) -> Option<LineLabelPosition> {
        self.label_position.or(chart.line_label_position)
    }
    pub fn scatter_connects_points(&self) -> bool {
        self.connect_points
            .unwrap_or(self.marker == Some(MarkerStyle::None))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ErrorBarKind {
    Fixed {
        value: f64,
    },
    Percentage {
        value: f64,
    },
    Custom {
        #[serde(deserialize_with = "deserialize_points")]
        plus: Vec<f64>,
        #[serde(deserialize_with = "deserialize_points")]
        minus: Vec<f64>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ErrorBars {
    pub kind: ErrorBarKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(
        default,
        alias = "both_directions",
        deserialize_with = "deserialize_error_direction"
    )]
    pub direction: ErrorBarDirection,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ErrorBarDirection {
    #[default]
    Both,
    Plus,
    Minus,
}

impl ErrorBarDirection {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "both" => Some(Self::Both),
            "plus" => Some(Self::Plus),
            "minus" => Some(Self::Minus),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Both => "both",
            Self::Plus => "plus",
            Self::Minus => "minus",
        }
    }

    pub fn includes_plus(self) -> bool {
        self != Self::Minus
    }

    pub fn includes_minus(self) -> bool {
        self != Self::Plus
    }
}

fn deserialize_error_direction<'de, D: serde::Deserializer<'de>>(
    input: D,
) -> Result<ErrorBarDirection, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Direction {
        Current(ErrorBarDirection),
        Legacy(bool),
    }

    Ok(match Direction::deserialize(input)? {
        Direction::Current(direction) => direction,
        Direction::Legacy(true) => ErrorBarDirection::Both,
        Direction::Legacy(false) => ErrorBarDirection::Plus,
    })
}

/// Resolved typography for an editable chart and its text-bearing children.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChartTypography {
    pub scale: f32,
    pub chart_pt: Option<f32>,
    pub axes_pt: [Option<f32>; 4],
    pub legend_pt: Option<f32>,
    pub labels_pt: Option<f32>,
    #[serde(skip)]
    pub children: Vec<crate::document::SourceElement>,
}

impl Default for ChartTypography {
    fn default() -> Self {
        Self {
            scale: 1.0,
            chart_pt: None,
            axes_pt: [None; 4],
            legend_pt: None,
            labels_pt: None,
            children: Vec::new(),
        }
    }
}

impl ChartTypography {
    pub fn is_default(&self) -> bool {
        self.scale == 1.0
            && self.chart_pt.is_none()
            && self.axes_pt.iter().all(Option::is_none)
            && self.legend_pt.is_none()
            && self.labels_pt.is_none()
    }

    pub fn axis_index(pos: AxisPos) -> usize {
        match pos {
            AxisPos::Left => 0,
            AxisPos::Right => 1,
            AxisPos::Bottom => 2,
            AxisPos::Top => 3,
        }
    }

    pub fn axis_size(&self, pos: AxisPos, default: f32) -> f32 {
        self.axes_pt[Self::axis_index(pos)]
            .or(self.chart_pt)
            .unwrap_or(default * self.scale)
    }

    pub fn legend_size(&self) -> f32 {
        self.legend_pt.or(self.chart_pt).unwrap_or(9.0 * self.scale)
    }

    pub fn label_size(&self) -> f32 {
        self.labels_pt
            .or(self.chart_pt)
            .unwrap_or(10.0 * self.scale)
    }

    pub fn title_size(&self, default: f32) -> f32 {
        self.chart_pt.unwrap_or(default * self.scale)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartSpec {
    pub kind: ChartKind,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rtl: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    #[serde(default, skip_serializing_if = "ChartTypography::is_default")]
    pub typography: Box<ChartTypography>,
    pub title: Option<String>,
    pub categories: Vec<String>,
    pub series: Vec<ChartSeries>,
    /// Per-slice colors (pie/doughnut) or palette overrides.
    pub colors: Vec<String>,
    /// Doughnut hole percentage (10..90).
    pub hole_pct: u32,
    /// Bar/column gap width percentage (0..500).
    pub gap_width: u32,
    /// First slice angle in degrees (pie/doughnut).
    pub first_angle: u32,
    pub axes: Vec<ChartAxis>,
    pub legend: ChartLegend,
    pub data_labels: DataLabels,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_label_position: Option<LineLabelPosition>,
    pub plot_area: Option<PlotArea>,
    #[serde(default)]
    pub ref_lines: Vec<ReferenceLine>,
    /// Native category chart data table. Supported by bar/column/line/area charts.
    #[serde(default)]
    pub data_table: bool,
    #[serde(default)]
    pub callouts: Vec<ChartCallout>,
    /// Native Office ChartEx layout and data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chart_ex: Option<ChartExSpec>,
}

/// ChartEx uses a single value series and a layout-specific hierarchy of labeled entries.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartExKind {
    #[default]
    Waterfall,
    Funnel,
    Treemap,
    /// A native ChartEx clustered-column series with binning properties.
    Histogram,
    /// Raw, named observations grouped into native box-and-whisker samples.
    BoxWhisker,
    Sunburst,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartExQuartileMethod {
    #[default]
    Inclusive,
    Exclusive,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartExEntry {
    pub label: String,
    pub value: f64,
    /// Waterfall only: mark this row as an explicit cumulative total/subtotal.
    #[serde(default)]
    pub total: bool,
    /// Treemap only: slash-delimited parent path, such as `Group/Leaf`.
    #[serde(default)]
    pub path: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ChartExSpec {
    pub kind: ChartExKind,
    #[serde(default)]
    pub entries: Vec<ChartExEntry>,
    /// Native histogram bin width. Required for `Histogram`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bin_width: Option<f64>,
    /// Native box-and-whisker quartile convention.
    #[serde(default)]
    pub quartile_method: ChartExQuartileMethod,
}

impl Default for ChartSpec {
    fn default() -> Self {
        Self {
            kind: ChartKind::Column,
            rtl: false,
            lang: None,
            font_family: None,
            typography: Box::default(),
            title: None,
            categories: Vec::new(),
            series: Vec::new(),
            colors: Vec::new(),
            hole_pct: 65,
            gap_width: 80,
            first_angle: 0,
            axes: Vec::new(),
            legend: ChartLegend::default(),
            data_labels: DataLabels::default(),
            line_label_position: None,
            plot_area: None,
            ref_lines: Vec::new(),
            data_table: false,
            callouts: Vec::new(),
            chart_ex: None,
        }
    }
}

impl ChartSpec {
    pub fn category_font_size(&self) -> f32 {
        let (pos, default) = match self.kind {
            ChartKind::Bar | ChartKind::StackedBar | ChartKind::StackedBar100 => {
                (AxisPos::Left, 10.5)
            }
            ChartKind::Radar => (AxisPos::Bottom, 9.5),
            _ => (AxisPos::Bottom, 10.0),
        };
        self.typography.axis_size(pos, default)
    }

    /// Whether the chart uses the combo renderer, including implicit mixed series and axes.
    pub fn uses_combo_plot(&self) -> bool {
        match self.kind {
            ChartKind::Combo => true,
            ChartKind::Column | ChartKind::Line | ChartKind::Area => self
                .series
                .iter()
                .any(|series| series.kind.is_some() || series.secondary_axis),
            _ => false,
        }
    }

    pub fn validate_native_features(&self) -> Result<(), String> {
        if let Some(chart) = &self.chart_ex {
            if !self.ref_lines.is_empty() {
                return Err("reference lines are not supported on native ChartEx charts".into());
            }
            if self.data_table
                || !self.callouts.is_empty()
                || self.series.iter().any(|series| series.error_bars.is_some())
            {
                return Err(
                    "ChartEx layouts do not support chart data tables, error bars, or callouts"
                        .into(),
                );
            }
            if chart.kind == ChartExKind::Histogram && self.series.len() > 1 {
                return Err("ChartEx histogram supports exactly one raw value series".into());
            }
            if chart.kind == ChartExKind::BoxWhisker && self.series.len() > 1 {
                return Err("ChartEx box-and-whisker supports exactly one raw value series".into());
            }
            if chart.kind == ChartExKind::Waterfall
                && let Some(axis) = self
                    .axes
                    .iter()
                    .find(|axis| matches!(axis.pos, AxisPos::Left | AxisPos::Right))
                && (axis.min.is_some_and(|min| !min.is_finite())
                    || axis.max.is_some_and(|max| !max.is_finite())
                    || axis.min.zip(axis.max).is_some_and(|(min, max)| min >= max))
            {
                return Err(
                    "waterfall value axis needs finite bounds with min less than max".into(),
                );
            }
            return chart.validate();
        }
        let category_chart = matches!(
            self.kind,
            ChartKind::Bar
                | ChartKind::Column
                | ChartKind::StackedBar
                | ChartKind::StackedColumn
                | ChartKind::StackedBar100
                | ChartKind::StackedColumn100
                | ChartKind::Line
                | ChartKind::Area
                | ChartKind::StackedArea
        );
        if self.data_table && self.uses_combo_plot() {
            return Err(
                "data-table is unsupported on combo charts, including charts with mixed series kinds or a secondary axis"
                    .into(),
            );
        }
        if self.data_table && !category_chart {
            return Err(
                "data-table is supported only on category bar, column, line, and area charts"
                    .into(),
            );
        }
        for (series_idx, series) in self.series.iter().enumerate() {
            if series.x_error_bars.is_some() && self.kind != ChartKind::Scatter {
                return Err(format!(
                    "x-axis error-bars require a scatter chart (series {})",
                    series_idx + 1
                ));
            }
            if series.error_bars.is_some()
                && !category_chart
                && !matches!(self.kind, ChartKind::Combo | ChartKind::Scatter)
            {
                return Err(format!(
                    "error-bars are unsupported for {:?} charts (series {})",
                    self.kind,
                    series_idx + 1
                ));
            }
            for bars in [&series.error_bars, &series.x_error_bars]
                .into_iter()
                .flatten()
            {
                let magnitude = |v: f64| v.is_finite() && v >= 0.0;
                let range = |values: &[f64], required: bool| {
                    (!required && values.is_empty())
                        || (values.len() == series.values.len()
                            && values.iter().zip(&series.values).enumerate().all(
                                |(idx, (&error, &y))| {
                                    magnitude(error)
                                        || (error.is_nan()
                                            && (y.is_nan()
                                                || (self.kind == ChartKind::Scatter
                                                    && series
                                                        .x_values
                                                        .get(idx)
                                                        .is_some_and(|x| x.is_nan()))))
                                },
                            ))
                };
                let values_ok = match &bars.kind {
                    ErrorBarKind::Fixed { value } | ErrorBarKind::Percentage { value } => {
                        magnitude(*value)
                    }
                    ErrorBarKind::Custom { plus, minus } => {
                        range(plus, bars.direction.includes_plus())
                            && range(minus, bars.direction.includes_minus())
                    }
                };
                if !values_ok {
                    return Err(format!(
                        "error-bar values for series {} must be finite and nonnegative; custom ranges must match the series value count",
                        series_idx + 1
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn supports_callouts(&self) -> bool {
        self.chart_ex.is_none()
            && matches!(self.kind, ChartKind::Column | ChartKind::Line)
            && self
                .series
                .iter()
                .all(|series| series.kind.is_none() && !series.secondary_axis)
    }
}

pub const MAX_TREEMAP_DEPTH: usize = 16;
const MAX_HISTOGRAM_BINS: usize = 4096;

impl ChartExSpec {
    pub fn validate(&self) -> Result<(), String> {
        if self.entries.is_empty() {
            return Err("at least one ChartEx data entry is required".into());
        }
        if self.entries.iter().any(|entry| !entry.value.is_finite()) {
            return Err("ChartEx values must be finite numbers".into());
        }
        if matches!(self.kind, ChartExKind::Treemap | ChartExKind::Sunburst)
            && self
                .entries
                .iter()
                .any(|entry| entry.path.len() > MAX_TREEMAP_DEPTH)
        {
            return Err(format!(
                "ChartEx hierarchy depth exceeds maximum of {MAX_TREEMAP_DEPTH}"
            ));
        }
        if matches!(
            self.kind,
            ChartExKind::Funnel | ChartExKind::Treemap | ChartExKind::Sunburst
        ) && self.entries.iter().any(|entry| entry.value < 0.0)
        {
            return Err("funnel, treemap, and sunburst values must be nonnegative".into());
        }
        if matches!(self.kind, ChartExKind::Treemap | ChartExKind::Sunburst)
            && self.entries.iter().all(|entry| entry.value == 0.0)
        {
            return Err("ChartEx hierarchy values must have a positive total".into());
        }
        if self.kind == ChartExKind::Histogram {
            let Some(width) = self
                .bin_width
                .filter(|width| width.is_finite() && *width > 0.0)
            else {
                return Err("histogram bin-width must be a finite positive number".into());
            };
            let min = self
                .entries
                .iter()
                .map(|entry| entry.value)
                .fold(f64::INFINITY, f64::min);
            let max = self
                .entries
                .iter()
                .map(|entry| entry.value)
                .fold(f64::NEG_INFINITY, f64::max);
            let origin = (min / width).floor() * width;
            let span = (max - origin) / width;
            if !origin.is_finite()
                || !span.is_finite()
                || span < 0.0
                || span >= MAX_HISTOGRAM_BINS as f64
            {
                return Err(format!(
                    "histogram bin-width would create more than {MAX_HISTOGRAM_BINS} bins or non-finite boundaries"
                ));
            }
        } else if self.bin_width.is_some() {
            return Err("bin-width is only supported for ChartEx histograms".into());
        }
        if self.kind == ChartExKind::BoxWhisker
            && self
                .entries
                .iter()
                .any(|entry| entry.label.trim().is_empty())
        {
            return Err("box-and-whisker observations require a sample name".into());
        }
        Ok(())
    }
}
