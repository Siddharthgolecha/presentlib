# QEC below threshold: narrative for the talk

Approved on 1 January 2027, and built from this plan. The slide plan below is the approved draft. The
section "As built" at the end records what changed in the build: the talk now presents the paper in
full, with each slide complete without the speaker.

## Brief (and the assumptions I made)

| | |
|---|---|
| Audience | Physicists and engineers who know qubits, gates and measurement. They have heard of the surface code but have not worked with its data. *Assumed.* |
| What they come for | To understand what "below threshold" means and whether the 2025 result holds up. They should leave with one number, Λ ≈ 2: each +2 in code distance halves the logical error, so bigger is now better. |
| Delivery | Presented live, a full session of 50–60 minutes, with a 20-minute cut as a custom show. |
| Motion | Auto-build: each slide builds itself in reading order within about 4 s, with no clicks. A question slide may hold its answer for one click. Morph where slides share the patch, the circuit or the lifetime bars. A fade between acts. |
| Sources | Only what the recipe already has: `published.json`, the two Zenodo records and `references.json`. Part 2 also has textbook illustrations computed at build time, each labelled as an illustration. There is no new data source. |
| Look | presentlib's white theme, 16:9 at 960 × 540 pt, with no lab or company logo. The disclaimer stays on the cover and the references slide. |
| Type scale | Title 28 pt bold with balanced wrapping, at most 2 lines. Hero number 40, lead 18, body 16, label 14 bold, caption 12, source line 10. The recipe currently uses 10 pt body and 6.5 pt footnotes, which are too small for a room. |
| Colour | By meaning, as now. Blue is the published 2025 neural-network results, teal is recomputed here from Zenodo, and orange is 2023. The code drawings get their own quiet inks: data qubits dark, measure qubits grey, and two light tints for the two kinds of check. |

## Story

**Template: hero's journey.**

**The point:** surface-code memories now get better as they get bigger. Λ = 2.14 means that each step of two in code distance halves the logical error.

**The question carried from the cover to the close:** *if you add qubits to protect a qubit, does it get better or worse?*

**The turns:**
1. A longer repetition code helps only below a threshold. Above it, more qubits make things worse. This is the toy answer to the question.
2. But real qubits also suffer phase flips, so the checks have to become a 2D surface code, which is harder.
3. In 2023 the answer was "barely": Λ = 1.04. That is the trial.
4. In 2025 it was a clear "better": Λ = 2.14. The recomputed data agrees, and the logical qubit outlives its best physical qubit. That is the reward.
5. But the best decoder is not yet real-time, the fit has to be extrapolated 20 distances, and rare bursts set a floor. That is the road back.
6. Is the surface code the only way? That is the return: a bivariate bicycle code could do the same job with a tenth of the qubits, at the cost of long-range wiring.

**The recurring visual device:** the distance-7 patch, drawn as native shapes from the Zenodo qubit coordinates. It appears on the cover. It opens up to one plaquette in Act II, grows from d = 3 to d = 7 by Morph, lights its checks when an error strikes, and returns on the close next to the 288-qubit bivariate bicycle block.

A second device is the **lifetime bars**. The physical qubit's lifetime appears on slide 4, and the same bars return on slide 27 with the logical qubit added.

**What is left out:** fault-tolerant gates, magic states and lattice surgery (memory only, as the papers are), the neural-network architecture, and any comparison of companies or roadmaps.

**Joins between beats** (in the notes): "but" and "therefore", never "and then".

## Slide plan

The numbers below are those of the signed-off plan. Slides added later are listed under "As built";
the order as built is `ORDER` in `figures.js`, which every slide number in the deck comes from.

Forms marked *illus.* are computed at build time and labelled "illustration" on the slide. Everything else is data or a quoted value with a source line.

### Cover and contents

| # | Title | Form, and what moves | Data and source |
|---|---|---|---|
| 1 | Surface-code memories now get better as they get bigger | The d = 7 patch, large on the right. Left: Λ = 2.14 ± 0.02 as a hero number, with one line saying what it means. The patch builds tile by tile from the centre. | Λ: qec2025. Patch: zenodo2025. Disclaimer in the source line. |
| 2 | Contents | Six questions with their slide numbers, computed from the script's section table. Two links: the full talk and the 20-minute cut (`#show:Short`). | none |
| new | The results come in six quantities, and each has a precise meaning in this paper | Added in the third pass. Six cards: d, ε_d per cycle (from the fidelity 1 − 2p_L), Λ, detection events and p_det, p_th with A, and the decoders with the colour key. | qec2025, fowler2012 |

