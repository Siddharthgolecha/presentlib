//! Core intermediate representation (IR), units, themes, CSS AST, and diagnostics for presentlib.

pub mod chart;
pub mod css;
pub mod document;
pub mod dom;
pub mod theme;
pub mod units;

pub use chart::{
    AxisPos, ChartAxis, ChartKind, ChartLegend, ChartSeries, ChartSpec, DataLabels, LegendPos,
    PlotArea,
};

pub use css::{
    Combinator, ComplexSelector, CompoundSelector, Declaration, Gradient, GradientStop, PseudoClass,
    Shadow, StyleRule, Stylesheet,
};
pub use document::{
    Align, Animation, AnimationKind, BulletItem, BulletMarker, Deck, Diagnostic, DiagnosticLevel,
    HAlign, ImageFit, Justify, Node, NodeKind, RichSpan, ShapeKind, Slide, SlideSize, SourceSpan,
    TableBorder, TableCell, TextField, Transition, TransitionKind, VAlign,
};
pub use dom::{RawElement, RawNode};
pub use theme::{Color, TextStyle, Theme, Weight};
pub use units::{Length, Spacing};
