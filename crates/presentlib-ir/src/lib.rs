//! Core intermediate representation (IR), units, themes, CSS AST, and diagnostics for presentlib.

pub mod animation;
pub mod assets;
pub mod audio;
pub mod captions;
pub mod chart;
#[doc(hidden)]
pub mod component;
pub mod css;
pub mod document;
pub mod dom;
pub mod fonts;
pub mod freeform;
pub mod highlight;
pub mod icons;
pub mod line_spacing;
pub mod links;
pub mod model3d;
pub mod picture_mask;
pub mod security;
pub mod smartart;
pub mod template;
pub mod text;
pub mod theme;
pub mod transition;
pub mod units;

/// Resolve authored column weights into a shared normalized width vector. Invalid
/// vectors retain the historical equal-column behavior.
pub fn table_column_fractions(weights: &[f32], cols: usize) -> Vec<f32> {
    if cols == 0 {
        return Vec::new();
    }
    let valid = weights.len() == cols && weights.iter().all(|w| w.is_finite() && *w > 0.0);
    let values: Vec<f32> = if valid {
        weights.to_vec()
    } else {
        vec![1.0; cols]
    };
    let sum: f32 = values.iter().sum();
    values.into_iter().map(|v| v / sum).collect()
}

pub use assets::{
    AssetError, AssetLimits, AssetProvider, AssetSource, FsAssets, MemoryAssets,
    is_external_reference, normalize_asset_path, resolve_relative,
};
pub use chart::{
    AxisAutoscale, AxisPos, AxisScale, ChartAxis, ChartCallout, ChartExEntry, ChartExKind,
    ChartExQuartileMethod, ChartExSpec, ChartKind, ChartLegend, ChartSeries, ChartSpec, DataLabels,
    ErrorBarDirection, ErrorBarKind, ErrorBars, GridlineDash, GridlineStyle, LegendPos,
    LineLabelPosition, MAX_TREEMAP_DEPTH, MarkerStyle, PlotArea, ReferenceLine, SeriesKind,
    TickMark, TrendlineKind, TrendlineSpec,
};

pub use css::{
    AttributeOperator, AttributeSelector, Combinator, ComplexSelector, CompoundSelector,
    ContainerQuery, ContainerSizeTest, CssImport, Declaration, FontFaceRule, GeneratedSide,
    Gradient, GradientCorner, GradientKind, GradientStop, MediaTest, PseudoClass, RelativeSelector,
    Shadow, StyleRule, StyleRuleSource, Stylesheet, SupportsCondition,
};
pub use document::{
    Align, Animation, AnimationKind, AnimationTrigger, ArrowHead, BulletItem, BulletMarker,
    ConnectorRoute, ConnectorRouting, CustomShow, Deck, DeckMetadata, Diagnostic, DiagnosticLevel,
    Direction, HAlign, ImageFit, Justify, MediaKind, Node, NodeKind, NoteBlock, OrderedListType,
    RichSpan, ShapeKind, Slide, SlideLayoutDef, SlideSection, SlideSize, SourceSpan, TableBorder,
    TableCell, TableCellOverlay, TextDir, TextField, VAlign, ZoomKind,
};
pub use document::{SourceBranch, SourceElement};
pub use dom::{ExpandedNode, RawElement, RawNode, pack_expanded_markup, unpack_expanded_markup};
pub use fonts::{
    FontChoice, FontResolver, GenericFamily, Resolution, ResolutionKind, WithLoadedFamilies,
};
pub use smartart::{
    SmartArtColorScheme, SmartArtDirection, SmartArtItem, SmartArtKind, SmartArtQuickStyle,
    SmartArtRole, SmartArtSpec,
};
pub use template::{
    ApprovedSlide, TemplateFidelityProfile, TemplatePackage, TemplatePlaceholder, TemplatePolicy,
    TemplateSample, TemplateSlideLayout, TemplateTextStyle, TemplateZipEntry,
};
pub use theme::{Color, TemplateFonts, TextStyle, Theme, ThemeFont, ThemeSlot, Weight};
pub use units::{Length, Spacing};

pub mod native_feature;
pub mod native_shape;
pub mod native_text;

pub use transition::{
    SlideAdvance, Transition, TransitionDirection, TransitionKind, TransitionOption,
    TransitionSpeed,
};
