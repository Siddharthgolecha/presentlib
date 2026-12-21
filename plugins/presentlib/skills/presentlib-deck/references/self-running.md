# Self-running decks

A self-running deck plays like a film: a lobby loop, a recorded walk-through, or a story told before a talk. Every slide advances on its own, and a click skips ahead. The full worked example is the 33-scene Escape Velocity film in the [cookbook](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/guide/10-cookbook.md#scenario-2-self-running-cinematic-film). [Film grammar](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/guide/06-structure-and-presentation.md#film-grammar) explains the visual language.

## The narration sets the clock

Write each scene's narration first, one caption per idea. Each caption stays up long enough to be read, at 200 words a minute and never less than 3 s. Everything else is timed from the captions: a fact appears while its caption is on screen, and the scene ends when the last caption has been read.

`presentlib.motion` does the arithmetic:

```html
<deck title="Launch" size="16:9">
  <script>
    const { enter, leave, along, kenburns, seq, end, track, svgPath, ellipse } = presentlib.motion;
    const narration = track([
      "Liftoff at 13:32 UTC, from Launch Complex 39A.",
      "Twelve minutes later the stack is in orbit, 190 km up.",
    ], { leadMs: 800 });
    const orbit = ellipse(480, 250, 220, 90, { startDeg: 180, turns: 0.5 });
    const craft = seq(enter(narration.cue(1), "zoom", 400), along(narration.cue(1) + 400, 3200, orbit));
    const plate = kenburns(0, narration.endMs, 108);
    export const scene = { narration, orbit, craft, plate, ms: end(craft, plate, narration.endMs) + 400 };
  </script>
  <slide transition="fade" transition-duration="900ms" advance-after="{{ scene.ms }}ms">
    <shape kind="rect" x="0pt" y="0pt" width="960pt" height="540pt" fill="#0d1420" animate-sequence="{{ scene.plate }}" />
    <svg x="0pt" y="0pt" width="960pt" height="540pt" viewBox="0 0 960 540" decorative>
      <path d="{{ svgPath(scene.orbit) }}" fill="none" stroke="#5f7fa6" stroke-width="1.5" />
    </svg>
    <shape kind="ellipse" x="250pt" y="240pt" width="20pt" height="20pt" fill="#f2c14e" animate-sequence="{{ scene.craft }}" />
    <shape kind="rect" x="0pt" y="470pt" width="960pt" height="70pt" fill="#000000" />
    <p p-for="c in scene.narration.items" x="60pt" y="490pt" width="840pt"
       style="font-size: 15pt; color: #f4f6fa; text-align: center" animate-sequence="{{ c.seq }}">{{ c.text }}</p>
  </slide>
</deck>
```

- `track()` returns the captions with start and end times, a `seq` for each (fade in, fade out before the next), `cue(i)` and `endMs`.
- `end()` takes steps and plain times. `end(steps, narration.endMs)` waits for the last effect and the last caption. Add a short hold (300–600 ms) before the transition.
- The craft is centred on the first point of the orbit, so `along()` moves it exactly along the drawn path.
- Every helper writes With Previous steps at absolute delays, so the scene is one automatic timeline. PowerPoint, Studio and Playground play it the same way.

## Scene grammar

- **Layers in reading order.** Show the hero visual first, then numbered annotations, then a data rail of three to five figures, each pinned to the caption that mentions it. Bring in no more than one new thing at a time.
- **Fixed furniture.** Keep the same caption bar, chapter label and progress marker on every scene. Make it a component, so it is identical everywhere.
- **Continuity.** Use Morph (`transition="morph"`, matching `morph-id`) within a chapter, so shared objects glide to their new places. Fade through black between chapters.
- **Photographs.** A slow Ken Burns push (`kenburns()`, about 104–112 %) over the whole scene keeps a still image alive. Crop so the subject survives the push.
- **Exits.** An object that leaves should do so before the next caption, not on top of it. `life(in, out)` pairs an entrance and an exit.
- **Credits.** End with the sources and photo credits. The Credits entrance scrolls a block from below the slide to above it.

## Timing rules

- `advance-after` starts when the incoming transition ends. When it fires, PowerPoint advances and cuts off any effect still running. `presentlib lint` warns when automatic effects outlast the timer, but it cannot know reading time.
- An effect that repeats until the slide ends is meant to be cut off. Effects with a repeat count must finish before `advance-after`.
- Leave on-click effects out of a self-running deck. Use `advance-on-click="false"` only if clicks must not skip ahead.
- Keep resting states inside the slide. Mark objects that deliberately extend past the frame, such as an overscaled push-in, with `allow-offslide`.

## Checking a self-running deck

1. `presentlib lint deck.html --strict --accessibility --typography`.
2. `presentlib build deck.html --strict --initial-preview --png first-frames` to see each scene's opening frame. The default preview stacks every state.
3. `presentlib dev deck.html` and watch every scene in the presenter view. Read each caption aloud: if you cannot finish it, give it more time.
4. Open the `.pptx` in PowerPoint Slide Show and watch a few scenes there too. To make a video, use PowerPoint's movie export. It honours the slide timings, so the scenes must not be cut short.

## Script budget

Long films do a lot of work at build time. Wrap every helper that templates call in `memo()`, and compute each scene's layout once. If the build still needs more than 500 ms, raise it for local builds with `--script-timeout-ms`.
