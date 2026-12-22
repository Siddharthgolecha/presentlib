# Template inheritance contract: measured baseline

This file records what a deck built on a corporate template keeps following, and what stays fixed,
when someone edits it in PowerPoint or adopts the next version of the template. The matrix was
measured on 2026-12-22 at `release/v0.10.0` (ec9a9e09), with the master-id fix below, in
PowerPoint for Mac.

## Files

| File | What it is |
|---|---|
| [`make_fixture.py`](make_fixture.py) | Generates `fixture-rev1.potx` and `fixture-rev2.potx` (standard library, deterministic) |
| `fixture-rev1.potx` | Two masters. **Light** uses Arial / Arial and palette A, with a normal colour map, a full-bleed background panel and a small logo. **Dark** uses Georgia / Verdana and palette B, with an inverted colour map. Nine layouts, including `Title and Content` in both masters, `Two Content` (two separated slots), `Two Pictures` (two slots of one type), `Title Only`, `Blank`, `Accent Band` (its own background and title colour) and a Dark `Section Header` with `clrMapOvr`. The footer size (11 pt) comes only from `p:defaultTextStyle`. accent3 = dk2 in palette A. Three sample slides |
| `fixture-rev2.potx` | Rev 1 with: the Light title frame moved (y 28 → 40 pt, height 64 → 72 pt), the title size 28 → 32 pt, `Two Content` renamed `Two Columns`, new accent1 and accent3, and the major font changed to Trebuchet MS |
| [`probe.html`](probe.html) | Eleven slides, one case each (the slide numbers below) |
| [`probe-auto.html`](probe-auto.html) | Eight slides for automatic binding (below) |
| [`measure.py`](measure.py) | Reports, for each shape of a `.pptx`, its binding and frame, and whether each colour and font is a theme reference or a literal |
| [`powerpoint_probe.sh`](powerpoint_probe.sh) | Runs the PowerPoint operations on copies inside PowerPoint's container and measures and renders each result |
| [`../../crates/presentlib-cli/tests/template_contract.rs`](../../crates/presentlib-cli/tests/template_contract.rs) | The cells that run without PowerPoint, as tests. Cells that fail today are `#[ignore]`d with the plan step that fixes them |

To reproduce:

```sh
python3 -I test-support/templates/make_fixture.py
cd test-support/templates
../../target/debug/presentlib build probe.html -o probe-rev1.pptx
../../target/debug/presentlib build probe.html --template fixture-rev2.potx -o probe-rev2.pptx
python3 -I measure.py probe-rev1.pptx
./powerpoint_probe.sh probe-rev1.pptx fixture-rev1.potx fixture-rev2.potx pp-ops   # needs PowerPoint
cargo test -p presentlib-cli --test template_contract -- --include-ignored
```

## Operations (columns)

1. **Build**: what presentlib writes, its own preview, and PowerPoint's rendering of the file as written.
2. **Master edit**: the master's title size raised to 32 pt, accent1 and accent3 changed, and the major
   font set to Trebuchet MS in the built file's XML, then rendered by PowerPoint. This is what a user's
   master edit leaves in the file.
3. **Change Layout** in PowerPoint (AppleScript `set custom layout`), then saved:
   - slide 1 → Dark `Title and Content`;
   - slide 2 → `Title Only` (no content slot);
   - slide 3 → `Two Pictures` (two picture slots);
   - slide 4 → `Accent Band`;
   - slides 7 and 10 → `Title and Content`.
4. **Reset Slide** in PowerPoint, on every slide, done by hand (PowerPoint's AppleScript has no Reset
   Slide), then saved. Results are under "Reset Slide" below.
5. **Browse for Themes** with rev 2 (AppleScript `apply template`), then saved.
6. **Rebuild** with `--template fixture-rev2.potx`, measured before step 8 existed. `template
   migrate` + rebuild now covers this column: see "Diff and migration" below.
7. **Decompile** the build, rebuild it, and verify the round trip.

## Measured matrix

✔ matches the contract · ✘ breaks it · — not applicable

