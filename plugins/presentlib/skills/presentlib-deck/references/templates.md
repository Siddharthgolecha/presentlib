# Working on a corporate template

Read this when the deck has a template (`template="brand.potx"`, `--template`, or a `.potx` / `.pptx` the user supplies). A template is the owner's design. Create freely inside its frame, and leave the frame alone. A deck that only looks right on the day you built it does not follow the template. It must still follow it when someone edits the master, changes a slide's layout, or moves to the next revision of the template.

Put tall formulas on their own line with `<math>` inside the text slot. In narrow columns, write quantifier ranges in words. Avoid manual spacing and hand-split rows.

## What follows the template, and what stays

Every object on a slide falls in one of these classes. `lint --strict` and `build --strict` count them in the conformance summary.

| Class | Example | Follows a master or theme edit? |
|---|---|---|
| **A. Bound, inheriting** | `<h1 placeholder="title">` with no font, size or colour of its own | Yes: frame, size, font and colour |
| **B. Bound, explicit** | A title with `font-size: 36pt` | Only the properties you left unset |
| **C. Free, theme-linked** | A diagram or card coloured with `accent1`, text with no `font-family` | Colours and fonts; its position stays |
| **D. Free, literal** | A `#0f62fe` fill, `font-family: Arial` | No |
| **E. Template-supplied** | Footer, slide number, the master's artwork | Yes |
| **F. Reused verbatim** | `<slide pptx="brand.potx" slide-number="3">` | Only with an approval (see below) |

Aim for A, C and E. Every B and D is a value the template no longer controls. Use one only when you mean it, and declare it (see "Exceptions").

**Provenance.** presentlib writes every property you set, even when it equals today's inherited value. An explicit `font-size: 28pt` on a 28 pt layout stays 28 pt when the template moves to 32 pt. So never write a value you mean to inherit. Leave it unset.

## Start from the template

```sh
presentlib init --template brand.potx my-deck
```

This writes:

- `template/`: the template, `TEMPLATE.md` (the brief), `template.json` and `previews/index.html` (a contact sheet). Git ignores it, because it is derived from the template.
- `template-policy.json`: the accepted template revision (sha256), approved sizes and approved slides. It is tracked.
- `deck.html` with `template=`, `bind="auto"` and `footers="template"`, and one slide per layout family.
- `theme.css`: only a stub for colours the template lacks.

Read **Rules in the sample slides** in `template/TEMPLATE.md` before listing slides. Tell the user which sizes, line limits, cover rules and source conventions apply. The brief also lists:

- each master's fonts and colours;
- the layout families (layouts grouped by master and placeholder signature), each with its placeholders, `placeholder=` values, frames, sizes and regions;
- the sample slides with what they contain;
- the quirks, such as dark layouts and layout names that more than one master uses.

For a template you only want to look at, run `presentlib template inspect brand.potx -o template/`.

## Plan each slide onto the template

In the slide plan (SKILL.md section 2), give each slide its **layout family** and, where one fits, its **sample slide**. Then work in this order, and stop at the first step that fits:

1. **An extracted sample slide.** Start each slide from the closest sample with `template extract-slide`. Check chart and diagram samples for their native structure and source line.
2. **A template layout.** Bind the content to the closest stock layout when the template has no suitable sample. Qualify ambiguous layout names with the master, as in `layout="Dark/Title and Content"`.
3. **A new layout in an extended copy.** Use this when no stock layout fits. Set `guidance-from` to the nearest stock layout when building the extension.
4. **A declared exception**, as a last resort (see "Exceptions").

A free element (a chart, a diagram, cards) goes inside the layout's content region, which the brief lists. It never goes over the title, the footer band or the master's artwork, a small logo included.

## Placeholders

- `<deck bind="auto">` binds the first heading to the title, the next paragraph to the subtitle on a title layout, and other content to typed slots first (chart, table, picture), then to content slots in `idx` order. When two slots could take an element, it stays unbound and lint notes it. Bind it yourself.
- Bind by hand with `placeholder="title"`, `"subTitle"`, `"idx:2"` and so on, as the brief writes them. `placeholder="none"` keeps an element out of auto-binding.
- Leave font size, font, colour, `x`, `y`, `width` and `height` off bound elements. The layout supplies them.
- An unstyled column of text becomes one text frame, with nested lists as the layout's levels 2–9. A styled container stays a free shape.
- `footers="template"` fills each layout's footer and slide number. Mark a cover or divider `no-footer` if the template leaves them off there.

**Headline fit.** The title must fit its frame at the layout's size. `lint` reports `text overflows box` against the actual frame. Shorten the headline, or choose a layout with a larger title. Do not shrink the font.

