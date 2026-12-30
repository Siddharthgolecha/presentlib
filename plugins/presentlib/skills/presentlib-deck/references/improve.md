# Improving an existing deck

Read this when the user already has slides and wants them better: a first draft, a deck made in PowerPoint, or an earlier presentlib deck. The aim is to keep their story and facts, and raise the design, density and rigour. Don't start again from a blank page, and don't replace their content with your own.

## 0. Settle the brief and the scope

Load saved preferences as in section 0 of the skill. The draft answers most of the brief, so ask only for what it cannot tell you:

- **Audience and delivery:** who will see it, how much they know, and whether it is presented live, read alone or self-running.
- **What the user wants changed,** and anything that must stay as it is.

Then agree the **scope**, because it decides what you may touch:

| Scope | What you do | What you must not do |
|---|---|---|
| **Review only** | Audit the deck and report. | Change any file. |
| **Targeted edit** ("fix this chart", "restyle the title slide") | Change only what was asked, and keep everything else as it is, including its layout and positions. | Reflow, restyle or reorder anything outside the request. |
| **Rebuild** (authorized by the user) | Rebuild slides in presentlib from nested flow containers, keeping the user's story and facts. | Change wording, order or facts without recording why. |

When the request is unclear, propose a scope and ask. Never widen it on your own.

## 1. Get a source you can edit

- **A presentlib deck.** Work on a copy.
- **A `.pptx`.** Decompile it into a new folder, with the round-trip check and a report. Choose the decompile mode by scope. The documentation describes the modes and what decompile keeps.
  - **Review only or targeted edit:** use an exact mode, which keeps every object where it is, so the edit cannot move anything else.
  - **Rebuild:** use the default mode, which infers flow containers to rebuild from.

  ```sh
  presentlib decompile draft.pptx -o work --exact --verify-roundtrip --report work/report.json   # targeted edit
  presentlib decompile draft.pptx -o work --verify-roundtrip --report work/report.json           # rebuild
  ```

  Read the report, and the documentation on what decompile keeps. A decompiled deck captures what is on each slide, not why.
- **Take a baseline before editing.** Rebuild the decompiled deck without changing it. That rebuild and its report are the baseline. Comparing the original with the baseline shows what the conversion itself loses, and comparing the baseline with your edited rebuild shows what your edit changed. If the baseline already loses something the user needs kept, stop and tell them before editing.
- **If the round trip loses a lot,** and the scope is a rebuild, rebuild each slide from scratch and use the original as a visual reference. Say so.
- **Never overwrite the user's original file.** Write everything to a new folder.

## 2. Audit before changing anything

Render every slide and look at each image. Compare it with the original as PowerPoint draws it, so you know which problems are the draft's and which came from the decompile (the documentation's quality chapter describes rendering in PowerPoint and LibreOffice). Use LibreOffice only when PowerPoint is not available, and say so.

Write a short audit and show it to the user. Before the per-slide list, audit the story:

- Read the draft's titles alone, in order, and name the template they follow ([story.md](story.md)): usually a hero's journey for research, a decision arc for a proposal.
- List its beats and mark where each slide falls.
- Report any beat that is missing, any setback that was cut, and any question title the slide does not answer.
- Keep the user's order and title voice. A reordering is a proposal for the user, not a fix to make quietly.

Then, for each slide, give:

- its one point in a sentence, or "unclear" if it has none, and its beat in the story;
- what falls short of [the standard every slide meets](../SKILL.md#the-standard-every-slide-meets), plus any problem the decompile introduced, such as shifted objects, lost fills or text that now wraps;
- the fix you propose, and which facts it needs.

Wait for the user's go-ahead unless they asked you to proceed. A number the draft states but cannot source is a finding, not something to fill in.

## 3. Change, within the scope

1. Keep the user's wording, order and facts wherever they are good. Change them only where the audit found a problem, and record each change.
2. **Targeted edit:** change only the requested objects. Then compare the edited rebuild with the baseline rebuild: the requested change is there, and everything else (other slides' text, positions and animation, and the theme, masters and layouts) is unchanged.
3. **Rebuild:** move the facts into data files next to the deck, and compute every derived figure with a check that stops the build when the parts don't reconcile (see [corporate.md](corporate.md#store-the-lines-check-them-derive-the-rest)). Rebuild slide by slide with the skill's design rules, from nested flow containers, rather than nudging the decompiled positions. Keep the user's template if they have one.
4. Run the four-stage check in section 7 of the skill, then the visual review in [review.md](review.md).

## 4. Hand over

Give the user:

- a per-slide list of what changed and why, and which of their facts you could not verify;
- the checks you ran, any you could not run, and what the baseline showed the conversion loses;
- the new `.pptx`, next to the original and not over it.