| Object (probe slide) | 1 Build | 2 Master edit | 3 Change Layout | 5 Browse for Themes | 6 Rebuild rev 2 | 7 Decompile |
|---|---|---|---|---|---|---|
| **A** Inherited title (1) | ✔ No size, frame or font written | ✔ 32 pt, Trebuchet | ✔ Takes the Dark layout's font, colour and background | ✔ New frame, 32 pt, Trebuchet | ✔ | ✔ Binding kept · ✘ `<h1>` comes back as `<p>` |
| **B** Explicit 28 pt on the 28 pt layout (2) | ✔ `sz="2800"` written (authored), *fixed in M1 step 2; it was dropped as equal to the inherited value* | ✔ Stays 28 pt while the inherited title moves to 32 pt (*re-measured*) | ✔ Title kept; the body has no slot and becomes an orphan placeholder (`idx=4294967295`, own frame), text kept | ✔ Stays 28 pt (*re-measured*) | ✔ Written as authored | ✘ Body dropped (see below) |
| **B** 36 pt override (3) | ✔ `sz="3600"` | ✔ Stays 36 pt; the font follows | ✔ 36 pt kept. On `Two Pictures` the body becomes an orphan and both picture slots stay empty | ✔ 36 pt kept | ✔ | ✘ Body dropped |
| **B** Literal Arial, equal to the major font (4) | ✔ Arial written (authored), *fixed in M1 step 2* | ✔ Stays Arial (*re-measured*) | ✔ On `Accent Band` it takes the layout's white title colour | ✔ Stays Arial (*re-measured*) | ✔ Written as authored | ✘ Body dropped |
| **C** accent1, accent3 and dk2 token shapes (5) | ✔ `schemeClr accent1`, `accent3`, `dk2`; text in `background` is `bg1` (*fixed in M1 step 2; before, all `srgbClr`, and accent3 and dk2, both `1F3A5F`, lost their slots*) | ✔ accent1 and accent3 follow the new theme, dk2 stays, like the logo (*re-measured*) | — | ✔ Follow rev 2's colours (*re-measured*) | ✔ The rebuild re-resolves the tokens | ✔ |
| **C** Free text with no font (5, 7) | ✔ `+mn-lt` / `+mn-ea` / `+mn-cs` (*fixed in M1 step 2; before, literal Arial*). Headings default to `+mj-*`; `font-family: heading` or `body` links too; a named face stays literal | ✔ Follows the theme's fonts | — | ✔ | ✔ | ✔ |
| **C** Table and chart (6) | ✔ Table: header fill `accent1`, cell text `tx1` and `+mn-lt`; the 24 border lines stay literal. Chart: series, axis and label colours are theme references, text `+mn-lt` (*fixed in M1 step 2*). Still literal: presentlib's own `border` token (`E0E0E0`), which has no theme slot; no `tableStyleId` | ✔ Header fill and bars follow accent1 (*re-measured*) | — | ✔ | ✔ | ✔ |
| **D** Hex shape (5) | ✔ `srgbClr C0392B` | ✔ Stays | — | ✔ Stays | ✔ Stays | ✔ |
| Unbound flow content (7) | ✘ **Placed at (0, 0) across the full width**, over the title band and the logo. Lint is silent, even with `--template-fidelity` | — | — | — | — | ✔ |
| Dark layout named by zip path (8) | ✔ Links the Dark master. PowerPoint draws Georgia and Verdana on dark ✔. ✔ presentlib's preview draws Georgia and Verdana too (*fixed in M1 step 1; it used one theme*) | ✔ Unaffected | — | ✘ **Moves to the Light master** (PowerPoint applies rev 2's first master to every slide and matches layouts by name) | ✔ | ✔ |
| Dark `clrMapOvr` layout (9) | ✔ PowerPoint draws dark text on light, and so does presentlib's preview (*fixed in M1 step 1; the preview's background ignored the override, so the text was dark on dark*) | ✔ | — | ✘ Moves to the Light master | ✔ | ✔ |
| Layout's own background and title colour (10) | ✔ PowerPoint and the preview agree | ✔ The background follows accent1 | ✔ Moved to `Title and Content`, light | ✔ | ✔ | ✔ |
| **E** Footer and slide number (all) | ✔ Bound, and PowerPoint draws them at 11 pt: the output carries the template's `p:defaultTextStyle` (*fixed in M1 step 2; before, PowerPoint wrote its own 18 pt default*) | ✔ | ✔ Re-placed on the new layout | ✔ 11 pt (the template brings its `defaultTextStyle`) | ✔ | ✔ |
| Bare layout name in both masters (11) | ✔ Warns with the candidates `Light/Title and Content` and `Dark/Title and Content`, so `--strict` fails (*fixed in M1 step 1; it resolved silently to Light*). Slides 1–4 name `Light/Title and Content` | — | — | — | — | — |
| Renamed layout (7, rev 2) | — | — | — | ✔ PowerPoint maps it to `Two Columns` (same type and position) | ✘ Warning, then a silent fallback to `Title and Content`. ✔ `--strict` fails | — |
| Package with two masters | ✘ **PowerPoint repaired the file**: master ids collided with layout ids. **Fixed in this change** ✔ | — | — | — | — | — |
| Decompiled content placeholder framed by the master (1–4) | — | — | — | — | — | ✘ **Bound list and its text dropped** ("placeholder binding omitted (idx:1)"), while the round-trip report says 100% text retention |

