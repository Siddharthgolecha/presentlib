# Decks that ask for a decision

This covers proposals, business cases, investment requests, pitches to leadership and board papers: any deck whose purpose is a decision. Its readers can agree with every slide and still not act. They act when the deck gives them three things:

- **A reason to act now.** Something is failing or at risk, and it costs something if nothing changes.
- **An outcome they want.** Revenue, cost, risk or a deadline met, in their terms. Not the mechanism that produces it.
- **A reason to believe it will work here.** The plan fits the systems, people and budget they already have, and the effort and risk are known.

If one of the three is missing, the decision stalls. The structure below makes each one a slide. It is the decision arc in [story.md](story.md), which covers the other story templates and how to write titles.

The [CI pilot brief](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/guide/10-cookbook.md#scenario-10-decision-brief-for-a-ci-pilot) is a complete four-slide example. It uses the repository's own GitHub Actions history, a shared list of causes and fixes, a labelled projection, and two options the maintainer can choose between.

## Write the decision first

Write the decision as one sentence before any slide: who decides, what they commit, by when, and what it costs. For example: "The engineering director approves two engineers for four weeks in April to bring the nightly test run under an hour."

- If you cannot write that sentence, the deck is not ready. Ask the owner what they want approved.
- **Missing facts.** If the brief lacks the consequence, the cost or a cause, ask. If you cannot ask, write a visible placeholder such as `[TBD: value of the Q3 renewals]` and list every placeholder for the user at handover. Never fill one with an invented figure, and never hand over a deck that still contains one.

## Tell it in four beats

The worked example below uses illustrative figures.

| Beat | Headline | The slide carries | Form |
|---|---|---|---|
| **1. Situation** | The problem now and what it puts at risk: "Nightly tests now take 3 h 40 min, so fixes miss the next release" | The measured problem, and the consequence with its amount or date | A chart of the metric against its threshold or target, with the consequence called out where the line crosses it |
| **2. Complication** | Why it is happening: "Why the nightly run has tripled" | The situation restated in one short line at the top, then two or three causes, each with its evidence | One column per cause, each with its own proof: a split, a count, a small chart |
| **3. Resolution** | The action and the result: "Sharding the suite across our existing runners brings it under an hour" | One fix per cause, in the same order and position, and why it works here: what it reuses, the effort, the risk | The cause columns again, each now holding its fix |
| **4. Decision** | The choice and its date: "Decide by 31 March: fix the run, or relax the Q3 promise" | Two options side by side: the recommended action, and not acting, chosen deliberately | Two blocks, the recommended one emphasised |

- **The situation needs tension.** "We moved to the new CI system in March" is background, not a situation. Pair the problem with what it costs if nothing changes.
- **Causes, not tasks.** The complication slide names what stands between the business and the outcome. It does not mention the proposal. If it lists what you will build, the audience has no reason yet to want it.
- **One fix per cause.** Number the causes and the fixes the same way. Drop any capability of the proposal that does not close a named cause, however impressive it is. Extra features invite debate about the features.
- **Two real options.** Option A is the recommendation: what it costs, which causes it removes, and the outcome. Option B is not acting, written as a decision someone could sensibly make: what it keeps (the budget, the people, the roadmap) and which plan changes to live with the consequence (a lower forecast, budgeted penalty credits, a later date). Never make it a straw man such as "do nothing and fail".
- **End on the decision.** The decision slide is the last slide the presenter shows. No "Any questions?", "Next steps" or "Thank you" slide after it.

A longer deck keeps the same order. Each beat may take more than one slide, for example one situation slide per metric, but the headlines, read alone, still go: problem and consequence, causes, fixes, decision.

## What stays on the slide, and what goes to the appendix

- **On the slide:** the evidence that the problem is real and the causes are right; the numbers that answer the likely objections (it is not seasonal, not one customer, not just us); the cost, the effort and the risk. Answers in an appendix invite the argument the slide is trying to avoid.
- **In the appendix:** how it works. Architecture, protocols, benchmarks beyond the one number that proves it fits, the task plan, the rollout and the rollback. Put these slides after the decision slide, and hide them from the slide show if the presenter should not step through them (the documentation describes hidden slides). Link to them from the resolution slide, and link back to the decision.
- **Cut:** company background and team history the audience already knows, and anything that neither proves a cause nor supports a fix.

## Build it so the mapping cannot drift

Keep the causes and their fixes in one list in the data file. Generate both slides from it, and stop the build when a cause has no fix or a placeholder remains:

```jsonc
{
  "draft": true,
  "decision": "Two engineers, four weeks in April",
  "causes": [
    { "cause": "End-to-end tests each build a fresh database", "evidence": "62% of the run",
      "fix": "Restore one snapshot per test", "fit": "Uses the existing test database" }
  ]
}
```

```html
<script>
  const D = loadJSON("data/decision.json");
  D.causes.forEach((c, i) => {
    if (!c.fix || !c.fit) throw new Error("cause " + (i + 1) + " has no resolution");
  });
  const open = JSON.stringify(D).match(/\[TBD:[^\]]*\]/g) || [];
  if (open.length && !D.draft) throw new Error("unresolved: " + open.join(", "));
</script>
```

Set `"draft": false` for the handover build. Every placeholder then stops the build.

- **Carry each cause to its fix.** Give each cause's numeral, and its panel if it has one, a Morph name (cause 1, cause 2 and so on). Give the matching fix the same names on the next slide, and Morph between the two slides. Each fix then arrives in its cause's place, so the one-to-one mapping is seen, not just claimed. The fix text has no Morph name, so it can enter with a fade after the Morph.
- **Keep the situation in view.** Give the situation headline a Morph name, and on the complication slide give the same name to the one-line restatement at the top. The problem shrinks into place instead of disappearing.
- **Vary the forms.** Three equal text cards on four slides in a row is the generic look the skill warns about. Give each cause the proof that suits it: a split bar, a count against a baseline, a small native chart. Make the decision slide two options, not two more cards of the same weight: the recommended option carries the accent colour and the cost in large type.

## Presented, pre-read or forwarded

- **Presented live.** Keep the words on the slide few. Put the transitions in the speaker notes: how the consequence leads to "so why is this happening?", and how the causes lead to the fix.
- **Read in advance.** Open with one summary slide: the situation, the causes, the resolution and the two options, one sentence each. It replaces an agenda, and a reader who stops there still knows what is being asked.
- **Forwarded.** The decision slide must stand alone. Put the cost, the owner, the date and the consequence of Option B on it, not only in the notes.
- **Motion.** Use the motion mode from the brief. A pre-read or forwarded deck is static or auto-built, and every slide ends on a complete frame. In any mode, reveal in reading order: the metric crosses its threshold, then the consequence appears; the causes appear one at a time; the fixes arrive by Morph. No clickable tabs or hidden panels.

## Before handing over

In addition to the skill's checklist:

- [ ] The decision fits in one sentence, with who, what, by when and the cost.
- [ ] The first content slide states a problem and its consequence. No background or "About us" slide comes before it.
- [ ] The complication slide lists two or three causes with their evidence, and does not mention the proposal.
- [ ] Each fix answers one numbered cause, in the same order, and the resolution says why it will work with what already exists.
- [ ] The decision slide sets the recommended option, with its cost and outcome, beside a credible Option B with its trade-off, and nothing but the appendix follows it.
- [ ] Objections are answered on the slides. The mechanism is in the appendix.
- [ ] The handover build has `"draft": false`, and you listed every assumption for the user.
- [ ] Read alone, in order, the headlines make the case.
