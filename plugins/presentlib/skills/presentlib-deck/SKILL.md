---
name: presentlib-deck
description: Plan, write, animate and check presentation decks with presentlib, which compiles slide HTML, CSS and build-time JavaScript into native, editable PowerPoint (.pptx). Use when asked for a presentation, slide deck, PowerPoint or self-running film made with presentlib, including corporate decks such as annual or quarterly results, investor and board updates, business reviews and sustainability reports, decks that ask for a decision such as proposals, business cases and pitches to leadership, or to improve, restyle, animate, lint or verify an existing deck, whether a presentlib deck.html or a draft .pptx.
license: Apache-2.0
compatibility: Requires the presentlib CLI 0.8.0 or later, for presentlib.motion and lint --typography. The template workflow in references/templates.md needs 0.10.0 or later.
---

# Presentlib decks

The goal is a deck that looks designed for its content and its audience, not a set of slides filled in by rote. With a corporate template, that design happens inside the template's frame: its layouts, placeholders, theme and artwork stay in charge, and the deck keeps following them when the template changes. presentlib checks syntax, geometry, timing and conformance to the template. The story, the hierarchy and the taste are your job, and so is looking at every slide.

## References

Read the cheat sheet before writing markup. It lists every element, attribute and CSS shortcut:
[llms.txt](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/llms.txt).

Look things up in the full references when the cheat sheet is not enough:
[HTML](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/html-reference.md),
[CSS](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/css-reference.md),
[scripts and templates](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/js-templates.md),
[animations](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/animations.md),
[transitions](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/transitions.md),
[CLI](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/api-reference.md).
The [cookbook](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/guide/10-cookbook.md) has complete decks to copy from. `presentlib <command> --help` shows the flags of the installed version.

For every deck, read [references/story.md](references/story.md) before listing slides: it picks the story template and the way titles are written. For a deck on a corporate template (`template=`, `--template`, or a `.potx` or `.pptx` the user gives you), read [references/templates.md](references/templates.md) before planning slides. For a deck that plays on its own (a kiosk loop, a recorded walk-through, a film), also read [references/self-running.md](references/self-running.md). For a corporate deck about any company, your own or another (results, investor or board updates, business reviews, plans, sustainability reports), also read [references/corporate.md](references/corporate.md). For a deck whose purpose is a decision (a proposal, a business case, an investment request, a pitch to leadership, a board paper), also read [references/decision.md](references/decision.md). To improve a deck the user has already drafted, including a `.pptx`, start with [references/improve.md](references/improve.md). Before handing any deck over, run the visual review in [references/review.md](references/review.md).

## 1. Settle the brief

Ask, or infer and say what you inferred:

- **Audience and setting.** Presented live, read alone, or self-running? This decides how much text a slide carries.
- **The point.** The one thing the audience should remember. If it does not fit in a sentence, the deck is not ready to write.
- **The ask, the cause and the stakes.** For a deck meant to lead to a decision, settle three things:
  - what the audience should decide or do, and what saying no would cost them;
  - why the numbers moved;
  - what is at stake: cost, revenue, risk or a deadline.

  Also list the two or three objections the audience will raise. If the data does not show why something changed, ask. Never invent a cause.
- **Length and format.** The number of slides or minutes, 16:9 or 4:3, and any corporate template. With a template, start with `presentlib init --template brand.potx` and read **Rules in the sample slides** in `template/TEMPLATE.md` before listing slides. Tell the user what the template asks for.
- **Sources.** Real data, photographs and quotes, with where they came from. Never invent a statistic. Label estimates and plans as such, with a date.

## 2. Write the story before the slides

Choose the story template first: a hero's journey for research and technical talks, a question chain for tutorials, a decision arc for proposals, before and after for launches, a results chronicle for reviews. See [references/story.md](references/story.md). If the user already has a deck or a talk, keep their order and title voice.

Then list the slides as beats in that template, one idea each. Each beat becomes the slide's title: a claim with its number, or a question the slide answers. A list of topics ("Overview", "Results", "Next steps") is not a story. A deck that asks for a decision tells it in four beats: the problem and its consequence, why it is happening, how the proposal removes each cause, and the decision between two options. See [references/decision.md](references/decision.md). Then decide what each slide shows: a number, a chart, a photo, a diagram, a timeline, a quote. Vary the form with the content.

Keep facts in JSON or CSV next to the deck (`loadJSON`, `loadCSV`). Generate repeated slides with `p-for` and components, so a change to the data changes every slide.

### Plan every slide before writing markup

Write one line per slide, and show the plan to the user before you build, unless they told you to go ahead:

