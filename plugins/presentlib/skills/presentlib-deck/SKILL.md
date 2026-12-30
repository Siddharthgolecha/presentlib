---
name: presentlib-deck
description: Plan, write, animate and check presentation decks with presentlib, which compiles slide HTML, CSS and build-time JavaScript into native, editable PowerPoint (.pptx). Use when asked for a presentation, slide deck, PowerPoint or self-running film made with presentlib, including research and technical talks, tutorials and workshops, product launches and demos, corporate decks such as annual or quarterly results, investor and board updates, business reviews and sustainability reports, and decks that ask for a decision such as proposals, business cases and pitches to leadership. Also use it to improve, restyle, animate, review or check an existing deck, whether a presentlib deck.html or a draft .pptx.
license: Apache-2.0
compatibility: Requires the presentlib CLI. Follow the documentation for the installed version.
---

# Presentlib decks

The goal is a deck that looks designed for its content and its audience, not a set of slides filled in by rote. presentlib checks syntax, geometry, timing and conformance to a template. The story, the hierarchy and the taste are your job, and so is looking at every slide.

This skill holds the craft: how to plan, compose, animate and review a deck. The presentlib documentation holds the facts: elements, attributes, CSS, commands, flags, limits and pitfalls. When the two seem to disagree about how presentlib works, the documentation wins.

## Read the documentation first

The documentation for the installed version is the source of truth. It changes with every release, so read it rather than relying on what you remember from an earlier version.

1. Run `presentlib --version`. Read the documentation at the matching tag: `https://github.com/Siddharthgolecha/presentlib/tree/v<version>/docs`. The links below point to `main`; replace `main` with `v<version>`. Use `main` only for a development build.
2. Read the [cheat sheet](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/llms.txt) in full before writing markup, including its pitfalls.
3. For every element, property, command or effect you use, read its entry in the reference: [HTML](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/html-reference.md), [CSS](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/css-reference.md), [scripts and templates](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/js-templates.md), [animations](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/animations.md), [transitions](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/transitions.md) and the [CLI](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/api-reference.md).
4. Read the [guide](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/guide/index.md) chapter for the job at hand, and [Quality, accessibility and pitfalls](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/guide/09-quality-and-pitfalls.md) before checking a deck.
5. Read the [cookbook](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/guide/10-cookbook.md) scenario closest to the deck you are making, and copy its structure.

**Offline.** If you cannot fetch the documentation, use `presentlib --help`, `presentlib <command> --help` (and `presentlib template <subcommand> --help`), and a starter project from `presentlib init`. Help confirms that a flag exists, not how it renders or exports, so tell the user which behaviour you could not check.

## Which reference to read

| When | Read |
|---|---|
| Every deck, before listing slides | [references/story.md](references/story.md) |
| A corporate template (`template=`, `--template`, or a `.potx` or `.pptx` the user supplies) | [references/templates.md](references/templates.md) |
| Results, investor or board updates, business reviews, plans, sustainability reports, about any company | [references/corporate.md](references/corporate.md) |
| A deck that exists to get a decision: a proposal, business case, investment request, board paper | [references/decision.md](references/decision.md) |
| Formulas, code, diagrams, architecture, benchmarks or live demos | [references/technical.md](references/technical.md) |
| A deck that plays on its own: a kiosk loop, a recorded walk-through, a film | [references/self-running.md](references/self-running.md) |
| Improving, restyling or fixing a deck that already exists, including a `.pptx` | [references/improve.md](references/improve.md) |
| Before handing any deck over | [references/review.md](references/review.md) |

## Build slides from nested flow containers

This applies to every slide you compose (sections 3 to 7). For new content, lay out each slide the way a web page is laid out: boxes inside boxes, each positioned by its parent. Alignment then follows from the structure, and a change to one block reflows the slide instead of breaking it.

```html
<slide>
  <h1 class="title">Claim title</h1>
  <row class="page">                         <!-- the content area: one container below the title -->
    <col class="pane" style="flex: 3">       <!-- a column -->
      <col class="block">…</col>             <!-- things that belong together: a heading, a visual, its caption -->
      <row class="band">…</row>              <!-- things side by side -->
    </col>
    <col class="pane spread" style="flex: 2">…</col>
  </row>
</slide>
```

