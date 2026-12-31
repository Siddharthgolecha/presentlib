# Balanced title wrapping

Presentlib supports `text-wrap: balance` for short, fixed-layout headings. The layout pass selects line boundaries once, then the SVG preview and editable PowerPoint text use those same boundaries. PowerPoint receives native soft line breaks (`a:br`); the heading remains text that can be selected and edited.

```html
<deck>
  <style>
    h1 {
      width: 420pt;
      height: 90pt;
      font-size: 30pt;
      line-height: 36pt;
      text-wrap: balance;
    }
  </style>
  <slide>
    <h1>Reliable decisions start with a shared view of the evidence</h1>
  </slide>
</deck>
```

The balanced line breaks live in layout output. The authored text node is retained as written, and the generated breaks do not replace or truncate that source text. HTML headings wrap by default; `wrap="true"` can request wrapping explicitly, while `wrap="false"` disables balancing for that heading. `text-wrap: wrap` also disables balancing and is the default value of the CSS property.

## Supported headings

Balancing is applied only when all of these conditions hold:

- The text is in an `<h1>` through `<h6>` or a `title` / `ctrTitle` placeholder.
- The text box wraps in one column and has no rotation, paragraph margin, or first-line indentation.
- Autofit and line clamping are off, and `white-space` is normal or unset.
- The heading has one paragraph and one text run, without an authored line break, tab, math object, or dynamic field.
- The text is at most 18 words and 240 UTF-8 bytes. Ordinary wrapping at the final layout-resolved width must produce two or three lines; an explicit CSS width is not required.

The layout pass measures phrase widths with the resolved font and chooses the fitting two- or three-line partition with the smallest spread in line widths. If the text or frame is outside these limits, Presentlib reports a warning and leaves the usual word wrapping in place. No break is added only to the preview.

## Editing and limits

The PowerPoint text remains native and editable. Its saved soft breaks keep the authored layout when the deck opens. Editing the words or changing the box width, font, or font size in PowerPoint does not rerun Presentlib's balancing algorithm; PowerPoint can wrap the text again when those changes require it. Rebuild from the retained HTML/CSS source to calculate new balanced breaks.

Balancing is a bounded fixed-layout heuristic, not a browser implementation of every `text-wrap` value or every browser's balancing algorithm. The chosen breaks depend on fonts available to Presentlib during layout. A different font or font substitution in PowerPoint can change glyph widths around the saved breaks. Other `text-wrap` values such as `pretty` and `stable` are unsupported and diagnosed.

## Decompiling a balanced deck

Presentlib's PPTX importer reads the generated DrawingML soft breaks as newline break markers. The decompiler writes those markers as ordinary HTML `<br />` elements, and parsing that HTML imports them as explicit line breaks. The break markers do not retain metadata saying whether a person authored them or Presentlib generated them. The layout pass keeps the original authored text in its source `Node` and stores the generated display breaks separately, but a decompiled PPTX cannot recover that original CSS/source distinction. Recreating the exact original HTML/CSS from a balanced PPTX is outside this feature's contract.
