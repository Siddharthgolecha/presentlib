# Slide transitions

A transition belongs to the slide you are entering. Presentlib exports it as an editable PowerPoint effect. Use the **Present** button in Studio or fullscreen in Playground to play transitions in the browser.

```html
<deck transition="fade" transition-duration="350ms" advance-on-click="true">
  <slide transition="none"><h1>Harbor shuttle launch</h1></slide>
  <slide transition="push" transition-dir="left" transition-duration="0.65s">
    <h1 morph-id="route">West Pier to Market</h1>
  </slide>
  <slide transition="morph" transition-option="words" transition-duration="850ms">
    <h1 morph-id="route">West Pier to Market and Library</h1>
  </slide>
  <slide transition="none" advance-on-click="false" advance-after="2s">
    <h1>Service starts Saturday</h1>
  </slide>
  <slide><h1>Operations contacts</h1></slide>
</deck>
```

The [catalog](../examples/transitions/catalog.html) previews every effect family, and the [launch deck](../examples/transitions/launch.html) combines effects and timed advance in a briefing. The [presentlib launch film](../examples/transitions/presentlib-trailer/deck.html) chains 41 scenes with Morph, character-by-character Morph, hard cuts and `advance-after`, and plays on its own. [`deck.pptx`](../examples/transitions/presentlib-trailer/deck.pptx) embeds the original score as background audio. The [720p movie export](../examples/transitions/presentlib-trailer/presentlib-trailer.mp4) includes the score and scene-synced effects. See the [credits](../examples/transitions/presentlib-trailer/CREDITS.md) for the soundtrack source. Run either deck with `presentlib dev deck.html` or export it with `presentlib build deck.html -o deck.pptx`. Use `presentlib verify --native deck.html` to compare transition settings after decompiling and rebuilding the exported file.