## Colours, fonts and sizes

- **Colours.** Write theme tokens bare: `color: accent1`, `background: surface` (`accent1`–`accent6`, `text`, `background`, `muted`, `surface`). They are written as theme references and follow theme edits, through each layout's colour map. A hex value stays fixed and is class D. `var(--accent1)` resolves only if the deck declares it.
- **Fonts.** Leave `font-family` unset, or write `heading` or `body`. Both are written as the theme's fonts. A named face is literal.
- **Scaled numbers.** Sizes in SKILL.md are for a 960 pt wide slide. Scale them by the template's width ÷ 960: on a 1920 pt template, margins are at least 64 pt and body text 28–36 pt. The brief gives the scaled numbers, and default sizes already scale.

## Sample slides

```sh
presentlib template extract-slide template/brand.potx 4
```

This writes `template/samples/slide-04.html` and `.css`, normalized against the slide's layout:

- text on a placeholder's frame is bound to it;
- sizes, fonts and colours equal to the layout's are removed;
- colours and fonts that match the theme become tokens.

What it could not normalize is listed in a comment at the top of the file. Resolve each item: bind it, change it to a token, or declare an exception. Then copy the `<slide>` into `deck.html` and its rules into your CSS.

**Verbatim reuse** (`<slide pptx=...>`, class F) needs the owner's approval, recorded in `template-policy.json` against the template's sha256 and the slide's content hash. The brief lists candidates only. Ask the user before approving one. Only they can say the slide may be reused as it is:

```sh
presentlib template approve-slide template/brand.potx 3 --purpose "the approved rating definitions"
```

A build refuses the reuse when the template or the slide has changed since the approval.

## Extending the template

When no layout fits, declare one in `template-source.html` and build it into a copy:

```html
<deck>
  <layout name="Big Number" type="cust" master="Light">
    <h1 class="ph title" placeholder="title">Click to edit title</h1>
    <p class="ph figure" placeholder="idx:3">0</p>
  </layout>
</deck>
```

```sh
presentlib template build template-source.html --base template/brand.potx -o template/brand-extended.potx
```

- Each element with `placeholder=` declares a placeholder. Its box is the frame, its CSS the text style and its text the prompt. Without an `idx`, it takes the one the master's own layouts use for that type.
- Leave unset whatever the master should supply.
- Point the deck at the extended file. Rebuild it from the new base whenever the base changes.
- `template build` refuses to write over the base, and refuses a layout name the master already has.

## Exceptions

A departure you mean is declared where it happens, with the rule and a reason:

```html
<p placeholder="idx:1" style="font-size: 60pt" template-exception="size: the one figure the slide is about">£4.2bn</p>
<slide layout="Blank" template-exception="blank: full-bleed photograph; safe-area: caption over the photo">
```

The rules are `frame`, `size`, `footer`, `title`, `font`, `color`, `safe-area`, `artwork`, `master-artwork`, `blank`, `theme`, `drift` and `reuse`. An exception applies to an element, a container or a whole slide. One that accepts nothing is a warning, so remove it. Sizes the owner approves for every deck go in `template-policy.json` (`"approved_sizes": {"title": [36]}`) instead.

## Updating to a new template revision

```sh
presentlib template diff template/brand.potx new-brand.potx
presentlib template migrate deck.html --to new-brand.potx          # dry run
presentlib template migrate deck.html --to new-brand.potx --write
```

- `diff` maps each layout by name, then placeholder signature, then position, and says which. It lists frame, size, font and theme changes.
- `migrate` prints the map, writes a before/after contact sheet to `build/migrate/index.html`, and checks conformance on the new revision.
- A match found **only by position** needs `--accept "Old Name=New Name"`. Look at the contact sheet and ask the user before accepting one.
- An ambiguous match, or a layout with no match, stops the run.
- `--write` edits only the `layout=`, `placeholder=` and `template=` values, in whichever file holds them, and moves the accepted revision in `template-policy.json`. Values the deck computes (`{{ }}`, `p-for`) are listed for you to change by hand.
- Rebuild with `--strict`, and look at every slide.

## Hand-over

Check the conformance summary and read the sample rules again. Contract checks cover inheritance and geometry, while sample rules can also require a particular citation, title or cover treatment. Review the rendered slides one by one for unused slot space.

- `presentlib lint deck.html --strict --accessibility --typography` and `presentlib build deck.html --strict` are clean.
- Give the user the conformance summary: slides that conform, exceptions by rule and objects by class. List each exception with its reason, and every class B and D object that is not deliberate.
- Say which slides use extracted samples, which layouts you added to the extended template, and which slides, if any, reuse an approved sample verbatim.