## Automatic binding (plan step 3)

[`probe-auto.html`](probe-auto.html) builds with `<deck bind="auto">` and names no placeholder unless
the case needs one. Its cells are tests in `template_contract.rs`.

| Case (probe-auto slide) | Result |
|---|---|
| Heading and paragraph on `Title Slide` (1) | `ctrTitle` and `subTitle` |
| Heading and list on `Title and Content` (2) | `title` and `idx=1` |
| Two paragraphs on `Two Content` (3) | `idx=1`, then `idx=2` |
| One list on `Two Content` (4) | Unbound, with a note: one element for two slots is ambiguous. It flows into the first free slot |
| Unstyled `<div>` of two paragraphs (5) | One text body with two paragraphs, in `idx=1` |
| Styled box beside an explicitly bound slot (6) | Stays a free shape and flows into the free right slot, clear of the title |
| `placeholder="none"` paragraph and a list (7) | The paragraph stays free; the list takes `idx=1` |
| Paragraph on `Title Only` (8) | Free, below the title band, inside 5% margins |

Without `bind="auto"` nothing changes: `probe.html` slide 7 still lays its free box out from (0, 0).

## Conformance (plan step 4)

`lint --strict` and `build --strict` run the same checks. `--no-template-fidelity` turns them off, and
`lint --template-fidelity` runs them without `--strict`. Each finding starts with its rule id, and
`template-exception="rule: reason"` on the element, a container or the slide accepts that rule there.
An exception that accepts nothing, or gives no reason, is a warning. `template-policy.json` next to the
deck approves sizes per placeholder type (`"approved_sizes": {"title": [36]}`, `*` for any type).

[`conformance/deck.html`](conformance/deck.html) builds with `--template ../fixture-rev1.potx`. Its
cells are tests in `template_contract.rs`.

| Case (conformance slide) | Rule |
|---|---|
| A fill and a face outside the theme (1) | `color`, `font` |
| The same fill with an exception (2) | Accepted, counted in the summary |
| A box across both content slots, and one over the logo (3) | `safe-area`, `artwork` |
| An exception with no use, and one with no reason (4) | Warnings |
| The layout's title left empty (5) | `title` |
| A heading on `Blank` (6) | `blank`, naming `Title Only` |
| A 36 pt title (approved), then a 40 pt one (7, 8) | `size` on slide 8 only |
| `show-master-artwork="false"` (9) | `master-artwork` |

Other rules: `frame` (a bound placeholder moved or resized), `footer` (an empty template footer) and
`theme` (`theme=` on a templated deck). A colour counts as on-palette only when it is linked to one of
the template's theme slots, so presentlib's built-in colours don't pass by accident.

The summary line counts slides that conform, exceptions by rule, and objects per class: A and B for
bound placeholders (B when the element authors a text property), C and D for free objects (D when it
has a literal fill, text colour or font), E for template footers and F for reused slides.

## Template brief and `init --template` (plan step 5)

