# Visual review

Lint checks syntax, geometry, timing and text wrapping. It cannot judge a slide, and it does not check contrast or reading order. After every build, open each preview image at full size, and the opening frames of an animated deck. Go through this list. Fix the cause, rebuild, and look again.

## Each slide

- **Focal point.** Within a second, can you say what the slide is about? If two things compete, make one smaller, quieter or later.
- **Headline.** Is it a claim, with its number where the data has one, or a question the slide visibly answers, and not a topic word? A cover, a divider or a quote or photo plate may differ. Does it fit in at most two lines, breaking where you chose?
- **Structure.** Is the slide built from nested flow containers, with fixed positions only where the skill allows them? Look at the layout boxes: things that belong together should share a block, and blocks should sit in panes and bands.
- **Alignment.** Do left edges, baselines and column gutters line up, on this slide and with the other slides? Do columns side by side end together, or is the difference deliberate? Compare neighbouring slides side by side.
- **Hierarchy.** Is the title the largest text, apart from a hero number the slide is about? Is every heading bigger than the text under it? Do formulas and code follow [technical.md](technical.md)?
- **Reading order.** Does the slide read in the language's reading order (top left to bottom right, or top right to bottom left in a right-to-left language), and does the build follow the same path? Is the takeaway last?
- **Margins.** Is nothing closer than the deck margin to the slide edge, unless it bleeds on purpose?
- **Overlap.** Do any objects collide, a label sit on a line, or text cross a busy part of a photo? Lint does not check overlap between positioned objects.
- **Text.** Is the type size readable at presentation distance? No line should leave a single word alone at its end, and no number should sit on a different line from its unit. Is each label short enough for its box, with slack for PowerPoint?
- **Contrast.** Is text clear against its background, including text over photographs? Muted text must still pass 4.5:1 for body sizes. Check this yourself: lint does not.
- **Data.** Can the reader tell the units, the scale and the source? Are the series labelled where the reader looks? Does the chart show the one comparison the slide is about?
- **Evidence.** Does each data slide follow the [data-slide steps](../SKILL.md#data-slides-make-the-chart-prove-the-headline) and pass the ten-second test? Remove gridlines, legends, labels and series that do not serve the claim.
- **Photographs.** Is the crop deliberate, the subject not cut awkwardly, the image not stretched, and the credit present?
- **Generic patterns.** Watch for an identical card grid, decorative lines, icon bullets and filler slides. Replace them with content-specific layouts (see [section 4 of the skill](../SKILL.md#4-avoid-the-generic-ai-deck-look)).

## The whole deck

- **Rhythm.** Do the layouts vary with the content (number, chart, photo, diagram, timeline) while the grid, palette and type scale stay the same?
- **Story.** Read only the titles, in order, with nothing else on screen:
  - Name the story template ([story.md](story.md)) and mark which beat each title is. A beat with no slide, usually the turn or the setback, is a gap.
  - Is each question title answered on its own slide, in a takeaway line?
  - Does each section divider name the act's question?
  - Do the notes join slides with "but" and "therefore", not "and then"?
  - Does the close call back to the opening question or image?
- **Decision decks.** Do the headlines go from the problem and its consequence, to its causes, to one fix per cause, to the decision? Does each fix sit where its cause was? Is the alternative to the recommendation a choice someone could sensibly make, and is the decision slide the last one before the appendix?
- **Consistency.** Do the same things look the same everywhere: chapter labels, sources, captions, legends?
- **Ending.** Does the deck close on its point or its decision? For a review or film, check that any sign-off adds a takeaway, source credit or a visual callback that completes the story.

## Animated and self-running decks

Static previews cannot show motion (the documentation describes what they draw). Review the motion instead:

- Does each slide open on a composed frame, not an empty one, unless the emptiness is deliberate?
- In Studio (`presentlib dev deck.html`), does each object appear as the narration or speaker reaches it, one new thing at a time?
- Does the motion follow the mode chosen in the brief? For a live deck, count the clicks in the `.pptx` rather than guessing.
- Where fidelity mattered, did the round trip lose nothing the user needs, judged against the baseline for a targeted edit?
- Does every caption stay up long enough to read aloud, and is the last effect finished before the slide advances?
- Do Morph pairs glide to their new places, without fading out and in? A fade means the objects do not match: check that each pair shares its Morph name.

## Report to the user

When you hand the deck over, say what you checked, which facts and sources still need a human to confirm, and any trade-offs you made, such as text you cut to fit or labels you shortened.