### Part 1: Why can't a qubit just keep its state? (the ordinary world)

| # | Title | Form, and what moves | Data and source |
|---|---|---|---|
| 3 | *Divider:* Why can't a qubit just keep its state? | Title only | none |
| 4 | A physical qubit on this processor lasts about 100 μs, about 90 of its own error-correction cycles | Bars on one microsecond scale: the cycle (1.1), median physical lifetime (85) and best physical (119). T₁ and T₂,CPMG means as context. The bars wipe from the left along time. | qec2025 main text. I'll check the "about 90 cycles" wording against the 85–119 μs range and adjust it. |
| 5 | Is 10⁻⁶ per cycle within reach, when a cycle already sees several percent of its checks fire? | A log scale from 10⁻¹ to 10⁻¹⁰. It marks the detection probability per check (7.7–8.7%), the measured ε₇ (1.43 × 10⁻³) and the paper's yardstick, 10⁻⁶. The answer line says the gap is three orders of magnitude and the rest of the talk is about closing it. | pdet, ε₇, target: qec2025. **Check:** detection probability is not the physical error rate, and the slide must say so. |

### Part 2: How do you check a qubit without looking at it? (the call and the mentors)

| # | Title | Form, and what moves | Data and source |
|---|---|---|---|
| 6 | *Divider:* How do you check a qubit without looking at it? | | |
| 7 | Measure parities, not qubits: two checks locate any single bit flip in 000 | Three bits and two parity checks. A syndrome table of 4 rows: no flip, then a flip on each bit. The rows build one at a time. *illus.* | Textbook (Fowler 2012, Sec. I) |
| 8 | Does a longer repetition code help? Only below its threshold, where every curve crosses | Exact majority-vote logical error against p, for n = 1, 3, 5 and 7, log–log. The curves wipe in by series, then the crossing at p = ½ is marked. *illus.* (code capacity, perfect checks). It sets up the carried question. | Computed: Σₖ₌(n+1)/2..n C(n,k) pᵏ(1−p)ⁿ⁻ᵏ |
| 9 | One measure qubit and four CNOTs read a Z parity without reading the data | The Z check drawn by Qiskit, wires q₀–q₄. It fades in, then the labels for reset, the four CNOTs and the measurement appear in order. | fowler2012 Fig. 1b. The drawing comes from `stabilizer_circuit("Z")`, which the Qiskit script checks. |
| 10 | Phase flips need X checks: Hadamards on the measure qubit turn the same CNOTs around | The X check drawn by Qiskit, with two callouts for what changed: H before and after, and the CNOT direction reversed. The two drawings differ in width, so this slide fades rather than Morphs. | fowler2012 Fig. 1c, `stabilizer_circuit("X")` |
| 11 | The same checks in Qiskit, verified on every basis state | The `stabilizer_circuit()` listing, ≤ 15 lines, with the check the script runs. | `tools/stabilizer_qiskit.py` (verbatim check kept) |
| 12 | On a grid, each plaquette is one check, and neighbours share qubits | Push-in Morph from the patch to one plaquette, with its CNOT order on the spokes, then out to its neighbours. *illus.*, textbook CSS convention | fowler2012 |
| 13 | A distance-3 patch: 9 data and 8 measure qubits, with distance set by the shortest logical operator | The d = 3 patch as native shapes, with the logical operator drawn across it. | Patch: zenodo2025. Counts checked. |
| 14 | A distance-d patch needs 2d² − 1 qubits: 17, 49, 97 | Morph from slide 13, growing to d = 5 and then d = 7. Existing qubits stay put and new ones fade in. A small table of counts. | zenodo2025, qec2025. The d = 7 memory adds 4 leakage-removal qubits, for 101 in all. |
| 15 | Every 1.1 μs cycle measures all 48 checks, and an error shows up as checks that change | One flipped data qubit lights its neighbouring checks on the patch. A timeline strip shows measure, reset and leakage removal. *illus.* error | qec2025 (cycle 1.1 μs), SI Fig. S21 |
| 16 | A decoder must guess which errors caused the detections, and its guess sets the logical error | On the d = 5 patch: two detection events, the chain the decoder pairs them with, and a wrong pairing that causes a logical error. Then the decoders named here: matching, Libra, neural network. *illus.* | bausch2024, jones2024, fowler2013 |

### Part 3: When does bigger help? (narrowing to one question)

