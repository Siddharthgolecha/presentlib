# PowerPoint object animations

Use CSS for reusable presets and `animate-sequence` for steps with individual settings. Studio Presenter and Playground fullscreen play the sequence. Find the exported effects in PowerPoint's Animation Pane. Static SVG, PNG and PDF previews show the full slide by default. Pass `--initial-preview` to omit objects whose first visibility effect is an entrance. PowerPoint’s editor shows all editable objects. Use Slide Show or the Animation Pane to see their timed appearance.

## CSS presets

```html
<deck>
  <style>
    .milestone { animation: pptx-entrance-fade 350ms 100ms; }
    .route { animation: pptx-motion-path-custom 800ms; }
    .route { animation-path: path("M 0 0 C 25 -50 125 -50 150 0"); }
  </style>
  <slide>
    <h1 class="milestone">Harbor shuttle departure</h1>
    <shape kind="ellipse" width="60pt" height="36pt" fill="#eab84b" class="route">Boat</shape>
  </slide>
</deck>
```

The shorthand takes the preset name, duration, optional delay and iteration count. Two times mean duration followed by delay. The normal CSS cascade applies. Each companion list cycles or truncates to the length of the final animation-name list. Omitted duration uses the captured PowerPoint default. `animation: none` disables the CSS sequence.

| Property | Values |
| --- | --- |
| `animation` | A list of `pptx-*` presets, times and iteration counts, or `none` |
| `animation-name` | A list of `pptx-*` effect names |
| `animation-duration`, `animation-delay` | Times such as `350ms` or `0.35s` |
| `animation-iteration-count` | A number or `infinite` |
| `animation-order` | Positive slide-wide step number |
| `animation-trigger` | `on-click`, `with-previous`, `after-previous` or `click(#object-id)` |
| `animation-effect-direction` | Direction or orientation supported by the selected preset |
| `animation-effect-option` | A captured choice such as `8-spokes` for Wheel |
| `animation-build` | Target-specific build, such as `paragraph` for a list or `series` for a chart |
| `animation-after-effect` | `hide` or `hide-on-next-click` |
| `animation-repeat-until` | `next-click` or `slide-end` |
| `animation-sound` | A list of PCM WAV `url(…)` values or `none` |
| `animation-path` | `path("…")` with SVG path data |

A motion path starts from the object's center. Unitless coordinates inside `path()` are slide CSS pixels. Positive x moves right and positive y moves down. A move of `L 100 100` is diagonal even on a widescreen slide. PowerPoint stores the converted slide fractions.

## Sequences

`animate-sequence` takes a JSON array. Each step has an `effect` without the CSS `pptx-` prefix. It can also set `order`, `durationMs`, `delayMs`, `trigger`, `build`, `path`, `option`, and `options`. Set `order` on individual steps to interleave effects across objects. Steps with no order follow those with an explicit order.

