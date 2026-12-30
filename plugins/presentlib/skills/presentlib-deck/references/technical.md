# Technical content: formulas, code, diagrams and demos

Read this when a deck carries formulas, code, diagrams, system architecture, benchmarks or a live demo: research and engineering talks, tutorials, technical reviews. The rules here are starting points. Depart from one when the content needs it, and say why.

The documentation describes the elements for native equations, code blocks, diagrams and SmartArt, and their options. This file is about how to present them.

## Formulas

- **Body size.** A formula is set at the body size of the text around it, and every formula on a slide is the same size. A symbol that works as a row or column label may be larger.
- **Tall formulas get their own line.** A fraction with stacked limits, a sum or product with limits above and below, aligned rows or cases go on a display line, never inline in a sentence (the documentation explains why inline ones collide with the line above).
- **Write a derivation as one aligned block,** with its rows lined up on the equals sign. Don't split it into hand-placed rows.
- **Write plain notation.** Let the typesetter space operators and punctuation. Don't add manual spacing unless the notation itself calls for it.
- **In a narrow column,** write a long range or condition in words beside the formula rather than squeezing it into subscripts.
- **Define every symbol** on the slide where it first appears, and use the same symbol for the same thing on every slide.
- **Judge formulas as PowerPoint renders them,** not only in the previews.
- **Keep symbols and units out of uppercased text.** Uppercasing can change a symbol's meaning (see the documentation's pitfalls).

## Code

- **Show only the lines that matter.** About ten to fifteen lines on a live slide, at a size the back row can read, and never below the deck's small size. Cut boilerplate and put the full listing in the notes, the appendix or a link.
- **Point at the line being discussed.** Highlight it, and dim or omit the rest. Reveal line by line only when the order of the lines is the point.
- **Code as text, never a screenshot,** so it stays searchable, editable and sharp.
- **Name the language and the version** where it matters, and make sure the code runs as shown.

## Diagrams

- **Native and editable.** Draw flowcharts, sequences, processes and hierarchies with native diagram elements or shapes and connectors, so the recipient can edit them and Morph can move their parts.
- **Show the subject itself.** For a circuit, a board position, a molecule or a device, draw the thing, not only a chart about it.
- **One grammar per deck.** The same shapes, line weights, arrowheads and colours mean the same things on every slide.
- **Flow in reading order,** left to right or top to bottom. Label the edges that carry meaning.
- **Reuse one diagram across slides.** Make it a reusable part, and change only what the beat changes, so Morph shows what moved.

## Architecture slides

- Start from the whole system, then zoom in on the part under discussion. A push-in shows the change of level, and a pull-back returns to the whole.
- Highlight the part the slide is about and grey the rest, so the audience always knows where they are.
- Name the interfaces and the data that crosses them, not only the boxes.

## Benchmarks and results

- **State the setup** in the source line: hardware, software and versions, the dataset or workload, and the number of runs.
- **Show the spread,** not only the mean: error bars, ranges or the individual runs.
- **Show the baseline** you compare against, on the same scale. Label a log scale as one.
- **Keep the negative results.** A run at chance, a bound that was too loose or a method that failed is part of the story ([story.md](story.md)), and it makes the result more credible.
- Never pick the favourable runs. If a subset is shown, say how it was chosen.

## Live demos

- **Plan for failure.** Have a recorded version of the demo, and backup slides with the key states as images, ready to switch to.
- **Say what to watch for** before the demo starts, and what it showed afterwards, on a slide.
- **Make it repeatable.** Use fixed input data and a known starting state, so the demo does the same thing every time.