| # | Title | Form, and what moves | Data and source |
|---|---|---|---|
| 17 | *Divider:* When does bigger help? | | |
| 18 | Below threshold, each step of two in distance divides the error by Λ ≈ p_th/p | Three native equations, built term by term. A callback to slide 8: the same crossing, now for the surface code. Λ > 1 is better and Λ < 1 is worse. | fowler2012, qec2025 eq. (1) |
| 19 | In 2023, distance 5 beat distance 3 by only 4%: Λ = 1.04 | The 2023 ε₃ and ε₅ in orange on a log scale, with the authors' reading, "close to threshold", and the estimate that components had to improve by at least 20%. | qec2023, zenodo2023 (recomputed, teal) |
| 20 | Between 2023 and 2025, coherence tripled and detection probability halved | Pairs of bars 2023 → 2025: T₁ 20 → 68 μs, T₂ 30 → 89 μs, detection probability 18.5% → 8.7%, cycles 25 → 250, and leakage removal every cycle. | qec2023, qec2025 |

### Part 4: Below threshold? (the ordeal and the reward)

| # | Title | Form, and what moves | Data and source |
|---|---|---|---|
| 21 | *Divider:* Below threshold? | | |
| 22 | Each memory run decays, and its logical error per cycle is the slope | Logical fidelity against cycles, 10–250, for d = 3, 5 and 7 (Libra, Zenodo). The series wipe in from the left. Then: 14 patches × 2 bases × 13 durations × 50,000 shots. | zenodo2025 |
| 23 | Two weighted line fits turn 18.2 million shots into Λ | `error_per_cycle` and `fit_lambda`, ≤ 15 lines each. The line being discussed is highlighted, and the rest of the fit is in the appendix. | `tools/fit_lambda.py` (verbatim check updated to the new excerpt) |
| 24 | Logical error per cycle more than halves each time the code distance grows by two | The main chart: ε_d against d, log scale, neural network in blue. It builds one series at a time, then the ÷2.15 and ÷2.12 steps, then Λ = 2.14 ± 0.02. | qec2025 SI Table S1 |
| 25 | Recomputed from the open data, Libra gives Λ = 2.04 ± 0.02, as the paper does | The same chart with the teal Libra series added by Morph, beside a three-row table of paper and recomputed values. The build stops if they disagree. | zenodo2025, qec2025 |
| 26 | Where the codes sit: 9 distance-3, 4 distance-5 and 1 distance-7 patch, averaged | The patch atlas as three small native patches. | zenodo2025 |
| 27 | The distance-7 logical qubit lives 2.4 times longer than its best physical qubit | Callback to slide 4: the same bars with the logical qubit (291 μs) added. Beyond breakeven. | qec2025 |
| 28 | Λ belongs to the processor and the decoder together | Λ by decoder: correlated matching and Libra from Zenodo, with the paper's values, and a Λ = 1 ref-line. The bars build by category. | zenodo2025, qec2025 |
| 29 | But the most accurate decoder is 22 times too slow for real time | To-scale bars: the 1.1 μs cycle against 24 μs per cycle for the neural network. The real-time decoder keeps up (63 ± 17 μs latency) at Λ = 2.0 against 2.18 offline. | qec2025 Fig. 4 and SI |

### Part 5: What stands in the way? (the road back)

| # | Title | Form, and what moves | Data and source |
|---|---|---|---|
| 30 | *Divider:* What stands in the way? | | |
| 31 | If Λ held at 2.14, a distance-27 code would reach 10⁻⁶ per cycle with 1,457 qubits | The fit carried from d = 7 to 27 in a band marked "extrapolation, not measured", with a 10⁻⁶ ref-line carrying a native label. | qec2025 Outlook |
| 32 | CZ gates are the largest error, and the model still overpredicts Λ by 14% | A proportion bar: leakage and stray interactions are 17% of the budget. | qec2025 |
| 33 | Removing leakage every cycle raised Λ by 35% but cut detections by only 12% | Two bars. Takeaway: the errors are correlated. | qec2025 |
| 34 | Rare bursts set a floor near 10⁻¹⁰ per cycle: six in 5.5 hours | One square per burst along a 5.5 h timeline, and a d = 29 repetition code's Λ = 8.4 up to d = 11. The earlier 10⁻⁶ floor from high-energy impacts is gone. | qec2025 |
| 35 | Under injected errors, logical error scales as only about 80% of the ideal power of p | An ideal-against-measured bar. Halving p then gains 2^11.2 ≈ 2,400 rather than 2^14 ≈ 16,000. | qec2025 |