`presentlib template inspect fixture-rev1.potx` groups the 9 layouts into 8 families by master
and placeholder signature (Light's Title and Content and Accent Band share one), names each
layout with the shortest unambiguous value (`Light/Title and Content`, `Two Content`), and lists
each layout's placeholders, regions, protected artwork and effective background. It indexes the
3 sample slides by layout, title, contents, font sizes and content sha256. `-o DIR` writes
`TEMPLATE.md`, `template.json` and `previews/`: a preview per layout with each slot labelled by
the value that binds it, a preview per sample slide, and `index.html`, the contact sheet.

`presentlib init DIR --template fixture-rev1.potx` copies the template into `DIR/template/`
(ignored by its own `.gitignore` unless `--commit-template`), writes the brief there, accepts the
template's sha256 in `template-policy.json`, and writes a `bind="auto"` deck with one slide per
family that has a title. That deck conforms on rev 1 (7/7, no class B objects).
`init DIR --refresh fixture-rev2.potx` puts rev 2 in `template/rev-<sha>/` and leaves rev 1
current. Building on rev 2 then reports `[drift]`, and the slide on the renamed Two Content
layout no longer counts as conforming. These cells are tests in `template_contract.rs`.

On the IBM Quantum template the brief finds 45 layouts in 21 families and 97 sample slides,
reports the 2× canvas (margins at least 64 pt, body 28–36 pt) and the inverted dk1/lt1 theme,
and lists the 6 layouts with content slots but no title.

## Sample slides (plan step 6)

`presentlib template extract-slide fixture-rev1.potx 2` writes `template/samples/slide-02.html`,
`slide-02.css` and a preview. The slide is decompiled and normalized against its layout: it is
named `Light/Title and Content`, the title and list stay bound with no frames of their own, and
the one property the sample authors (its 36 pt title) is kept and listed in the comment at the
top. Everything else the layout supplies is dropped, theme colours become bare tokens (`accent1`,
`text`) and theme faces `heading` and `body`, and a free text box on an unused placeholder frame
is bound to it. On the IBM Quantum template, connectors drawn in `#000000` become `text`, and a
colour two roles share (`text` and `muted`) is noted.

`<slide pptx="template/fixture-rev1.potx" slide-number="2" />` in a project with a policy is an
error until `presentlib template approve-slide template/fixture-rev1.potx 2 --purpose "..."`
records the slide's part and content sha256. The approval holds for that content in any accepted
revision (rev 2's slide 2 is unchanged and keeps it); a slide whose content no longer matches is
refused and named. These cells are tests in `template_contract.rs`.

## Extended templates (plan step 7)

`presentlib template build template-source.html --base fixture-rev1.potx -o extended.potx` copies
the base and adds each `<layout>` of the source deck as a slide layout. The base file is never
written, and `-o` naming it is refused.

- **What a layout declares:**
  - `type="obj"` and the other PowerPoint layout types;
  - `master="Dark"`, by the master's name, its part name or its number (the first master when it's
    left out);
  - its artwork;
  - its placeholders. Each placeholder is an element with `placeholder="title"`, `"body"`,
    `"ftr:11"` or `"idx:3"`. Its box is the frame and its text is the prompt (a `<slide-number />`
    in it becomes the field).
- **Text styles:** what the element's CSS sets becomes that level's style in the placeholder's
  `lstStyle`, with nested list items giving levels 2 to 9. With a base, everything the author left
  unset is left to the base's master. A `<p>` writes `buNone`, so a paragraph placeholder doesn't
  pick up the master's body bullets. Theme tokens become `schemeClr`, and `heading`/`body` become
  `+mj-lt`/`+mn-lt`, so the new layouts follow the base's theme.
- **Package:**
  - the layouts come after the base's own (`slideLayout10`, `11`, …);
  - their ids are above every master and layout id;
  - they are added to the master's relationships and `sldLayoutIdLst`, and to `[Content_Types].xml`;
  - their media are added to the package;
  - the main part's content type follows the output's extension.
  - The file must read back, every internal relationship must resolve, and the base's sample slides
    stay in it.
- **Placeholder idx:** a placeholder without an idx takes the idx the master's own layouts use for
  that type, so Change Layout carries content between base and extended layouts. Otherwise it takes
  PowerPoint's numbering: 10, 11 and 12 for date, footer and slide number, and 1, 2, … for content.
- **Collisions:** a layout name the master already has is an error that names the master.

Without `--base`, the source deck is the whole template: its theme, its layouts and its slides as
samples. A `<layout name="Blank">` replaces the built-in blank layout. This replaces chapter 7's and
the cookbook's `make-template.py`, and gives the same layouts, frames and sizes, now as theme
references.

On the fixture, a Quote layout on the Dark master and a Big Number layout on Light open and render
in PowerPoint without a repair prompt. A deck on the extended template binds the Quote layout
with no properties of its own (class A), in the Dark theme. These cells are tests in
`template_contract.rs`.

## Diff and migration (plan step 8)

`presentlib template diff fixture-rev1.potx fixture-rev2.potx` maps each layout of the old revision
onto the new one and says how it found the match:

1. `accepted`: given with `--accept OLD=NEW`.
2. `name`: the same name on the paired master. Masters pair by name, then by order.
3. `signature`: the same content placeholders by type and idx, footers left out. More than one
   candidate is ambiguous.
4. `position`: the same place among the master's layouts.

It then lists what changed for each placeholder (removed, new idx, frame, size, font, added) and
in each master's theme (accent and dark/light colours, heading and body fonts). On the fixture,
`Two Content` becomes `Two Columns` by signature, the Light title frame moves and grows from 28 to
32 pt, accent1 and accent3 change, and the heading font becomes Trebuchet MS.

`presentlib template migrate deck.html --to fixture-rev2.potx` uses the same map:

- **Dry run by default.** It prints the map for each slide and the edits it would make, and writes
  a before/after contact sheet to `build/migrate/index.html`. It also lists the bound text that
  keeps its own values (class B) and runs conformance on the new revision, as the policy will
  stand after the migration, which re-checks the geometry of free content (classes C and D).
- **What stops the run:** a match by position only, which needs `--accept`; an ambiguous match;
  a layout with no match; and a bound placeholder with no counterpart on the new layout. Each
  message gives the `--accept` to write.
- **`--write`** edits only the attribute values that change, `layout=`, `placeholder=` and the
  deck's `template=`, in whichever file holds them, including `<include>`d files. Formatting,
  quotes and comments stay as written. It then moves the accepted revision in
  `template-policy.json` from the old sha256 to the new one.
- **Computed values** (`{{ }}`, `p-for`, data files) are listed as manual changes, never
  rewritten.

The intent regression passes through `migrate` + rebuild: the inherited title writes no size and
takes rev 2's 32 pt from the master, and the explicit 28 pt is written as `sz="2800"`. These cells
are tests in `template_contract.rs`. The position-only and ambiguous cases use rev 2 with layouts
renamed in the test.

## What PowerPoint does (now measured)

- **Change Layout** remaps placeholders by type and index. Content without a matching slot is kept as an
  orphan placeholder (`idx="4294967295"`) with its own frame, still editable. Text never moves into a
  picture slot. Explicit sizes survive. The new layout's colour and background apply.
- **Master edits** reach everything that inherits: titles, master artwork and layout backgrounds. They
  don't reach literal values. Today that includes every free shape, table and chart, and every explicit
  value equal to the inherited one, because presentlib dropped it.
- **Browse for Themes** with a multi-master template is *not* a migration. Every slide moves to the new
  template's **first** master. Layouts are matched by name, or by type and position for a renamed one, and
  layouts the first master lacks are copied into it. The Dark slides come out Light. Explicit values
  survive. The template's `defaultTextStyle` replaces PowerPoint's 18 pt default.
- **Opening a file without `p:defaultTextStyle`**: PowerPoint inserts its own default (18 pt). Any template
  size that lives only there is lost.
- **Reset Slide** (measured by hand on every slide):
  - It clears authored text formatting: the 36 pt title went back to the layout's size. Class B doesn't
    survive a reset, by design.
  - It writes each placeholder's frame **explicitly**, as the layout's frame at that moment (the title
    became `48, 28, 800 × 64 pt`; before, it had no frame).
  - Those copies don't stop the slide following the next template. Browse for Themes with rev 2 on the
    reset deck put every title back to an inherited frame at rev 2's new position, the same result as on a
    fresh deck. PowerPoint drops a frame equal to the layout when it reapplies the template. *Not
    measured*: editing the master's title frame in Slide Master view after a reset. An XML-level edit can't
    show whether PowerPoint's own editor moves these copies.
  - It adds empty placeholders for the layout's unfilled slots (slide 7's right slot, slide 11's body).
    They show as prompts in edit view only.
  - It leaves free shapes, tables and charts unchanged.

## The contract, revised from these measurements

| Class | presentlib writes | Master or theme edit | Change Layout | Browse for Themes | `migrate` + rebuild |
|---|---|---|---|---|---|
| **A** Bound, inheriting | No frame and no inherited properties | Follows | Remaps by type, then index; takes the new style | Follows within the first master. **A slide on another master moves to the first** | Follows; the master is kept |
| **B** Bound, explicit | Every authored property, **including values equal to the inherited value** | Authored properties stay; the rest follows | Authored properties stay; content with no slot becomes an orphan with its own frame | Authored properties stay | Kept, and listed in the report |
| **C** Free, theme-linked | `schemeClr` (through the colour map); theme font references | Colours and fonts follow; geometry stays | Stays in place | Colours and fonts follow | Colours follow; geometry re-checked |
| **D** Free, literal | `srgbClr`, literal face | Stays | Stays | Stays | Stays; geometry re-checked |
| **E** Template-supplied | Placeholders, plus the template's `p:defaultTextStyle` | Follows | Re-placed | Follows | Follows |
| **F** Reused verbatim | Source parts | Follows only with a shared master | — | As for A | Re-imported only if approved |

What changes in the plan because of these measurements:
- **Template updates:** the guide must say that Browse for Themes doesn't keep master assignments on
  multi-master templates. The supported upgrade path is `template migrate` + rebuild (step 8).
- **Step 2** gains `p:defaultTextStyle` (measured: 18 pt footers in PowerPoint) and explicit equal values
  (measured: lost on a master edit and on Browse for Themes). Both are done and re-measured in PowerPoint
  (2026-12-22): footers at 11 pt; the explicit 28 pt title and the literal Arial title survive the master
  edit and Browse for Themes. A text property counts as authored when the element itself declares it (CSS,
  inline style or attribute) or a span sets it; an inherited ancestor rule doesn't count.
- **Step 1:** presentlib's preview must use the effective theme and colour map of each layout (measured:
  slide 8 drawn in the wrong fonts, slide 9 blank). Theme tokens must resolve through the colour map. On
  your IBM Quantum template, `text` was written as `FFFFFF`: its theme stores dk1 as white and its master
  maps `tx1` to lt1, black, so placeholder text was black but free text in `text` was invisible. *Fixed
  for the first master in M1 step 2:* tokens resolve through the first master's colour map and are written
  as `tx1` / `bg1` / `tx2` / `bg2`. Per-layout maps and themes are still step 1.
