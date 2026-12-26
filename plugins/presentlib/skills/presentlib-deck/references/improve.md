# Improving an existing deck

Read this when the user already has slides and wants them better: a first draft, a deck made in PowerPoint, or an earlier presentlib `deck.html`. The aim is to keep their story and facts and raise the design, density and rigour. Do not start again from a blank page, and do not replace their content with your own.

## 0. Get a source you can edit

- **A presentlib `deck.html`.** Work on a copy.
- **A `.pptx`.** Decompile it into a project, with the round-trip check and a report:

  ```sh
  presentlib decompile draft.pptx -o work --verify-roundtrip --report work/report.json
  ```

  This writes `work/deck.html`, `styles.css` and `data.js`. Read the report. It gives the text retention, the mean position drift and the layout warnings. Treat the decompiled deck as a starting point: it captures what is on each slide, not why. Slides built from a template's placeholders, SmartArt, or heavy custom animation may come back approximate.
- **If the round trip loses a lot,** rebuild each slide from scratch in `deck.html` and use the original as a visual reference. Say so.
- Never overwrite the user's original file. Write everything to a new folder.

## 1. Audit before changing anything

Render every slide (`presentlib build work/deck.html -o work/deck.pptx --png work/previews --png-scale 1`) and look at each image. Compare with the original in PowerPoint or LibreOffice (`soffice --headless --convert-to pdf`) when you can, so you know which problems are the draft's and which came from the decompile.

Write a short audit and show it to the user. For each slide give:

- its one point, in a sentence, or "unclear" if the slide has none, and its beat in the story;
- what falls short of the standard below;
- the fix you propose, and which facts it needs.

Before the per-slide list, audit the story. Read the draft's titles alone, in order, and name the template they follow ([story.md](story.md)): usually a hero's journey for research, a decision arc for a proposal. List its beats and mark where each slide falls. Report any beat that is missing, any setback that was cut, and any question title the slide does not answer. Keep the user's order and title voice. A reordering is a proposal for the user, not a fix to make quietly.

Wait for the user's go-ahead unless they asked you to proceed. A list of numbers the draft states but cannot source is a finding, not something to fill in.

### Standard for the audit

Audit against [the standard every slide meets](../SKILL.md#the-standard-every-slide-meets): the same standard a new deck is planned against. Also look for problems that come from the decompile, such as shifted objects, lost fills and text that now wraps.

## 2. Rebuild

1. Keep the user's wording, order and facts wherever they are good. Change them only where the audit found a problem, and record each change.
2. Move the facts into JSON or CSV next to the deck. Compute every derived figure in the deck's script from that data, with a check that throws when the parts do not reconcile. See [corporate.md](corporate.md#store-the-lines-check-them-derive-the-rest) for the pattern.
3. Rebuild slide by slide with the design rules in [SKILL.md](../SKILL.md). Keep the user's template if they have one (`--template`).
4. Run the build, look, fix loop in section 7 of the skill, then the visual review in [review.md](review.md).

## 3. Hand over

Give the user:

- a per-slide list of what changed and why, and which of their facts you could not verify;
- the checks you ran, and any you could not run;
- the new `.pptx`, next to the original and not over it.