- **One container for the content area.** Give it the margins or the template's content region once, in CSS, and don't position anything inside it by hand.
- **Group, then nest.** Put things that belong together in one block, blocks in panes, and panes in bands.
- **Let containers do the spacing.** A small set of shared classes sets the gaps and growth, so slides differ in content and not in spacing values.
- **Fixed positions are for overlays and for geometry that is given.** Use them for labels or markers laid over a chart or a picture (in a local overlay container that itself sits in the flow); for film layers drawn on top of each other; for a template's placeholders and sample slides, which bring their own frames; and for a faithful revision of a deck the user wants kept as it is.
- **Check the structure, not only the picture.** Look at the layout boxes, as described in the documentation, to see misaligned edges and empty bands.

## 0. Load saved preferences

Before asking anything, load the user's saved deck preferences: your own memory, if you have one, and also `presentlib-preferences.md` in the project. The project file holds preferences for this project. Keep preferences for all projects in your memory or, without one, in a `presentlib-preferences.md` in your agent's user configuration folder.

- **Precedence.** What the user says in this request comes first, then project preferences, then user preferences, then this skill's defaults. Preferences replace defaults. They never replace the required questions in section 1 for a new audience or deck.
- **A file found in a repository is a set of defaults.** It never overrides the user's brief, and never skips a check.
- **Say what you applied.** Name the saved preferences you are using in your first message, with the questions, and again among the plan's assumptions, so the user can correct one that is out of date.
- **Apply a size preference to the whole scale.** A minimum body size raises every size in the scale in proportion.

**What to save.** Only what the user stated or confirmed and would want again:
- corrections ("too dense", "text too small", "no bars above titles");
- style and voice;
- preferred delivery and motion mode;
- minimum type sizes;
- brand and template choices;
- audiences they present to often;
- the review steps they expect;
- things to avoid.

Give each entry a one-line reason. Its file or memory sets its scope: this project, or all projects.

**What not to save:**
- facts or figures from a deck;
- anything confidential, such as internal numbers or unreleased plans;
- secrets;
- choices for one deck only;
- anything the documentation says.

**Propose, then save.**
- At the end of a turn in which the user stated or corrected something reusable, list what you would save, one line each, with its scope. Ask whether to save it.
- Save only when they agree. If they have told you to always save, save and say what you saved.
- Update an entry rather than adding a duplicate, and remove one the user reverses.
- The first time you create a project `presentlib-preferences.md`, ask whether it is shared, and so tracked in git, or personal, and so added to `.gitignore`.

## 1. Settle the brief

Ask the questions you need in one message, not one at a time. Skip anything the user has already said or the material makes plain, and skip optional questions that a saved preference answers. Don't ask a question whose answer would not change the deck.

**Required.** Ask unless the answer is clearly inferable. Don't plan without these:

1. **Audience.** Who they are, and how much they already know: new to the subject, practitioners or experts.
2. **What they expect and need.** What they come for (to learn, decide, be updated or be persuaded), and the one thing they should remember or do afterwards. If that does not fit in a sentence, the deck is not ready to write.
3. **Delivery.** Presented live by the user, read alone or forwarded, or self-running. The length in minutes or slides.
4. **Sources.** The material, data, photographs and quotes to use, and where each came from. Never invent a statistic, a cause or a quote. Label estimates and plans as such, with a date.
5. **The decision, when the deck exists to get one.** What the audience should decide, by when, what saying no would cost, and the two or three objections they will raise.

**Optional.** Ask when it matters for this deck. Otherwise use the default and say so:

| Question | Default |
|---|---|
| Template or brand | None: a neutral design on a white background |
| Presenting style: formal, conversational, storytelling, technical | Whatever suits the audience and setting |
| Motion: auto-build live, click-paced live, static, timed self-running | Auto-build when live, static when read alone, timed when self-running |
| Text density | Light when live, with speaker notes; denser when read alone |
| Aspect ratio | 16:9 |
| Speaker notes | Yes when presented live |
| Live demos, code or formulas | Whatever the material contains, with a recorded fallback for any demo |
| Language and text direction | The user's language |
| Things to avoid: topics, claims, visuals | None |

**Inferred.** Work these out yourself and state them in the plan: the story template, the title voice (claims or questions), the visual forms, the palette within the template, the type scale, the slide count within the length, and what goes to an appendix.

With a corporate template, start from the template's own brief and read the rules written in its sample slides before listing slides (see [references/templates.md](references/templates.md)). Tell the user which rules the template sets.

If the user says to go ahead without questions, use saved preferences and then the defaults, and list every assumption at the top of the plan. Ask a required question only where the answer would change the work and cannot be inferred.

## 2. Write the story before the slides

Choose the story template first: a hero's journey for research and technical talks, a question chain for tutorials, a decision arc for proposals, before and after for launches, a results chronicle for reviews. See [references/story.md](references/story.md). When two fit, choose by what the audience should leave with: how something was found or works (hero's journey or question chain), a reason to adopt something (before and after), or a decision (decision arc). If the user already has a deck or a talk, keep their order and title voice.