- **Step 3:** flow content (measured at (0, 0)), and a lint finding for it.
- **Step 9:** decompile of a master-framed content placeholder (measured: data loss reported as 100%
  retention). The round-trip check must count shapes from the source package, not from its own parse.
  *Done:* a layout slot without a frame takes the master's (an untyped content slot or a subtitle
  from the body, a cover title from the title, as PowerPoint does), and the round-trip check adds
  the words of the source slide's own text runs that the parse missed. Title placeholders decompile
  as `<h1>`, and paragraphs that take their bullets from the master's or layout's list style come
  back as lists. Nested list items in a bound placeholder take the layout's levels 2–9 (the
  fixture's 16 and 14 pt): the preview draws them at those sizes and the writer leaves them out.
- **Steps 2 and 8, frames versus text properties:** PowerPoint writes fixed frame copies on Reset Slide,
  and treats them as inherited again when it reapplies a template (measured). So when decompile or
  `migrate` finds a placeholder frame **equal** to its layout's frame, it does the same: it treats the
  frame as inherited and drops it. Text properties keep the provenance rule: a size, colour or font present in the
  XML is authored, even when it equals the inherited value. presentlib itself never writes a frame for an
  inheriting placeholder.

## Local test case: IBM Quantum template (not committed)

These facts come from `IBM-Quantum_Presentation-Template_Plex-Embed.potx`, read only. Its content is
never copied here.
- One master; 1920 × 1080 pt (2×); 45 layouts, 44 of them with their own background (all `bg1`, white
  through the colour map); `defaultTextStyle` 36 pt.
- The theme stores dk1 as `FFFFFF` and lt1 as `000000`. The master's colour map is inverted to match
  (`bg1=dk1`, `tx1=lt1`), so effective text is black on white. presentlib wrote the `text` token as
  `FFFFFF`; since M1 step 2 it writes `schemeClr tx1`, and the preview draws it black.
- The major font is IBM Plex Sans Light.

## Still to measure

- **Reset Slide, then a master frame edit in Slide Master view:** needs PowerPoint's user interface, by
  hand.
- **Save and reopen in PowerPoint, then decompile:** `pp-ops/render.pptx` decompiles with the same
  dropped body as presentlib's own file.
- **Probe on the IBM template, through PowerPoint:** the same operations, once step 1 lands.