- **Beat.** The slide's place in the story and its one point. Write it as a claim with its number, or as a question together with the answer the slide gives. This becomes the title, and a question's answer becomes the slide's takeaway line.
- **Form.** What carries the beat, picked for what the numbers do: a native chart, a proportional bar, a pictogram, a table with sparklines, a map, a diagram, a photograph. If the form is a bulleted list, say why nothing visual fits.
- **Data and source.** Which figures, from where. A figure without a source is a question for the user, not something to fill in.
- **Density.** What else belongs on the slide, so it is full and not decorated: the comparison, the cause, the context numbers, the source line.

Check the plan against the standard below. Fix the plan, not the finished slides.

### The standard every slide meets

The same standard applies when you write a deck, when you check your plan, and when you review a draft someone else made (see [references/improve.md](references/improve.md)).

- **Story.** The titles, read alone and in order, tell the deck's story in its template's beats. Each is a claim with its number or a question the slide answers, not a topic.
- **Facts.** Every number has a source on the slide. Totals and percentages are computed from the data and checked, and no figure conflicts with another slide.
- **Density.** No slide is more than about a third empty and none is built from empty cards. Numbers that a text list carries are shown by a chart, a proportional bar, a pictogram, a table or a map instead.
- **Charts.** Native and editable, never a picture. One axis. Direct labels. Readable ticks. A title that states the finding. Only the focal series carries the accent colour.
- **Look.** None of the patterns in section 4. Colour comes from the theme or template, not scattered hex values. The type sizes stay the same from slide to slide.
- **Text.** No short text that wraps and no number split from its unit (`lint --typography`).
- **Accessibility.** Alt text, contrast and reading order (`lint --accessibility`).
- **No interaction.** No clickable tabs, buttons or hidden panels, which a forwarded or printed deck would lose.


## 3. Compose each slide

- **One focal point.** The chart, the photo, the big number or the diagram. Everything else is smaller and quieter, and supports it.
- **A grid.** Fixed margins (at least 32 pt on a 960 pt wide slide), a few columns, aligned edges. Use `x`/`y` placement for designed slides and `row`/`column`/`grid` for document-like ones.
- **Type hierarchy.** Three or four sizes for the whole deck: headline 28–40 pt, body 14–18 pt, labels 8–11 pt on a 960 pt wide slide. On another canvas, scale every size in this section by its width ÷ 960, so a 1920 pt template doubles them. A template's placeholders bring their own sizes: leave them unset. Weight and colour do the rest. Short labels may be uppercase and letter-spaced. Sentences should not be.
- **Density by setting.** For a live talk, use few words on the slide and put the rest in speaker notes (`<notes>`). For a deck read alone or self-running, add more, in layers revealed in reading order, shown visually: proportional bars, pictograms, annotated charts, small multiples, a map for a geographic split. A slide more than about a third empty needs a reason, and an empty card never does.
- **Numbers.** Give the unit, round sensibly, and compare to something the audience knows: to-scale figures, "same scale" overlays, per person or per day. Put the source on the slide in small type or in the notes.
- **Charts.** Use native charts, so they stay editable. Chart the comparison that matters, label series directly instead of with a distant legend, and give every informative chart `alt` text.
- **Photographs.** Crop them on purpose, or run them full-bleed as a plate behind text. Keep the credit and licence with the file. Put text over the quiet part of the image, or on a solid panel.
- **Colour.** Choose a small palette: background, surface, ink, muted ink, one accent and one or two data colours. Without a template, these are explicit hex values. On a template, use its theme tokens (`accent1`, `text`, `muted` …), so the colours follow the theme. Body text needs a 4.5:1 contrast ratio against its background.

### Data slides: make the chart prove the headline

Data is the evidence for the claim. A chart that shows everything makes the audience audit the numbers instead of discussing them. Work through these in order:

1. **Claim.** The headline states the finding and its number ("Support tickets fell by a third after the help centre launched"). It is the largest text on the slide. If the title is a question, its answer, with the number, is the first line under it.
2. **Clear.** Remove what does not serve the claim:
   - gridlines, borders and plot fills (`gridlines="false"`, hidden axes);
   - a legend when direct labels fit (`show-legend="false"`);
   - a value on every point (`label-points` for the few that matter);
   - series that are not part of the story.

   Keep the one comparison the claim needs, such as last year, the company average or a target (`<ref-line>`).
3. **Colour.** Give the series the claim is about the one accent colour. Make everything else light grey, so it stays available for reference without competing. Use a full categorical palette only when the slide compares every part, as a results review does, and then keep each entity's colour the same on every slide.
4. **Cause.** Under the headline, one line says why it happened. Mark the point where the change began, and label it with what triggered it, next to the mark.
5. **Context.** Put two or three numbers beside the chart that answer the obvious objections before anyone raises them:
   - the same period last year (it is not seasonal);
   - the split by segment or cohort (it is not a change of mix);
   - a benchmark (it is not just us);
   - what it costs or earns.

   Keep them on the slide, not in an appendix.
6. **Recommendation.** On a slide that asks for a decision, end with one specific next step: who does what, by when. The audience then only has to approve, amend or decline it.

