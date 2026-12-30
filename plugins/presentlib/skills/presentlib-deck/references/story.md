# Tell the deck as a story

A deck is a story told one slide at a time. Research talks and papers already follow one, and so do product launches and results reviews: someone wants something, something stands in the way, and the deck shows what happened next. Pick the shape of that story before you list a single slide, then write each title as a beat in it.

Read this for every deck. A decision deck also follows [decision.md](decision.md). On a corporate template, the story fits inside the template's layouts ([templates.md](templates.md)), not the other way round.

## Choose the template first

| Template | Use it for | The beats, in order |
|---|---|---|
| **Hero's journey** | Research talks, papers, technical deep dives, case studies | Ordinary world: how things stand and why that matters. The call: the question. Mentors: prior work and what it settled. Threshold: narrowing the problem to one that can be answered. Trials: the attempts, including the ones that failed. Ordeal: the core result, and the setback inside it. Reward: what now works. Road back: the cost, the limits, the negative results. Return: what is still open, and a callback to the opening |
| **Question chain** | Tutorials, explainers, onboarding | Each slide answers one question and its answer raises the next. The last answer is the one the audience came for |
| **Decision arc** | Proposals, business cases, board papers | Situation, complication, resolution, decision. See [decision.md](decision.md) |
| **Before and after** | Launches, demos, product and tool talks | The world before and what it costs. The turn: what changed. The evidence that it works. The world after. What comes next |
| **Results chronicle** | Annual and quarterly reviews, project reports | What happened, why it happened, what it means, what comes next |

Name the template and list its beats before the slides. A beat may take several slides, and a short deck may merge beats, but the order holds. If no template fits, the deck probably has no single point yet. Go back to the brief.

When the user already has slides or a talk they have given, their order is the story. Find which template it follows and keep their sequence and their title voice. Raise the slides; don't rearrange the argument unless the audit finds a gap and the user agrees.

## Write each title as a beat

A content slide's title is one of two things:

- **A claim, with its number where the data has one:** "Delivery time fell from 14 days to 4". A qualitative claim ("Fixes now reach users the same day") is fine when no honest number exists. Never force one. Use it when the audience needs the finding before the evidence, as on a data slide or in a deck read alone.
- **A question the slide answers:** "Can we guarantee our win?", "What does the oracle actually change?". Use it when the slide is a step in an argument, as in a talk that builds suspense, a tutorial, or the open problems at the end.

A topic label ("Results", "Background", "Our approach") is neither, and it fails. So does a question the slide does not answer. The cover, section dividers (see below) and quote or photo plates are not content slides, and follow their own rules.

- **Answer every question on its slide.** Put the answer in one line, as the takeaway, where the eye ends: under the visual, in the notes column or at the foot. Read alone, the slide then carries both the question and its answer.
- **Name each act's question on its divider.** A section divider says what the act is about to find out ("Can quantum computing solve chess?"), not just its topic.
- **Mix the two kinds on purpose.** Questions open the acts and carry the argument; claims land the results. A deck that is all questions feels coy, and one that is all claims feels like a report.
- **Read the titles alone, in order.** They should tell the story, beat by beat, with nothing else on screen.

## Connect the beats

- **And, but, therefore.** Between slides, the notes join each beat to the next with "but" (a complication) or "therefore" (a consequence), not "and then". "And then" is a list, not a story. This is Randy Olson's ABT pattern from *Houston, We Have a Narrative*.
- **Keep the setbacks.** The attempt that failed, the bound that was too loose, the hardware run at chance: these are the trials. Leaving them out flattens the story and makes the result less credible.
- **Close with a callback.** The last content slide returns to the opening question or image and answers it, then says what is still open. No "Any questions?" slide.
- **Motion can carry the plot.** A Morph that returns an earlier diagram, a build that reveals the answer after the question, a picture that comes back changed: use these where they make a beat visible. See section 6 of the skill.

## Never invent the drama

The story orders real facts. It never adds a cause, a number, a quote, a rivalry or a stake the sources don't support. If the arc needs something the material lacks, such as a cost for the road back or a reason the first attempt failed, ask the user. Don't write it.

## Examples in the cookbook

The [cookbook](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/guide/10-cookbook.md) has complete decks for each template:

- **Hero's journey:** [the research talk on quantum error correction](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/guide/10-cookbook.md#scenario-4-research-talk-on-quantum-error-correction-below-threshold).
- **Question chain:** [the quantum algorithm walkthrough](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/guide/10-cookbook.md#scenario-3-quantum-algorithm-walkthrough-simulated-as-the-deck-builds).
- **Before and after:** [the engineering conference talk](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/guide/10-cookbook.md#scenario-5-engineering-conference-talk-from-the-repository).
- **Decision arc:** [the decision brief for a CI pilot](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/guide/10-cookbook.md#scenario-10-decision-brief-for-a-ci-pilot).
- **Results chronicle:** [the annual results review](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/guide/10-cookbook.md#scenario-1-annual-results-review-from-published-statements).