For a walkthrough that combines object Morph, a motion path and timed advance, open the [shuttle rehearsal](guide/06-structure-and-presentation.md#rehearse-animations-and-transitions) in Studio or Playground.

## Settings and inheritance

`transition` on a deck supplies defaults. A slide can keep the inherited effect and change just the duration, direction, or option. Naming an effect on the slide starts it with that effect’s defaults. `transition="none"` clears the visual effect and leaves the advance settings active.

Write times as whole milliseconds (`850` or `850ms`) or seconds with up to three decimal places (`0.85s`). PowerPoint supports exact durations through its Office 2010 extension. A deck imported from PowerPoint may use `transition-speed="fast|medium|slow"`. Browser playback uses 500, 750, and 1,000 ms for those three legacy speeds, matching PowerPoint for Mac.

New effects use the defaults measured in the PowerPoint for Mac gallery, including timing changes for options such as Ripple from a corner or Fly Through with Bounce. Earlier Presentlib effects (`fade`, `push`, `wipe`, `cut`, `zoom`, `morph`, `split`, `reveal`, and `cover`) keep their 500 ms authoring default. Diagonal Wipe uses the 1 s Strips default. Set `transition-duration` to choose an exact time. The [gallery fixture](../crates/presentlib-cli/tests/fixtures/powerpoint-mac-gallery.json) records the native options and timings.

Click advance defaults to enabled. Set `advance-after="3s"` for timed advance or `advance-after="none"` to clear a deck timer. `advance-on-click="false"` disables clicks on the presentation stage. Keyboard and toolbar navigation remain available. The timer starts after the incoming transition. Object animations run during that interval. Effects still running when it fires are cut off; `presentlib lint` warns when a slide's automatic effects outlast its timer. Browser playback pauses while the tab is hidden, and reduced motion skips the transition while keeping the advance timer.

### Kiosk mode and slideshow loop

Set `kiosk="true"` to make the exported PowerPoint use full-screen kiosk mode, and `show-loop="true"` to restart the slide show after its last slide:

```html
<deck kiosk="true" show-loop="true">
  <slide advance-after="8s"><h1>Welcome</h1></slide>
  <slide advance-after="8s"><h1>Visit the information desk</h1></slide>
</deck>
```

These settings are written to `ppt/presProps.xml` as `p:showPr` with its `loop` attribute and, for kiosk mode, a `p:kiosk` child. Decompiling a PowerPoint file reads both values back into the deck attributes. Kiosk mode controls input and restart behavior in PowerPoint; browser playback does not apply kiosk mode or loop the presentation. See Microsoft's [ShowProperties](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.presentation.showproperties?view=openxml-3.0.1) and [KioskSlideMode](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.presentation.kioskslidemode?view=openxml-3.0.1) references for the PresentationML mapping.

Try the [two-slide pilot status display](../examples/guide/06-structure-and-presentation/kiosk-loop.html).

Use `transition-dir` for direction. The older `transition-direction` spelling is accepted. If both disagree, the compiler uses `transition-dir` and issues a warning. Invalid effects, settings, and duplicate Morph names fail a build in strict mode.

## Transition sounds and background music

Set `transition-sound="boarding.wav"` on an incoming slide or set `transition-sound: url("boarding.wav")` in CSS. The PCM WAV cue can accompany a visual effect or play on its own.

```css
slide.opening {
  background-audio: url("harbor-loop.mp3");
  background-audio-slides: 2;
  background-audio-loop: true;
}
```

The music starts on the opening slide and continues onto the second slide. The count includes the declaring slide and defaults to one. Use `end` to count through the last slide. Looping defaults to `false`. MP3, PCM WAV, and AAC M4A are supported for music. A slideshow that begins inside a range starts music only if the current slide declares a track.

Declare slide audio on an HTML-authored slide. The slide attributes `background-audio`, `background-audio-slides`, and `background-audio-loop` use the same settings. Script expressions can set these attributes from deck data. PowerPoint shows an editable audio object for the track in the editor and hides its icon during Slide Show. Find the transition cue on the **Transitions** tab.

[Rehearse the complete audio example](animations.md#animation-sounds).

On PowerPoint for Mac 16.115.1, the rehearsal’s transition cue played during Slide Show. An MP4 export of its timed version included the animation cue and background music and omitted the transition cue.

### Put the cue back in the MP4

For a cue that should play during the visual transition, mix its WAV into the exported movie at the first transition frame. This keeps the authored PowerPoint deck and its Slide Show cue intact. Use the time measured in the exported movie, since frame rounding can shift it from the sum of the authored slide timers.

The example below adds `boarding.wav` at 3.037 seconds in the timed rehearsal. It mixes with the movie’s existing audio and copies the encoded video.

```sh
ffmpeg -i rehearsal.mp4 -i boarding.wav \
  -filter_complex '[0:a:0]aresample=48000,aformat=channel_layouts=stereo[bed];[1:a:0]aresample=48000,aformat=channel_layouts=stereo,adelay=3037:all=1[cue];[bed][cue]amix=inputs=2:duration=longest:normalize=0[audio]' \
  -map 0:v:0 -map '[audio]' -c:v copy -c:a aac -b:a 192k \
  -movflags +faststart rehearsal-with-cue.mp4
```

For a cue that can play after the transition, put `animation-sound` on an entrance effect that starts `with-previous` on the incoming slide. In the Mac movie export, this cue followed the visual fade. Use this cue in place of the transition sound if the same deck will also play live.

## Effect names and options

| PowerPoint effect | Presentlib value | Settings |
| --- | --- | --- |
| Cut, Fade | `cut`, `fade` | `smooth`, `through-black` |
| Push, Wipe | `push`, `wipe` | `left`, `right`, `up`, `down`. Push and Wipe name the direction of travel. For example, `up` enters from the bottom. Diagonal Wipe exports as Strips. |
| Cover, Uncover | `cover`, `reveal` | Cardinal directions plus `up-left`, `up-right`, `down-left`, `down-right`. `uncover` is an alias for `reveal`. |
| Reveal | `reveal-smooth` | Left/right direction and `smooth` or `through-black` |
| Split | `split` | `horizontal-in`, `horizontal-out`, `vertical-in`, `vertical-out` |
| Blinds, Checkerboard, Random Bars, Comb | `blinds`, `checkerboard`, `random-bars`, `comb` | `horizontal` or `vertical` |
| Shape | `circle`, `diamond`, `plus`, `zoom` | Use the first three values for the same-named options. Use `zoom` with `in` or `out` for Shape In or Out. |
| Dissolve | `dissolve` | Default |
| Strips | `strips` | Diagonal directions |
| Clock | `wheel`, `wheel-reverse`, `wedge` | Clockwise, Anticlockwise, and Wedge, respectively. Wheels also accept `1-spoke`, `2-spokes`, `3-spokes`, `4-spokes`, or `8-spokes`. |
| Random, Flash, Honeycomb | `random`, `flash`, `honeycomb` | Default |
| Zoom | `warp`, `newsflash` | Use `warp` for In or Out and `newsflash` for Zoom and Rotate. |
| Vortex, Pan | `vortex`, `pan` | Cardinal directions |
| Switch, Flip, Gallery, Conveyor, Ferris Wheel | `switch`, `flip`, `gallery`, `conveyor`, `ferris-wheel` | Left/right direction |
| Ripple | `ripple` | `center` or diagonal directions |
| Cube, Box, Rotate, Orbit | `prism` | Cardinal direction and, respectively, `smooth`, `inverted`, `content`, `content-inverted` |
| Doors, Window | `doors`, `window` | `horizontal` or `vertical` |
| Glitter | `glitter` | Cardinal direction and `diamond` or `hexagon` |
| Fly Through | `fly-through` | `in`, `out`, `in-bounce`, `out-bounce` |
| Shred | `shred` | `strips-in`, `strips-out`, `rectangle-in`, `rectangle-out` |
| Fall Over, Drape, Wind, Peel Off, Airplane, Origami | `fall-over`, `drape`, `wind`, `peel-off`, `airplane`, `origami` | Left/right direction |
| Curtains, Prestige, Fracture, Crush | `curtains`, `prestige`, `fracture`, `crush` | Default |
| Page Curl | `page-curl` | Left/right direction and `single` or `double` |
| Morph | `morph` | `objects`, `words`, `characters` |

Morph matches named objects across consecutive slides. Put the same `morph-id` on each object, or on an explicit `<group>`. Use a name only once per slide. The ID is independent of HTML `id` and appears in PowerPoint’s Selection Pane with a `!!` prefix.

Objects with no match on the previous slide fade in during the Morph. PowerPoint can draw such an object above a matched shape that is moving or resizing, whatever their z-order. If a new object should stay hidden behind one, give it an entrance, such as `pptx-entrance-appear` with no delay: an object with an entrance stays hidden until the transition ends.

The Playground's **Motion** examples use Morph for interactive tabs and for a self-running film whose letterbox bars open and close between scenes. The Cookbook combines those patterns in a kiosk explorer of four public climate records, generated from JSON, and a 33-scene film timed by its narration. [Motion presets](guide/06-structure-and-presentation.md#motion-storytelling-patterns) · [Kiosk explorer](guide/10-cookbook.md#scenario-9-kiosk-explorer-for-public-climate-records) · [Self-running film](guide/10-cookbook.md#scenario-2-self-running-cinematic-film)

PowerPoint runs the original effects. Studio and Playground recreate these using CSS, SVG and Canvas. Advanced effects use simplified folds, particles, and lighting. Browser Morph moves named objects and shaped text clusters in SVG. Matched single shapes with solid paint interpolate their outlines, rotation, and color. Complex artwork crossfades in its moving frame. The incoming slide’s entrance objects retain their starting visibility during the transition. The editor thumbnails and file-based SVG, PNG, and PDF previews are still images.