### Part 6: Is there a cheaper code? (the return)

| # | Title | Form, and what moves | Data and source |
|---|---|---|---|
| 36 | *Divider:* Is there a cheaper code? | | |
| 37 | A bivariate bicycle code could hold 12 logical qubits in 288 qubits, a tenth as many | Squares to scale: 288 against 2,892. A table of the price: degree 6, long-range links, two layers. Circuit-noise simulation, not an experiment. | bravyi2024 |
| 38 | Bigger is now better, and what is still open | Callback: the cover patch returns with Λ = 2.14. The carried question is answered. Open items: real-time decoding at full accuracy, bursts, connectivity for qLDPC codes. | qec2025, bravyi2024 |

### Appendix (after the close, for questions)

| # | Title | Form, and what moves | Data and source |
|---|---|---|---|
| 43 | Appendix: logical error per cycle by distance and decoder | SI Table S1 with the Libra values recomputed from Zenodo, and SI Fig. S14's non-uniform Λ | qec2025, zenodo2025 |
| 44 | Appendix: the neural-network decoder on every grid and basis | SI Table S7, checked to average to Table S1 | qec2025 |
| 45 | Appendix: component errors of the 105-qubit processor | SI Table S5 | qec2025 |
| 46 | Appendix: the 2023 and 2025 experiments side by side | The full comparison table | qec2023, qec2025 |
| 47 | Appendix: real-time and offline decoding on the 72-qubit processor | The three-decoder table | qec2025 |
| 48 | Appendix: the weighted line fit both fits use | `weighted_line()`, quoted verbatim, and how to rerun the fits | `tools/fit_lambda.py` |
| 49 | References | Built from `references.json` | |

**Length:** 49 slides: 6 dividers, the notation key, 35 content slides, 6 appendix slides and the
references, or 42 without the appendix.

**The 20-minute cut (`<custom-show name="Short">`):** cover, notation, lifetime, repetition, pauli, z-check, grow,
scaling, lambda-fan, step-2023, main-result, recomputed, breakeven, real-time, extrapolation, cost, bursts, overhead
and close.

## Presentlib features this uses, and the probe results (0.12.0)

- Flow containers with a `.page > .band > .pane > .block / .fig` tree, as in the DD reference. Fixed geometry is used only inside a figure's own `<stack>`, for chart overlays. *Probed:* overlays inside a `<stack>` are placed relative to the stack, and `<q-circuit x="0" y="0">` inside a sized box is placed relative to the box.
- Log charts keep the drawn 10ⁿ grid. *Probed:* a native log axis with `format="0E+0"` labels only the decades, as `1E-2`, which reads worse than 10⁻². The grid now sits in the chart's `<stack>`.
- The patch is drawn with native shapes. *Probed:* an inline `<svg>` exports as one picture, so Morph could only scale it.
- **Circuits are drawn by Qiskit** (your call). A new `tools/render_circuits.py` draws `stabilizer_circuit()` with Qiskit's matplotlib drawer in the deck's own palette. It writes vector SVGs to `assets/`, removing the DOCTYPE, inlining glyph references and styles, and dropping clip paths and ids. Without those fixes presentlib rejects or only partly rasterises the SVGs. *Probed:* the cleaned SVGs embed as vectors with no advisories. The drawing and the checked code then come from one function. The `<q-circuit>` component, its copies and the JS state-vector check leave this recipe; the Qiskit script keeps checking the parities. The plaquette on slide 12 stays native shapes, because its geometry is the point. *Preview bug found, to report:* in `--png` previews, a picture placed before an SVG picture on the same slide is not drawn (the PPTX and `--svg` are fine). Each circuit slide carries one picture, so this deck is not affected.
- `text-wrap: balance` titles, CSS counters for step numbers, `<slide-number />`, `<custom-show>` and `p-else-if`. *Probed:* the first three work.

## Facts confirmed before the build (answers of 1 January 2027)

