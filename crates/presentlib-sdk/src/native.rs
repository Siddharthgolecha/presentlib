//! Native-only adapter. The caller selects the policy for the whole parse/layout/export scope.
//! Paths here are explicit host inputs. The JSON transport never selects these routines.
use presentlib_ir::{Deck, security::CompileOptions};
use presentlib_layout::{
    LayoutDeck, LayoutOptions, diagram::DiagramProvider, resolve_deck_layout_with,
};
use presentlib_parse::{
    native_host_options, parse_deck_file_with_options, parse_deck_str_with_options,
    parse_stylesheet_with_imports,
};
use std::path::{Path, PathBuf};

pub type NativeResult<T> = Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Copy)]
pub struct FileProject<'a> {
    pub input: &'a Path,
    pub extra_css: &'a [PathBuf],
    pub template: Option<&'a Path>,
}

pub fn append_extra_css(deck: &mut Deck, files: &[PathBuf]) -> NativeResult<()> {
    for path in files {
        let raw =
            presentlib_ir::security::asset_text(path, presentlib_ir::security::read_input(path)?)?;
        deck.stylesheets
            .extend(parse_stylesheet_with_imports(&raw, path));
    }
    Ok(())
}

/// Low-level adapter for hosts that already established a CompileOptions scope.
pub fn layout_file_in_scope(
    source: FileProject<'_>,
    options: LayoutOptions<'_>,
    provider: Option<&dyn DiagramProvider>,
) -> NativeResult<LayoutDeck> {
    let mut deck =
        parse_deck_file_with_options(source.input, &native_host_options(source.template))?;
    append_extra_css(&mut deck, source.extra_css)?;
    Ok(resolve_deck_layout_with(&deck, options, provider))
}

/// Legacy native string input, including the native script and extension adapters.
pub fn layout_html_in_scope(html: &str, base: Option<&Path>) -> NativeResult<LayoutDeck> {
    let deck = parse_deck_str_with_options(html, base, &native_host_options(None))?;
    Ok(resolve_deck_layout_with(
        &deck,
        LayoutOptions {
            base_dir: base,
            ..Default::default()
        },
        None,
    ))
}

/// Native exports keep the security context alive for late asset reads.
pub struct NativePresentation<'a> {
    layout: LayoutDeck,
    base: Option<&'a Path>,
    options: &'a CompileOptions,
}

impl<'a> NativePresentation<'a> {
    pub fn compile_file(
        source: FileProject<'a>,
        options: &'a CompileOptions,
        strict: bool,
    ) -> NativeResult<Self> {
        let base = source.input.parent();
        let layout = options.run(|| {
            layout_file_in_scope(
                source,
                LayoutOptions {
                    base_dir: base,
                    ..Default::default()
                },
                None,
            )
        })?;
        if let Some(d) = layout.diagnostics.iter().find(|d| {
            d.level == presentlib_ir::DiagnosticLevel::Error
                || (strict && d.level == presentlib_ir::DiagnosticLevel::Warning)
        }) {
            return Err(d.message.clone().into());
        }
        Ok(Self {
            layout,
            base,
            options,
        })
    }

    pub fn diagnostics(&self) -> &[presentlib_ir::Diagnostic] {
        &self.layout.diagnostics
    }

    pub fn pptx_bytes(&self) -> NativeResult<Vec<u8>> {
        Ok(self
            .options
            .run(|| presentlib_pptx::render_pptx_bytes(&self.layout, self.base))?)
    }

    pub fn svgs(&self) -> NativeResult<Vec<String>> {
        self.options
            .run(|| {
                presentlib_svg::render_deck_svgs_bounded(
                    &self.layout,
                    presentlib_svg::SvgOptions {
                        base_dir: self.base.map(Path::to_path_buf),
                        ..Default::default()
                    },
                    presentlib_svg::DEFAULT_PREVIEW_BYTE_LIMIT,
                )
            })
            .map_err(Into::into)
    }
}
