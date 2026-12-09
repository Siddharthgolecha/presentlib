//! Core intermediate representation (IR), units, themes, CSS AST, and diagnostics for presentlib.

pub mod chart;
pub mod css;
pub mod document;
pub mod dom;
pub mod highlight;
pub mod icons;
pub mod smartart;
pub mod template;
pub mod text;
pub mod theme;
pub mod units;

pub use chart::{
    AxisPos, AxisScale, ChartAxis, ChartKind, ChartLegend, ChartSeries, ChartSpec, DataLabels,
    LegendPos, PlotArea, ReferenceLine, SeriesKind, TrendlineKind, TrendlineSpec,
};

pub use css::{
    Combinator, ComplexSelector, CompoundSelector, Declaration, FontFaceRule, Gradient,
    GradientKind, GradientStop, PseudoClass, Shadow, StyleRule, Stylesheet,
};
pub use template::{
    TemplateError, TemplatePackage, TemplatePlaceholder, TemplateSlideLayout, TemplateZipEntry,
};
pub use document::{
    Align, Animation, AnimationKind, AnimationTrigger, ArrowHead, BulletItem, BulletMarker,
    ConnectorRouting, Deck, DeckMetadata, Diagnostic, DiagnosticLevel, Direction, HAlign, ImageFit,
    Justify, MediaKind, Node, NodeKind, NoteBlock, RichSpan, ShapeKind, Slide, SlideLayoutDef,
    SlideSection, SlideSize, SourceSpan, TableBorder, TableCell, TextField, Transition,
    TransitionKind, VAlign,
};
pub use dom::{RawElement, RawNode};
pub use smartart::{
    SmartArtColorScheme, SmartArtDirection, SmartArtItem, SmartArtKind, SmartArtQuickStyle,
    SmartArtRole, SmartArtSpec,
};
pub use theme::{Color, TextStyle, Theme, Weight};
pub use units::{Length, Spacing};