Deck scripts can build these arrays with [`presentlib.motion`](js-templates.md#motion-helpers), which writes With Previous steps at absolute delays and works out how long a self-running slide needs. [`presentlib.sankey`](js-templates.md#sankey-diagrams) uses it to time a flow diagram that pours from left to right.

```html
<deck title="Route order">
  <script>
    const routeSteps = [
      { effect: "entrance-fade", order: 10, durationMs: 350 },
      { effect: "emphasis-spin", order: 30, options: { amount: 12 } }
    ];
  </script>
  <slide>
    <p animate-sequence="{{ routeSteps }}">West Pier route</p>
    <p style="animation: pptx-entrance-appear; animation-order: 20">Market landing</p>
  </slide>
</deck>
```

Deck scripts run during compilation in the CLI, Studio, Python and the Playground, which expands them in a separate script worker. With the direct WebAssembly exports, pass the array as literal JSON.

```html
<deck title="Route order">
  <slide>
    <p animate-sequence='[{"effect":"entrance-fade","order":10,"durationMs":350},{"effect":"emphasis-spin","order":30,"options":{"amount":12}}]'>West Pier route</p>
    <p style="animation: pptx-entrance-appear; animation-order: 20">Market landing</p>
  </slide>
</deck>
```

Advance once to reveal West Pier, again to reveal Market, and a third time to rotate the West Pier label. An explicit sequence supplies the effects. Steps without a `trigger` use the corresponding CSS `animation-trigger` if present, or `on-click` by default. CSS overrides legacy `animate*` settings on the same object. Use `[]` to clear the explicit sequence.

Use `<group>` or the `group` attribute to animate several shapes together. For chart and SmartArt builds, animate the chart or diagram itself. A shape trigger references the unique HTML ID of a visible target on the same slide.

Effects on an object can follow its own shape-click step with `with-previous` or `after-previous`. Effects on other objects follow the main slide sequence. To run effects on several objects from one shape click, give the `click(#object-id)` step and each of its follow-up steps the same numeric `interactiveGroup` in their `animate-sequence` arrays.

### Effect options and builds

- Use `direction` in a sequence or `animation-effect-direction` in CSS to select a direction from the preset. Spin accepts `clockwise` and `counterclockwise`. Grow/Shrink accepts `horizontal` and `vertical`.
- Use `option` or `animation-effect-option` for a named choice from a preset, such as `8-spokes` for Wheel. Use `options` for settings with authored values, such as a custom rotation angle.
- In `options`, `amount` sets Spin in degrees, Grow/Shrink in percent of the original size, or Transparency in percent opacity. `color` supplies a hexadecimal color for color emphasis. Motion paths accept `locked` to preserve their slide position when the shape moves in PowerPoint and `reversePath` to play the path from its endpoint.
- Use `iterations` for a fixed repeat count or `repeatUntil` with `next-click` or `slide-end`. The `options` fields `autoReverse`, `rewind`, `smoothStart`, and `smoothEnd` control the effect's timing. The smooth values are percentages.
- Text builds accept `all-at-once`, `paragraph`, `word`, and `character`. With `all-at-once`, the paragraphs run in parallel on a single click. With `paragraph`, each paragraph gets its own advance. A styled text background joins the build by default. Set `options.animateBackground` to `false` to keep it separate. The default without a text build is PowerPoint's As One Object.
- Chart builds accept `series`, `category`, `series-element`, and `category-element`.
  - The step's duration applies to each part. The parts play one after another, so a four-category build of 300 ms takes 1.2 s. The chart's axes, gridlines and legend enter with the first part.
  - A line or area chart builds by segment, so its first category appears with the second.
  - `presentlib lint` counts every part when it checks a slide's `advance-after`.
- SmartArt builds accept `one-by-one`, `level`, `branch`, and `level-one-by-one`.

Each authored animation list is limited to 256 entries and 512 KiB. The compiler allows up to 4,096 expanded effects per slide and applies deck-wide byte limits during styling and layout. Studio and Playground can display a static slide when playback artwork or browser animation work exceeds its limit.

| Preset | Effect Options examples |
| --- | --- |
| `entrance-shape`, `exit-shape` | Set the direction to `in` or `out` and the option to `circle`, `box`, `diamond` or `plus`. |
| `entrance-wheel`, `exit-wheel` | Set the option to `1-spoke`, `2-spokes`, `3-spokes`, `4-spokes` or `8-spokes`. |
| `entrance-fade-zoom`, `exit-fade-zoom` | Set the option to `object-center` or `slide-center`. |
| `emphasis-spin` | Set the direction to `clockwise` or `counterclockwise` and the option to `quarter-spin`, `half-spin`, `full-spin` or `two-spins`. |
| `emphasis-grow-shrink` | Set the option to `tiny`, `smaller`, `larger` or `huge`. |
| `emphasis-transparency` | Set the option to `25`, `50`, `75` or `100`. |
| `motion-path-loops`, `motion-path-star` | Select a path with an option such as `loop-the-loop` or `8-point-star`. |

## Animation sounds

Set `animation-sound` to a project WAV file. It plays when the effect starts, including its click trigger and delay. A sound list cycles across the CSS effects. Use `none` on steps that should be silent.

```css
.gate-status {
  animation: pptx-entrance-fade 350ms 650ms;
  animation-trigger: with-previous;
  animation-sound: url("gate.wav");
}
```

Set `sound` on steps in literal `animate-sequence` JSON or pass it through a deck script.

```js
const gate = presentlib.motion.enter(650, "fade", 350, { sound: "gate.wav" });
```

Bind the resulting list with `animate-sequence="{{ gate }}"`. A simultaneous text build plays a single cue. Separate paragraph clicks each play the cue. The sound plays once per step start, including a step with repeating visual motion.

Try the complete West Pier rehearsal in [CSS](../examples/animations/audio/deck.html) and [deck JavaScript](../examples/animations/audio/scripted.html). Both versions use the same three bundled audio files and visual styles. Start the first slide, listen for the gate chime as its announcement fades in, then advance to hear the boarding cue over the continuing score. The score stops on the third slide.

```sh
presentlib dev examples/animations/audio/deck.html
presentlib build examples/animations/audio/scripted.html -o west-pier.pptx
```

To load the CSS example in Playground, zip `deck.html`, `styles.css`, `gate.wav`, `boarding.wav`, and `harbor-loop.mp3` at the archive root and import the project. Open fullscreen to hear it. If your browser blocks playback, select **Enable audio**. The Presenter can resume active music and play upcoming cues.

## Examples and verification

Run the [catalog](../examples/animations/catalog.html) in Studio or export it as PPTX. The [Harbor dispatch deck](../examples/animations/harbor.html) demonstrates a CSS preset, an interleaved sequence generated by JavaScript, and a motion path triggered by clicking a shape.

The [shuttle rehearsal](guide/06-structure-and-presentation.md#rehearse-animations-and-transitions) walks through a paragraph build, a shape-triggered motion path written as literal JSON, and timed slide advance in a single deck.

```sh
presentlib dev examples/animations/harbor.html
presentlib build examples/animations/harbor.html -o harbor.pptx
presentlib verify --native examples/animations/harbor.html --fail-on-loss
```

`verify --native` decompiles the built package, rebuilds it, and reports whether each slide's transition and animation timeline survived. It then counts each native feature, such as `animEffect transition=in filter=fade: 3 / 3 / 0`, as emitted / rebuilt / lost. `--fail-on-loss` makes the command fail when native signatures, animations, transitions or audio change, for use in CI.

The catalog includes all 107 preset entries exposed by the PowerPoint for Mac 16.115.1 ribbon, its direction and effect choices, additional native presets, and media controls. Each sample slide shows the CSS declarations for the effect and the PowerPoint preset it writes, and the slides are grouped into native sections by class. [`scripts/gen-animation-catalog.py`](../scripts/gen-animation-catalog.py) generates the deck from the compiler's preset table, `crates/presentlib-ir/src/animation/catalog.json`; `scripts/check-examples.sh` fails if the deck is out of date. The full catalog deck is sized for Studio. Use individual catalog slides or static JSON sequences in Playground.

Browser effects can differ in masks, color interpolation, and text shaping. Filled areas and strokes connecting multiple chart points can appear as series marks during category or element builds. SmartArt hierarchy builds use the diagram's item levels and branches. Morph uses the matching objects' current geometry and visibility on the outgoing slide and their initial geometry and visibility on the incoming slide.

## Motion design patterns

[Chapter 6](guide/06-structure-and-presentation.md#motion-storytelling-patterns) shows interactive tabs, persistent category blocks and Morph decks generated from data. This section collects the devices that a self-running film combines.

### Film grammar

A self-running film is a chain of automatic scenes. A few devices do most of the work:

- **Letterbox iris.** Use two black bars with stable `morph-id` values. They are closed on the first and last slide and open everywhere else, and Morph moves them between the two states. The bars also hold the chapter, the year and the narration.
- **Subtitle track.** Every caption sits at the same position in the lower bar. Each one fades in at its cue and out before the next. The last caption stays.
- **Layered reveals.** The hero visual comes first, then its numbered annotations, then the stats. Each label appears while the caption names it, so a dense scene never arrives all at once.
- **Push-in and pull-back.** Morph a small object into a full-frame version of itself on the next slide, or the reverse. Use `allow-offslide` on a target that deliberately extends beyond the frame.
- **Countdown chains.** Stack the numbers at one position and enter and exit each one a second apart.
- **Persistent tiles.** Give a few shapes stable `morph-id` values and recast them in every scene. In the launch film, five tiles start as scattered boxes. They become lines of code, an editor and its preview, a full-frame stage that shrinks back into a slide for the reveal, a fanned stack of cards, the slides a template generates, a terminal and runtime pills, and finally settle on the logo. Morph turns each cut into a move.
- **Flank match cuts.** Hold one word and a card at fixed positions, then change only the card's content and the word beside it on each beat, as in "Real [chart] charts." and "Real [equation] math.".
- **Timed advance.** Set `advance-after` to the full scene length, including any final hold. The timer starts after the incoming transition. With Previous effects run on the same slide clock.

```css
slide * { animation-trigger: with-previous; }
.bar   { position: absolute; left: 0; width: 960pt; height: 40pt; background: #000000; }
.bar.t { top: 0; }
.bar.b { top: 500pt; }
.bar.t.x { height: 270pt; }               /* closed */
.bar.b.x { top: 270pt; height: 270pt; }
.cap   { position: absolute; left: 60pt; top: 509pt; width: 840pt; text-align: center;
         animation: pptx-entrance-fade 320ms, pptx-exit-fade 260ms; }
.cap.l { animation: pptx-entrance-fade 320ms; }  /* the last caption stays */
```

```html
<!-- Closed bars and one caption. The slide runs for 8.5 seconds. -->
<slide name="open" transition="none" advance-after="8.5s">
  <shape class="bar t x" morph-id="bar-top" /><shape class="bar b x" morph-id="bar-bottom" />
  <p class="cap l" style="animation-delay: 900ms">Kazakhstan, a few seconds before 19:28 UTC.</p>
</slide>

<!-- The same bars without .x: Morph opens the iris. One delay per animation: in, then out. -->
<slide name="sputnik" transition="morph" transition-option="objects" transition-duration="1400ms" advance-after="21.8s">
  <shape class="bar t" morph-id="bar-top" /><shape class="bar b" morph-id="bar-bottom" />
  <p class="cap" style="animation-delay: 900ms, 7120ms">Sputnik 1 is a polished aluminium sphere, 58 cm across.</p>
  <!-- hero, hotspots and stats at their cues -->
</slide>
```

The Playground's [Escape Velocity trailer](../playground/src/examples/cinematic-timeline/deck.html) writes nine scenes this way. The full 33-scene film in the [Cookbook](guide/10-cookbook.md#scenario-2-self-running-cinematic-film) generates the same timing from its narration, so editing a caption retimes the whole scene.