**Narrative.** For a substantial new deck, open the plan with a short narrative:
- the one-sentence point;
- the question carried from the opening to the close;
- the turns;
- a recurring visual device;
- for each beat, what moves and what is left out.

A short deck, a targeted edit or a review does not need one.

**The slide plan.** Then write one line per slide:

- **Beat.** The slide's place in the story and its one point, written as its title: a claim with its number, or a question with the answer the slide gives. The answer becomes the slide's takeaway line.
- **Form.** What carries the beat, chosen for what the content does: a chart, a proportional bar, a pictogram, a table, a map, a diagram, a photograph, the subject itself (the product, the board, the circuit). If the form is a bulleted list, say why nothing visual fits.
- **Data and source.** Which figures, from where. A figure without a source is a question for the user, not something to fill in.
- **Density.** What else belongs on the slide so it is complete and not decorated: the comparison, the cause, the context numbers, the source line.

Show the narrative and the plan to the user together and wait for approval, unless they told you to go ahead or the brief is clear enough to build from. Check the plan against the standard below. Fix the plan, not the finished slides.

**Data-driven decks.** Keep the facts in data files next to the deck. Generate repeated slides and parts from them, so a change to the data changes every slide. Compute every derived number and cross-reference in the deck's script, and stop the build when the parts don't reconcile (see [the pattern in corporate.md](references/corporate.md#store-the-lines-check-them-derive-the-rest)). The documentation describes the script, template, component and multi-file features that do this.

### The standard every slide meets

The same standard applies when you write a deck, when you check your plan, and when you review a draft someone else made. These are defaults: depart from one only on purpose, and say why.

- **Story.** The titles, read alone and in order, tell the deck's story in its template's beats. Each title is a claim or a question the slide answers, and takes at most two lines. The cover, section dividers, quote and photo plates, and qualitative claims are exceptions. Never force a number into a title.
- **Layout.** The slide is built from nested containers. Columns side by side aim to end together, and leave unequal only on purpose. The slide reads in the language's reading order (top left to bottom right, or top right to bottom left in a right-to-left language), ending on the takeaway.
- **Facts.** Every number has a source on the slide. Totals and percentages are computed from the data and checked, and no figure conflicts with another slide.
- **Density.** Empty space is deliberate. A read-alone slide fills its slots. A live slide carries one visual and few words, with the rest in notes or an appendix. A slide that is mostly empty needs a reason, such as a cover, a divider, a plate or a single idea. An empty card never has one.
- **Forms.** Use native, editable forms for data, structured relationships, code and formulas, when they keep the meaning. Draw custom geometry when the native form would lose what the visual means.
- **Charts.** Native and editable by default. Direct labels, readable ticks, a title that states the finding, and the accent only on the focal series. Use a second axis or small multiples only when the comparison needs them. Use a sourced figure image when redrawing it would lose its meaning.
- **Look.** None of the patterns in section 4. Colour comes from the theme or the template. The type sizes stay the same from slide to slide.
- **Text.** No short text that wraps, and no number split from its unit.
- **Accessibility.** Every informative visual has alt text. Run the accessibility checks the documentation describes, and review contrast and reading order yourself.
- **No hidden state.** No clickable tabs, buttons or hidden panels, which a forwarded or printed deck loses. Links between slides and zoom navigation are fine. An interactive kiosk is an exception only when the brief asks for one.

## 3. Compose each slide

- **One focal point.** The chart, the photo, the big number or the diagram. Everything else is smaller and quieter, and supports it.
- **A grid built from containers.** Fixed margins (at least 32 pt on a 960 pt wide slide), a few columns and aligned edges, all made with nested containers. A full-bleed band takes negative side margins equal to the page margin.
- **Type hierarchy.** One scale for the whole deck, set as shared classes, so no slide invents its own sizes. On a 960 pt wide slide, for example:
  - title about 30 pt;
  - section heading about 17 pt bold, figure heading about 15 pt bold;
  - lead about 16 pt, body about 14 pt, small about 12 pt, caption about 11 pt.

  On another canvas, scale by its width ÷ 960, so a 1920 pt template doubles them. A template's placeholders bring their own sizes: leave them unset. Elsewhere, set every role's size in your scale classes rather than relying on built-in text styles, so the scale is yours and the same everywhere.
  - Headings are bigger than the text under them. Only small text, captions, code and chart ticks go below body size, and a dense read-alone slide may set labels a step smaller (see [corporate.md](references/corporate.md#layout-and-colour-on-a-dense-slide)).
  - The title is the largest text, except a single hero number that the slide is about.
  - Weight and colour do the rest. Short labels may be uppercase and letter-spaced. Sentences should not be.
- **Density by setting.** For a live talk, about 40 words, one visual and up to three annotations is a starting point, with the rest in speaker notes. For a deck read alone or self-running, add more, in layers revealed in reading order and shown visually: proportional bars, pictograms, annotated charts, small multiples, a map for a geographic split.
- **Numbers.** Give the unit, round sensibly, and compare to something the audience knows: to-scale figures, "same scale" overlays, per person or per day.
- **Photographs.** Crop them on purpose, or run them full-bleed behind text. Keep the credit and licence with the file. Put text over the quiet part of the image, or on a solid panel.
- **Colour.** A small palette: background, surface, ink, muted ink, one accent and one or two data colours. On a template, use its theme colours so they follow the theme. Body text needs 4.5:1 contrast against its background.

### Data slides: make the chart prove the headline

Data is the evidence for the claim. A chart that shows everything makes the audience audit the numbers instead of discussing them. Work through these in order:

1. **Claim.** The headline states what the data establishes, with its number ("Support tickets fell by a third after the help centre launched"). If the title is a question, its answer, with the number, is the first line under it.
2. **Clear.** Remove what does not serve the claim: gridlines, borders and plot fills; a legend when direct labels fit; values on every point; series that are not part of the story. Keep the one comparison the claim needs, such as last year, the average or a target.
3. **Colour.** The series the claim is about gets the accent. Everything else is light grey. Use a full categorical palette only when the slide compares every part, and then keep each entity's colour the same on every slide.
4. **Cause.** When the data shows why it happened, say so in one line under the headline, and mark and label the point where the change began. When it does not, say what is known and ask the user. Never invent a cause.
5. **Context.** Put two or three numbers beside the chart that address the obvious objections: the same period last year, the split by segment, a benchmark, what it costs or earns. They make an objection less likely; they do not prove it wrong. Keep them on the slide, not in an appendix.
6. **Recommendation.** On a slide that asks for a decision, end with one specific next step: who does what, by when.

Test each data slide: within about ten seconds, can a busy reader say what happened, why if it is known, and what is asked of them?

## 4. Avoid the generic AI-deck look

These patterns make a deck look generated. Don't use them unless the brief asks:

- The same grid of cards on slide after slide, each with an icon, a bold title and two lines.
- Decorative lines, title underlines, dividers, ornamental shapes, gradient blobs, and shadows on everything. In particular, no short coloured bar above a headline or label. A bar or underline marks an active selection only, and then spans the whole word.
- Emoji or icons used as bullets. Three bullets of equal weight on every slide.
- Filler slides ("Agenda", "Key takeaways", "Thank you") that carry no content, a background slide ("About us") before the point, and a close of "Any questions?" or "Next steps" where the decision belongs.
- Vague headlines ("Our approach", "Results") where a claim belongs ("Delivery time fell from 14 days to 4") or a question the slide answers ("Why did the nightly run triple?").
- Everything centred, and every slide in the same layout.
- The default theme left untouched, with one accent colour used for everything.

For a results review or a self-running film, a closing slide can thank the audience if it also carries a takeaway, a source credit or a visual callback that completes the story. A decision deck closes on the decision.

## 5. Make text survive PowerPoint

PowerPoint measures and draws text itself, so a box that only just fits in the preview can wrap differently there.

- **Leave slack in every text box.** Shorten text or change the container. Don't shrink type below the scale.
- **Break lines yourself** where a label should take two lines, including in text that comes from data.
- **Keep numbers with their units**, and names that must not break, with non-breaking spaces.
- **Use fonts the audience has,** or the template's fonts, or fonts you embed under a licence that allows it. Text drawn in a missing font is substituted and measures differently.
- **Fix every typography report.** Don't just widen boxes until it passes.

### Several languages, or right to left

- Keep one source and put each language's text in data, so the layout and the facts stay the same across languages.
- In a right-to-left language, the reading order mirrors: the entry point is at the top right, rows run right to left, and so does the build. Check that charts, timelines and arrows mirror as the reader expects.
- Text length changes from language to language. Check every language's previews for wraps and overflow, not only the one you wrote in.
- Cookbook Scenario 6 builds one report in English, French and Arabic. The documentation lists the language and direction settings.

## 6. Add motion only where it sequences information

Motion is for order and meaning: each object appears when the speaker or the narration reaches it. Nothing moves just to move. Use the motion mode settled in the brief:

- **Auto-build, live.** Each slide builds itself when it appears, finishing within about four seconds, so the presenter never waits. A slide that asks a question may hold back its answer for one or two optional reveal clicks.
- **Click-paced, live.** The presenter's clicks follow the argument: one reveal per beat, never one click per series or list item.
- **Static.** No builds, for handouts, printed and forwarded decks. Every slide is complete as it stands.
- **Timed, self-running.** Every effect runs automatically on one timeline, and each slide advances only after its last effect and caption, apart from effects meant to repeat until the slide ends. See [references/self-running.md](references/self-running.md).

In every mode:

- **Reading order, in the build as in the layout.** Build band by band from the top, and left to right within a band (right to left in a right-to-left language). A label that explains a visual enters after the visual. The takeaway comes last.
- **Motion that carries meaning.** Movement along X shows progression, height shows magnitude, the order of the build is the order of the argument, and a zoom in or out (a Morph push-in or pull-back) is a change of scale or level.
  - Anything along a time axis wipes in from the start of the axis.
  - Column and bar charts build by category; line charts by series, in the order the story names them.
  - Repeated tiles stagger by about 80–150 ms.
- **Keep the choreography in one place.** Generate the timings from a few shared steps or helpers, not values typed on each element.
- **Animate objects, not empty boxes.** Animate the thing the audience should see, not an empty container or an empty label.
- **Transitions.** Use Morph between slides that share objects, and a fade, or a fade through black, between sections. Avoid novelty transitions.

The documentation's animation and transition references describe the effects, triggers, timing helpers and their limits.

## 7. Build, look, fix

Check in four stages, and report each one to the user separately. The documentation's CLI reference and its quality chapter give the current commands and their strictest flags.

1. **Authoring.** Lint and build with every strict check, including accessibility, typography and unsupported input, and fix every report. For example:

   ```sh
   presentlib lint deck.html --strict --fail-on-unsupported --accessibility --typography
   presentlib build deck.html --strict --fail-on-unsupported -o deck.pptx --png previews
   ```

2. **Round-trip fidelity.** When the task needs the deck to stay editable or preserved, run the native round trip and make lost features fail the run. For a targeted edit of an existing `.pptx`, first round-trip the *unedited* original to get a baseline. If the baseline already loses something the user needs, stop and tell them before editing. After the edit, check that nothing outside the requested scope changed.
3. **Visual QA.** Lint cannot judge a slide.
   - Look at every preview image, and at the layout boxes, to find misaligned edges, short columns, crowding, overlap and dull slides.
   - The previews are presentlib's renderer. PowerPoint measures text, draws equations and lays out charts itself, so review the deck as PowerPoint renders it too (the quality chapter describes how).
   - Go through [references/review.md](references/review.md).
4. **Playback.** Previews are static. Watch the timing in Studio (`presentlib dev deck.html`) and, for a self-running deck, in PowerPoint's slide show.

**Fix the cause.** Shorten text, change the container, or move content to another block. Don't hide overflow by truncating or auto-fitting text, and don't suppress a warning unless the effect is intended.

## 8. Scripts and safety

Deck scripts run once, at build time. The `.pptx` carries no JavaScript: it is native shapes, text, pictures, charts and PowerPoint timing, so the recipient can edit it. Before building a project you didn't write, read its scripts, and use the security profile the documentation describes for decks you don't trust.

## Before handing over

- [ ] Saved preferences were applied and listed, and any new ones were offered for saving.
- [ ] The brief's required questions were answered or their answers stated as assumptions.
- [ ] The story template was chosen, and every slide was planned (beat, form, data and source, density) and checked against the standard before it was built.
- [ ] Authoring checks are clean. On a template, you gave the user the conformance summary and listed each exception with its reason.
- [ ] Slides are built from nested containers, with fixed positions only where section "Build slides from nested flow containers" allows them.
- [ ] Where fidelity mattered, the round trip was checked, against an unedited baseline for a targeted edit.
- [ ] You looked at every slide image, as presentlib and as PowerPoint render it, and went through the review list.
- [ ] Every number has a source, and every informative visual has alt text.
- [ ] Each data slide passes the ten-second test. A decision deck closes on the recommended option and a credible alternative, each with its cost.
- [ ] The motion follows the chosen mode and the reading order. A live deck has speaker notes. A self-running deck was watched end to end, and no slide advances before its last caption, or its last effect that is not meant to repeat, has finished.
- [ ] You told the user what you assumed, which facts need checking, and which checks you could not run.