Test each data slide: within about ten seconds, can a busy reader say what happened, why, and what is asked of them?

## 4. Avoid the generic AI-deck look

These are the patterns that make a deck look generated. Do not use them unless the brief asks:

- The same grid of cards on slide after slide, each with an icon, a bold title and two lines.
- Decorative lines, title underlines, dividers, ornamental shapes, gradient blobs, and shadows on everything. In particular, no short coloured bar above a headline or label. A bar or underline is for marking an active selection only, and then it spans the whole word.
- Emoji or icons used as bullets. Three bullets of equal weight on every slide.
- Filler slides ("Agenda", "Key takeaways", "Thank you") that carry no content, a background slide ("About us") before the point, and a close of "Any questions?" or "Next steps" where the decision belongs.
- Vague headlines ("Our approach", "Results") where a claim belongs ("Delivery time fell from 14 days to 4") or a question the slide answers ("Why did the nightly run triple?"). A question the slide leaves unanswered is just as vague.
- Everything centred, and every slide in the same layout.
- The default theme left untouched, with one accent colour used for everything.

For a review or self-running film, a closing slide can thank the audience and carry a takeaway, source credit or visual callback that completes the story. A decision deck closes on the decision.

## 5. Make text survive PowerPoint

PowerPoint measures text itself, so a box that only just fits in the preview can wrap differently there. Leave slack in every text box.

- If a label should take two lines, break it yourself with `<br />`. For text that comes from data, use `\n` and `white-space: pre-line`.
- Join a number to its unit with `&nbsp;` (`2.4&nbsp;m`, `406,771&nbsp;km`). Do the same for names that must not break.
- `lint --typography` reports short text that wraps and numbers split from their units. Fix every report. Do not just widen boxes until it passes.
- Use fonts the audience has (for example Arial, Calibri or Georgia) or the template's fonts. Text drawn in a missing font is substituted and measures differently.

## 6. Add motion only where it sequences information

- Reveal in reading order. Each object should appear when the speaker or the narration reaches it. Nothing moves just to move.
- **Live talk.** Use a few on-click builds, for example one per chart series or list item (`animation-build: paragraph`).
- **Self-running.** Run every effect With Previous at an absolute delay. Build the steps with `presentlib.motion`, and set `advance-after` from `end()`, including reading time. See [references/self-running.md](references/self-running.md).
- **Transitions.** Use Morph between slides that share objects (the same `morph-id`), and a fade, or a fade through black, between sections. Avoid novelty transitions.
- `advance-after` counts from the end of the incoming transition. PowerPoint advances when it fires and cuts off effects still running. Lint warns when that happens.

## 7. Build, look, fix

Run this loop until lint is clean and every slide looks right:

```sh
presentlib lint deck.html --strict --accessibility --typography
presentlib build deck.html --strict -o deck.pptx --png previews --png-scale 1
presentlib build deck.html --strict -o deck.pptx --initial-preview --png first-frames   # animated decks
presentlib dev deck.html                  # Studio: live preview, presenter view and playback
presentlib verify --native deck.html      # compare the .pptx after a decompile round trip
```

- **Look at every PNG.** Lint cannot see overlapping objects placed with `x`/`y`, weak contrast, crowding, bad crops or a dull slide. Use [references/review.md](references/review.md).
- **Previews are static.** By default a preview draws every animated state at once, so captions stack and exits never happen. `--initial-preview` shows the first frame. Judge timing in Studio.
- **Fix the cause.** Shorten text, or move and resize objects. Do not suppress a warning (`allow-offslide`, `autofit`) unless the effect is intended.

## 8. Know the limits

- Scripts run once, at build time, in a sandbox: 500 ms by default (`--script-timeout-ms`), 5,000 iterations per `p-for` (`--template-iterations`), and no network. Data paths are relative to the deck and cannot use `..`. Wrap helpers that templates call repeatedly in `memo()`.
- The browser Playground runs the WASM build. It has no deck scripts or `{{ }}` templates, no file system, and only bundled fonts. Expand data-driven decks with the CLI first.
- The `.pptx` has no JavaScript. Everything is native shapes, text, pictures, charts and PowerPoint timing, so the recipient can edit it.

## Before handing over

- [ ] The story template was chosen, and every slide was planned (beat, form, data and source, density) and met the standard in section 2 before it was built.
- [ ] `lint --strict --accessibility --typography` and `build --strict` are clean. On a template, you gave the user the conformance summary and listed each exception with its reason.
- [ ] You looked at every slide image and went through the review list.
- [ ] Every number has a source, and every informative visual has `alt` text.
- [ ] Each data slide passes the ten-second test, and a decision slide ends with one specific recommendation. A decision deck closes on the recommended option and a credible alternative, each with its cost.
- [ ] A live deck has speaker notes. A self-running deck was watched end to end in Studio, and no slide advances before its last effect or caption has finished.
- [ ] You told the user what you assumed, and which facts need checking.