1. **X and Z checks on the device.** The 2025 device measures ZXXZ on every check, the XZZX variant (Bonilla Ataides 2021), so there is no X/Z checkerboard on it. Slides 9–16 use the textbook CSS surface code on the device's layout, labelled "textbook convention". Slide 15's note says the device's code is equivalent up to Hadamards on alternate data qubits. Is that the framing you want?
2. **Slide 5** juxtaposes detection probability per check with ε. It must not read as "physical error rate = 8%". Would you rather I drop that juxtaposition and quote component error rates instead? That needs a new `where` from the paper's Fig. 1 or SI, which I would read from arXiv:2408.13687 and show you.
3. **Slide 4's "about 90 cycles".** 85–119 μs ÷ 1.1 μs is 77–108 cycles. I'll write the range unless you prefer a rounder phrase.
4. **Slide 8's threshold of ½** holds for the code-capacity repetition code with perfect checks. It is there only as intuition and is labelled so. The real threshold is set by circuit noise and is far lower.

Answers: (1) the textbook convention, labelled, is fine; (2) the talk presents the paper, so it quotes
the component errors as well (SI Table S5, slide 5 and appendix slide 44) and keeps detection
probability apart from them; (3) the range, 77 to 108 cycles; (4) the threshold of ½, labelled as the
code-capacity illustration.

## As built

- **Every slide stands alone.** A review with the layout boxes (`--svg --show-boxes`) found slides
  with unused space. The reasoning that was only in the notes is now on the slide as context blocks
  and side panels that build in last, so the deck can be presented and read as a demo. The notes
  keep the spoken joins.
- **The whole paper.** Added from the SI: the error budget (Table S6, slide 35), the component
  errors (Table S5, slides 5 and 44), every grid and basis (Table S7, slide 43), the non-uniform Λ of
  Fig. S14 (slides 33 and 42), and the hook-error CNOT order (Fig. S21, slide 13). Each has a `where`
  entry in `published.json` and, where the deck can recompute it, a `check()`.
- **Dropped.** The leakage-removal row on slide 22, because no quoted pair of values backed it. The
  notes still say that 2025 removed leakage in every cycle.
- **Titles.** Only two-line titles use `text-wrap: balance` (the `.bal` class), because lint warns
  on a balanced title that fits on one line.
- **Motion.** One click in the whole talk, on slide 5, where the logical row answers the question.
  Everything else builds With Previous within about 4 s. The patch slides 14 to 17 and the main result
  to its recomputation (26 to 27) Morph.
- **Pictures with their maths (second pass, 1 January 2027).** The talk explains with a drawing and
  its equation side by side. Three slides are new: bit and phase flips on a Bloch-sphere slice with the
  Pauli matrices and E = e₀I + e₁X + e₂Y + e₃Z (slide 9); what Λ compounds to, drawn for Λ = 0.9, 1,
  2 and 4 (slide 20); and what one logical qubit costs at distance 27, with the three patches' data
  qubits to one scale and the check results per cycle (slide 34, restoring the old recipe's syndrome
  volume). Added to existing slides: the syndrome as XORs (7), the parity map and the +1 eigenstate
  (10), HZH = X and the commutation sign count (11), [[d², 1, d]] and ⌊(d − 1)/2⌋ (14), 2d² − 1
  (15), a detection time strip with D<sub>t</sub> = m<sub>t</sub> ⊕ m<sub>t−1</sub> (16), the matching
  weight w = ln((1 − p)/p) (17), the fitted line with its numbers (26), d solved from the fit (33),
  1/Λ ≈ Σ wᵢpᵢ (35), and the rate k/n with qubits per logical qubit (40, restoring 241 against 24).
  Each number in an equation is computed in `figures.js`, with a `check()` where it restates the
  paper. The computed illustrations are labelled as such.
- **Symbols explained before they are used (third pass, 1 January 2027).** The parts are no longer
  called acts: dividers say "Part 1 of 6" and the contents lists Part 1 to Part 6. Slide 3 is new and
  defines the six quantities the results are stated in, so every later slide moves down one from the
  numbers in the bullet above. The audience is intermediate in quantum computing, so nothing explains
  kets, Paulis, XOR, circuit symbols or logarithms (a first draft did, and read as condescending).
  Captions define only what is specific to QEC or to this paper: T₂,CPMG (5), ε₇ per cycle (6), the
  logical fidelity 1 − 2p<sub>L</sub> (25), the matching weight w<sub>e</sub> (18), A, p and
  p<sub>th</sub> (20), the budget weights wᵢ (36) and leakage (16). The overhead slide (41) now
  writes the rate as Bravyi et al. do, r = k/2n with n = 144 data qubits, where it had divided k by
  all 288 qubits while calling that n. Slide numbers in the text and notes are computed from
  `ORDER`, which fixed three that had gone stale; `tools/fit_lambda.py` checks `ORDER`.
