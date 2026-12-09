//! Core intermediate representation (IR), units, themes, CSS AST, and diagnostics for presentlib.

pub mod chart;
pub mod css;
pub mod document;
pub mod dom;
pub mod highlight;
pub mod smartart;
pub mod text;
pub mod theme;
pub mod units;

pub use chart::{
    AxisPos, AxisScale, ChartAxis, ChartKind, ChartLegend, ChartSeries, ChartSpec, DataLabels,
    LegendPos, PlotArea, ReferenceLine, SeriesKind, TrendlineKind, TrendlineSpec,
};

pub use css::{
    Combinator, ComplexSelector, CompoundSelector, Declaration, Gradient, GradientStop,
    PseudoClass, Shadow, StyleRule, Stylesheet,
};
pub use document::{
    Align, Animation, AnimationKind, AnimationTrigger, ArrowHead, BulletItem, BulletMarker,
    ConnectorRouting, Deck, Diagnostic, DiagnosticLevel, Direction, HAlign, ImageFit, Justify,
    Node, NodeKind, RichSpan, ShapeKind, Slide, SlideLayoutDef, SlideSize, SourceSpan, TableBorder,
    TableCell, TextField, Transition, TransitionKind, VAlign,
};
pub use dom::{RawElement, RawNode};
pub use smartart::{
    SmartArtColorScheme, SmartArtDirection, SmartArtItem, SmartArtKind, SmartArtQuickStyle,
    SmartArtRole, SmartArtSpec,
};
pub use theme::{Color, TextStyle, Theme, Weight};
pub use units::{Length, Spacing};
