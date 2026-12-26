# Visual review

Lint checks geometry, timing and text wrapping. It cannot judge a slide. After every build, open each `previews/slide-N.png` at full size, and use `first-frames/` for animated decks. Go through this list. Fix the cause, rebuild, and look again.

## Each slide

- **Focal point.** Within a second, can you say what the slide is about? If two things compete, make one smaller, quieter or later.
- **Headline.** Is it a claim with its number, or a question the slide visibly answers, and not a topic word? Does it fit on one line, or break where you chose?
- **Alignment.** Do left edges, baselines and column gutters line up with the other slides? Objects placed with `x`/`y` drift easily. Compare neighbouring slides side by side.
- **Margins.** Is nothing closer than the deck margin to the slide edge, unless it bleeds on purpose?
- **Overlap.** Do any objects collide, a label sit on a line, or text cross a busy part of a photo? Lint does not check overlap between positioned objects.
- **Text.** Is the type size readable at presentation distance? No line should leave a single word alone at its end, and no number should sit on a different line from its unit. Is each label short enough for its box, with slack for PowerPoint?
- **Contrast.** Is text clear against its background, including text over photographs? Muted text must still pass 4.5:1 for body sizes.
- **Data.** Can the reader tell the units, the scale and the source? Are the series labelled where the reader looks? Does the chart show the one comparison the slide is about?
- **Evidence.** For each data slide, check:
  - Does the headline state the finding?
  - Does one line say why it happened?
  - Is the focal series the only accented colour?
  - Is the turning point marked and labelled?
  - Do two or three numbers beside the chart answer the obvious objections?
  - Can you get the claim, the cause and the ask in about ten seconds?

  Remove gridlines, legends, labels and series that do not serve the claim.
- **Photographs.** Is the crop deliberate, the subject not cut awkwardly, the image not stretched, and the credit present?
- **Generic patterns.** Watch for an identical card grid, decorative lines, icon bullets and filler slides. Replace them with content-specific layouts (see the skill).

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

The default previews draw every state at once, so captions stack and exits never happen. That is expected, not a bug. Review the motion instead:

- In `first-frames/`, does each slide open on a composed frame, not an empty one, unless the emptiness is deliberate?
- In Studio (`presentlib dev deck.html`), does each object appear as the narration or speaker reaches it, one new thing at a time?
- Does every caption stay up long enough to read aloud, and is the last effect finished before the slide advances?
- Do Morph pairs glide to their new places, without fading out and in? A fade means the objects do not match: check `morph-id` and names.

## Report to the user

When you hand the deck over, say what you checked, which facts and sources still need a human to confirm, and any trade-offs you made, such as text you cut to fit or labels you shortened.
