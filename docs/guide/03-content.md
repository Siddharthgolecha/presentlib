# 3. Content

This chapter covers the content primitives in presentlib: rich text, semantic HTML and widgets, lists, native paragraph controls, syntax-highlighted code, equations, images, vector graphics and icons, native shapes with connectors, Mermaid diagrams, embedded video and audio with sound cues, 3D models, and custom fonts. Wherever it can, presentlib compiles each element into a native, editable PowerPoint object rather than a picture.

- [What becomes what](#what-becomes-what)
- [Headings, text styles, and inline markup](#headings-text-styles-and-inline-markup)
- [Semantic HTML and widgets](#semantic-html-and-widgets)
- [Lists and nested levels](#lists-and-nested-levels)
- [Native paragraph controls](#native-paragraph-controls)
- [Code blocks and syntax highlighting](#code-blocks-and-syntax-highlighting)
- [Mathematical formulas](#mathematical-formulas)
- [Images, fitting modes, and cropping](#images-fitting-modes-and-cropping)
- [Vector graphics and icons](#vector-graphics-and-icons)
- [Native shapes and connectors](#native-shapes-and-connectors)
- [Mermaid diagrams](#mermaid-diagrams)
- [Before and after: Manual shapes vs. Mermaid diagrams](#before-and-after-manual-shapes-vs-mermaid-diagrams)
- [Embedded audio and video](#embedded-audio-and-video)
- [Custom fonts and font embedding](#custom-fonts-and-font-embedding)
- [Edge cases and important considerations](#edge-cases-and-important-considerations)
- [See also](#see-also)

The slides in this chapter come from two decks about the Apollo 11 landing: [`examples/guide/03-content/deck.html`](../../examples/guide/03-content/deck.html) and [`examples/guide/03-content/media/deck.html`](../../examples/guide/03-content/media/deck.html). The photographs and the film are NASA material. [`SOURCES.md`](../../examples/guide/03-content/SOURCES.md) lists every image, clip and fact with its source, licence and retrieval date. Check and build both decks from the repository root:

```bash
presentlib lint examples/guide/03-content/deck.html --strict --accessibility --typography
presentlib build examples/guide/03-content/deck.html --strict -o apollo11-content.pptx
presentlib build examples/guide/03-content/media/deck.html --strict -o apollo11-media.pptx
```

## What becomes what

```mermaid
flowchart TD
  subgraph HTML[HTML Source Elements]
    T[Text: h1-h6, p, span, ul, ol, dl]
    W[Widgets: progress, meter]
    C[Code: codeblock, pre code]
    M[Math: math, m]
    I[Images and Vectors: img, svg, icon]
    S[Shapes and Flows: shape, connector, diagram]
    A[Media: audio, video]
  end

  subgraph Compiler[presentlib Compiler]
    Parser[HTML and CSS Parser] --> Layout[Box and Glyph Layout Engine]
  end

  subgraph PPTX[Native PowerPoint OpenXML]
    PT[Native Text Frames and Formatted Runs]
    PW[Grouped Track and Fill Shapes]
    PC[Syntax-Highlighted Code Shapes]
    PM[Native Equation Objects]
    PI[Native Picture Shapes and asvg Vector Blips]
    PS[Native Preset Shapes and Glued Connectors]
    PA[Embedded Media Objects with Poster Frames]
  end

  T --> Parser
  W --> Parser
  C --> Parser
  M --> Parser
  I --> Parser
  S --> Parser
  A --> Parser

  Layout --> PT
  Layout --> PW
  Layout --> PC
  Layout --> PM
  Layout --> PI
  Layout --> PS
  Layout --> PA
```

When presentlib builds a `.pptx` presentation, it maps each HTML element to an OpenXML construct:

| HTML Element | PowerPoint Representation | Editability |
|---|---|---|
| `<h1>`–`<h6>`, `<p>`, `<span>`, `<ul>`, `<ol>`, `<dl>`, `<blockquote>` | Native text frames, paragraphs, and formatted text runs | Fully editable text |
| `<progress>`, `<meter>` | A grouped track and fill (`p:grpSp`) | Editable shapes |
| `<codeblock>`, `<pre><code>` | Native shapes with syntax-highlighted text runs | Fully editable code and titles |
| `<math>`, `<m>` | Native PowerPoint equations (`m:oMath`) converted from LaTeX | Editable in PowerPoint's equation tools |
| `<img>`, `<image>` | Native picture shapes with crop and clip geometry | The crop stays adjustable in PowerPoint |
| `<svg>`, `<icon>` | Native SVG vector graphic (`asvg:svgBlip`) with PNG fallback | Vector in PowerPoint 2019 and Microsoft 365, raster in older versions |
| `<shape>` | Native preset shapes with text labels | Fully editable shapes and labels |
| `<connector>` | Native connector lines bound to shape connection sites | Glued lines that move with shapes |
| `<diagram>` | Native shapes and connectors laid out automatically | Fully editable nodes and labels |
| `<audio>`, `<video>` | Embedded media objects with poster frames | Playable media in PowerPoint |
| `<model3d>` | An embedded glTF 2.0 3D model with a PNG poster | Rotatable in PowerPoint versions with 3D model support |
| `@font-face` | Embedded font data (`ppt/fonts/*.fntdata`) | Embedded typeface across machines |

## Headings, text styles, and inline markup

### Problem
Slide typography needs a clear hierarchy, coloured accents, superscripts and subscripts, and links between slides, without dozens of separately placed text boxes.

### Minimal example

```html
<p>Three minutes later Duke cleared the crew to land: <b color="green">Go for landing</b>.</p>
```

### Full example

The first slide tells the story of the two landing alarms in a card of rich text, next to a photo card with Armstrong's words and a slide counter.

```html
<slide name="Landing calls">
  <h1>Two computer alarms did not stop the first Moon landing</h1>
  <row gap="18pt" flex="1">
    <col class="card" flex="1.25">
      <h3>Twelve minutes of powered descent</h3>
      <p>Powered descent began at <time>102:33</time> ground elapsed time. Eagle's descent engine burned Aerozine 50 against N<sub>2</sub>O<sub>4</sub> for <b>756.3 seconds</b>.<sup>1</sup></p>
      <p>At <time>102:38:22</time> the guidance computer raised program alarm <code>1202</code>, and <code>1201</code> followed at <time>102:42:18</time>.</p>
      <p>Guidance officer <b>Steve Bales</b>, 26, judged the data overflow <i>safe to ignore</i>. CAPCOM Charlie Duke radioed <mark>"We're Go on that alarm."</mark></p>
      <p>Three minutes later Duke cleared the crew to land: <b color="green">Go for landing</b>.</p>
      <p>Armstrong flew the last stretch by hand, past a field of boulders, and set Eagle down about four miles beyond the planned point.</p>
      <p>The flight plan set a <s>four-hour rest period</s> before the moonwalk. The crew asked to <u>start as soon as possible</u>.</p>
      <p class="note">Trace the whole flight on the <a href="#Mission profile">mission profile</a> slide, or read the <a href="https://www.nasa.gov/missions/apollo/apollo-11/apollo-11-mission-overview/">NASA mission overview</a>.</p>
    </col>
    <col class="card" flex="1">
      <img class="window" src="assets/tranquility-base-window.jpg" fit="cover" flex="1" alt="The flat, rock-strewn lunar surface under a black sky, seen from Eagle's right-hand window after landing." />
      <p text-style="lead"><q>Houston, Tranquility Base here. The Eagle has landed.</q></p>
      <p text-style="small">Neil Armstrong at 102:45:58. Buzz Aldrin had called contact light 18 seconds earlier, at 20:17:40 UTC on 20 July 1969.</p>
      <p text-style="caption"><sup>1</sup> Times and burn lengths: NASA Apollo 11 Mission Overview and the Apollo Lunar Surface Journal. Photo: NASA/JSC, AS11-37-5458.</p>
      <p class="note">Slide <slide-number /> of <slide-count /></p>
    </col>
  </row>
</slide>
```

### How it works
- **Inline markup:** `<b>`, `<strong>`, `<i>`, `<em>`, `<u>`, `<s>`, `<del>`, `<code>`, `<mark>`, `<sup>`, `<sub>`, `<small>`, `<kbd>`, `<samp>`, `<var>`, `<ins>`, `<abbr>`, `<cite>`, `<q>`, `<time>`, `<wbr>`, and `<a>` nest inside any text element. Each becomes a formatted run in the same paragraph, so N<sub>2</sub>O<sub>4</sub> stays one editable line. `<q>` adds typographic quotation marks.
- **Color runs:** Add `color="token"` or `style="color: #hex"` to any inline element to colour that run without breaking the paragraph. `<b color="green">` uses the theme's `green`.
- **Text styles:** The `text-style` attribute (or `variant`) applies built-in typography presets: `display` (44pt bold), `title` (34pt bold), `h1` (28pt bold), `h2` (20pt semibold), `h3` (16pt semibold), `subtitle` (18pt muted), `lead` (16pt), `body` (14pt), `small` (12pt muted), `caption` (10.5pt muted), `label` (11pt semibold muted), `stat` (40pt bold), and `stat_label` (13pt muted). An unknown name prints an advisory and keeps the inherited typography.
- **Hyperlinks:** `href` values starting with `#` target slides by name (`#Mission profile`) or 1-based index (`#slide-8`). Other URLs create external hyperlinks.
- **Slide counters:** `<slide-number />` becomes PowerPoint's slide-number field, so it renumbers when slides move. `<slide-count />` writes the total as text when the deck builds.
- **Fitting and wrapping:** By default, text wraps at the boundary of its container. Add `wrap="false"` to prevent line breaks, or `autofit` to shrink the font until the text fits its box.

![Slide 1 of the content deck: a card of rich text about the 1202 and 1201 alarms beside the photo of Tranquility Base from Eagle's window](../images/guide/03-content/rich-text.png)
*Slide preview rendered by presentlib. The left card mixes bold, italic, strikethrough, underline, inline code, subscripts, a superscript note, a highlighted quote, a green run and two links. The photo card adds Armstrong's words as a lead quote and a slide counter.*

## Semantic HTML and widgets

### Problem
Quotations, glossaries and progress figures carry structure: who said it and when, what a term means, how far along something is. Rebuilt by hand from text boxes and rectangles, that structure is hard to keep consistent from slide to slide.

### Minimal example

```html
<progress value="6" max="7" height="14pt"></progress>
```

### Full example

```html
<slide name="Landing record">
  <h1>Apollo 11 began a run of six landings in seven tries</h1>
  <row gap="18pt" flex="1">
    <col flex="1" gap="16pt">
      <blockquote cite="https://www.nasa.gov/history/july-20-1969-one-giant-leap-for-mankind/">
        <p text-style="lead">That's one small step for <ins>a</ins> man, one giant leap for mankind.</p>
        <p class="note"><cite>Neil Armstrong</cite>, <time>21 July 1969, 02:56 UTC</time>. <small>NASA's transcript adds the "a" that listeners did not hear.</small></p>
      </blockquote>
      <dl>
        <dt><abbr title="Capsule communicator">CAPCOM</abbr></dt>
        <dd>The one voice the crew heard from Houston. Charlie Duke held the post during the landing.</dd>
        <dt><abbr title="Extravehicular activity">EVA</abbr></dt>
        <dd>Time spent outside the spacecraft. Apollo 11's lasted more than two and a half hours.</dd>
        <dt><abbr title="Lunar Receiving Laboratory">LRL</abbr></dt>
        <dd>The Houston building where the crew finished quarantine and scientists opened the first samples.</dd>
      </dl>
    </col>
    <col flex="1" gap="16pt">
      <figure class="card">
        <h3>Landing attempts</h3>
        <progress value="6" max="7" height="14pt"></progress>
        <figcaption>Six of seven crewed landing attempts reached the surface: Apollo 11, 12, 14, 15, 16 and 17. Apollo 13 turned back.</figcaption>
      </figure>
      <figure class="card">
        <h3>Time on the surface</h3>
        <meter value="21.6" min="0" max="195.3" height="14pt"></meter>
        <figcaption>Armstrong and Aldrin spent 21 h 36 min on the Moon, 11% of the 195-hour flight.</figcaption>
      </figure>
      <a href="#Descent decisions" title="Open the descent decision flow">
        <col class="card">
          <h3>How Houston cleared the 1202 alarm</h3>
          <p class="note">In Slide Show, click this card, or press <kbd>Tab</kbd> and then <kbd>Enter</kbd>, to open the decision flow.</p>
        </col>
      </a>
    </col>
  </row>
  <p class="credit">Quote: NASA, "July 20, 1969: One Giant Leap for Mankind". Durations: NASA Apollo 11 Mission Overview.</p>
</slide>
```

```css
progress {
  accent-color: primary;
  background: border;
  border-radius: 3pt;
}

meter {
  background: border;
  border-radius: 3pt;
}
```

### How it works
- **Quotations:** `<blockquote>` draws a theme-coloured rule down its left edge and sets its text in italics by default. Inside it, `<cite>` is italic, `<ins>` underlines inserted text, and `<small>` sets a run at about 85% of the surrounding size.
- **Definition lists:** `<dl>` holds `<dt>` terms (14pt semibold) and `<dd>` definitions (13.5pt muted). Each is its own editable text box.
- **Abbreviations:** `<abbr>` underlines its text, and its `title` becomes a hover tooltip on that run in PowerPoint and a `<title>` in the SVG preview. A projected or printed slide shows no tooltip, so spell the term out nearby, as each definition on this slide does.
- **Figures:** `<figure>` is a container, and `<figcaption>` uses the 11pt muted caption style.
- **Progress bars and meters:** `<progress value max>` and `<meter value min max>` compile to a grouped track and fill. On a progress bar, `accent-color` colours the fill. On both, `background` and `border-radius` style the track. A meter picks a green, orange or red fill from `low`, `high`, and `optimum`.
- **Linked cards:** An `<a href title>` around a container puts the hyperlink and its tooltip on every shape inside, so a click anywhere on the card follows it. In Slide Show, Tab moves between links and Enter follows one.
- **Disclosure blocks:** A slide has no click-to-expand, so choose the state when you build. `<details static>` shows only its first `<summary>`, and `<details static open>` shows the summary and the body. A `<details>` without `static` renders expanded with an advisory.

  ```html
  <details static open>
    <summary>Landing site</summary>
    <p>Sea of Tranquility, 0.67° N 23.47° E</p>
  </details>
  ```

- **Other widgets:** `<fieldset>`, `<legend>`, `<label>` and `<input type="checkbox">` also compile to native shapes. Each checkbox and its label get a line of their own, and the `<legend>` sits on the group's top border, above the first item, in the PPTX and in the previews. The test fixture [`v060_features.html`](../../crates/presentlib-cli/tests/fixtures/features/v060_features.html) puts every widget on one slide.

![Slide 2 of the content deck: Armstrong's first words in a block quote above three defined abbreviations, beside a progress bar, a meter and a linked card](../images/guide/03-content/semantic-html-and-widgets.png)
*Slide preview rendered by presentlib. A block quote, a description list of CAPCOM, EVA and LRL, a progress bar at six of seven landing attempts, a meter at the 11% of the flight spent on the surface, and a card that links to the descent decision slide.*

## Lists and nested levels

### Problem
Outlines, procedures, and agenda items need precise bullet styling, custom numbering, and clean indentation across nested levels.

### Minimal example

Simplified from slide 3:

```html
<ol item-gap="5pt">
  <li>They set out three experiments
    <ol type="a">
      <li>A foil sheet that traps particles of the solar wind</li>
      <li>A seismometer to record moonquakes</li>
      <li>A laser reflector aimed back at Earth</li>
    </ol>
  </li>
</ol>
```

### Full example

```html
<slide name="Moonwalk">
  <h1>Three experiments fit into a 2.5-hour moonwalk</h1>
  <row gap="18pt" flex="1">
    <col class="card" flex="1">
      <h3>Order of work outside Eagle</h3>
      <ol item-gap="5pt">
        <li>Armstrong steps down at 02:56 UTC and scoops a contingency sample</li>
        <li>Aldrin follows him down the ladder about 20 minutes later</li>
        <li>They set out three experiments
          <ol type="a">
            <li>A foil sheet that traps particles of the solar wind</li>
            <li>A seismometer to record moonquakes</li>
            <li>A laser reflector aimed back at Earth</li>
          </ol>
        </li>
        <li>Both collect rock and soil, describing each sample to Houston</li>
        <li>Aldrin climbs back in first, after 1 h 33 min on the surface; Armstrong follows</li>
      </ol>
    </col>
    <col class="card" flex="1">
      <h3>Left at Tranquility Base</h3>
      <ul item-gap="5pt">
        <li>Tributes
          <ul marker="dash">
            <li>A plaque signed by President Nixon and the three astronauts</li>
            <li>Medallions for the three Apollo 1 astronauts and two cosmonauts</li>
            <li>A silicon disc of goodwill messages from 73 countries</li>
          </ul>
        </li>
        <li>Hardware
          <ul marker="dash">
            <li>The flag and Eagle's descent stage</li>
            <li>The seismometer and the laser reflector</li>
          </ul>
        </li>
      </ul>
    </col>
  </row>
  <row gap="18pt">
    <col class="stat" flex="1">
      <p text-style="stat">2.5 h</p>
      <p text-style="stat_label">outside Eagle, ending at 111:39</p>
    </col>
    <col class="stat" flex="1">
      <p text-style="stat">21 h 36 min</p>
      <p text-style="stat_label">on the lunar surface</p>
    </col>
    <col class="stat" flex="1">
      <p text-style="stat">300 ft</p>
      <p text-style="stat_label">farthest walk from Eagle</p>
    </col>
  </row>
  <p class="credit">Source: NASA Apollo 11 Mission Overview.</p>
</slide>
```

```css
.stat {
  background: surface;
  border: 1pt solid border;
  border-radius: 8pt;
  padding: 12pt 16pt;
  gap: 2pt;
}
```

### How it works
- **List tags:** `<ul>`, `<ol>`, and `<bullets>` contain `<li>` elements, and definition lists use `<dl>` with `<dt>` and `<dd>`. Each item is a native paragraph with a PowerPoint bullet or number, so pressing Return in PowerPoint continues the list. `<ol>` supports `start`, `type` (`1`, `a`, `A`, `i`, `I`), and `reversed`, and `<li>` supports `value`.
- **Markers:** The `marker` attribute accepts `bullet` (default for `<ul>`), `number` (default for `<ol>`), `dash`, or `none`, or CSS `list-style-type` / `list-style`.
- **Spacing:** `item-gap` (or `gap`) controls vertical spacing between list items, and `indent` sets how far each level steps in (default `16pt`).
- **Nesting:** Placing a `<ul>` or `<ol>` inside an `<li>` makes it the next outline level, and each level keeps its own marker. Step 3 holds an `<ol type="a">`, so the experiments are lettered inside a numbered list, and the inner lists of the right-hand card set `marker="dash"`. `start` and `type` work on a nested list too. Set `item-gap`, `indent` and `bullet-char` on the nested list to customise its spacing, indentation and bullet character.
- **Previews:** The PNG and SVG previews draw each level's marker and numbering type, including `a.`, `A.`, `i.` and `I.`, as the PPTX does.
- **Stat tiles:** `text-style="stat"` and `text-style="stat_label"` give the three figures under the lists one size and weight.

![Slide 3 of the content deck: a numbered list of the moonwalk's tasks with three lettered experiments, and a two-level list of what the crew left behind with dashes on the inner level, above three stat tiles](../images/guide/03-content/lists.png)
*Slide preview rendered by presentlib. A five-step numbered list with the three experiments lettered a to c under step 3, a bulleted list of tributes and hardware with dashed inner items, and stat tiles for 2.5 hours outside, 21 h 36 min on the surface and the 300 ft farthest walk.*

## Native paragraph controls

### Problem
Glossaries with hanging bullets, logs in aligned columns, sideways labels and right-to-left text need PowerPoint's own paragraph settings. Spaces and extra text boxes drift out of line as soon as someone edits the text in PowerPoint.

### Minimal example

```html
<p class="note" text-writing="vertical-270" width="20pt" height="86pt" text-align="center">The plaque</p>
```

### Full example

```html
<slide name="Paragraph controls">
  <h1>Eight calls in under eight minutes brought Eagle down</h1>
  <row gap="18pt">
    <col class="card" flex="1">
      <h3>Who spoke on the flight loop</h3>
      <ul bullet-char="▸" paragraph-margin="18pt" hanging-indent="14pt" item-gap="6pt">
        <li><b>FLIGHT</b>, Gene Kranz, polls every console before each step</li>
        <li><b>CAPCOM</b>, Charlie Duke, is the only voice the crew hears</li>
        <li><b>GUIDANCE</b>, Steve Bales, owns the onboard computers</li>
        <li><b>FIDO</b> plans and adjusts the flight path</li>
        <li><b>RETRO</b> keeps the abort and return plans ready</li>
      </ul>
    </col>
    <col class="card" flex="1.1">
      <h3>Alarms and calls, in ground elapsed time</h3>
      <row gap="20pt">
        <p class="log" flex="1" tab-stops="78pt:left"><b>102:38:22</b>&#9;1202 alarm<br /><b>102:38:53</b>&#9;Go on that alarm<br /><b>102:41:35</b>&#9;P64 approach<br /><b>102:42:08</b>&#9;Go for landing</p>
        <p class="log" flex="1" tab-stops="78pt:left"><b>102:42:18</b>&#9;1201 alarm<br /><b>102:42:25</b>&#9;Same type, Go<br /><b>102:45:40</b>&#9;Contact light<br /><b>102:45:58</b>&#9;Eagle has landed</p>
      </row>
      <p class="note" first-line-indent="18pt">Ground elapsed time counts hours, minutes and seconds from liftoff at 13:32 UTC on 16 July. Touchdown came 102 hours, 45 minutes and 40 seconds into the flight.</p>
    </col>
  </row>
  <row class="card" gap="20pt" align="center" flex="1">
    <p class="note" text-writing="vertical-270" width="20pt" height="86pt" text-align="center">The plaque</p>
    <p class="plaque" flex="1">Here men from the planet Earth<br />first set foot upon the Moon<br />July 1969, A.D.<br />We came in peace for all mankind</p>
    <p class="plaque" flex="1" dir="rtl" lang="ar">هنا وطئت أقدام رجال من كوكب الأرض<br />سطح القمر لأول مرة<br />يوليو 1969 م<br />جئنا بسلام من أجل البشرية جمعاء</p>
  </row>
</slide>
```

```css
.log {
  font-size: 14pt;
}

.plaque {
  font-size: 17pt;
  text-align: center;
}

.plaque[lang="ar"] {
  font-family: Arial;
}
```

### How it works
- **Bullet characters:** `bullet-char="▸"` replaces the bullet with any single character. `bullet-char="none"` removes it.
- **Indents:** `paragraph-margin` sets the paragraph's left margin, and `hanging-indent` pulls the first line, with its bullet, back out by that amount, so wrapped lines align under the text rather than the bullet. `first-line-indent` indents only the first line, as in the note under the log. On a paragraph, CSS `text-indent: 18pt` does the same from a stylesheet and is inherited. It does not apply to list items. See [`text-indent`](../css-reference.md#typography).
- **Tab stops:** `tab-stops="78pt:left"` writes native tab stops. Each entry is a position and `left`, `right`, `center`, or `decimal`, separated by commas. A literal tab or `&#9;` in the text advances to the next stop, as between each time and its call in the log, which is two such paragraphs side by side. The SVG and PNG previews place text at left, center, right and decimal stops. Layout uses those stops to measure the line, and lint warns when the final field extends beyond the box. Static previews keep each tabbed line together, while PowerPoint may wrap a line that exceeds its box.
- **Vertical text:** `text-writing="vertical-270"` turns the text to read from bottom to top, `vertical` from top to bottom, and `stacked` stacks the letters. Give the box the `width` and `height` of the turned text.
- **Right-to-left text:** `dir="rtl"` marks each paragraph as right-to-left (`<a:pPr rtl="1">`), and `lang="ar"` tags its runs as Arabic for PowerPoint's proofing tools. The theme's Helvetica Neue has no Arabic letters, so `.plaque[lang="ar"]` sets Arial, which has them on Windows and macOS. Without it, PowerPoint and the previews each fall back to a font of their own, so the Arabic looks different in each.
- **Columns:** `text-columns` and `text-column-gap` flow a text box into native columns. See [Native PowerPoint authoring controls](../html-reference.md#native-powerpoint-authoring-controls).
- **Text warp:** CSS `text-warp: arch-up` or `arch-down` bends the text along a PowerPoint WordArt arch, and the text stays editable. `text-warp-adjustment: adj=42%` sets the preset's named guide. PowerPoint draws the warp; the SVG and PNG previews show the text flat, and lint prints an advisory saying so, so check it in PowerPoint.

  ```css
  .badge-title { text-warp: arch-up; width: 300pt; height: 70pt; font-size: 26pt; text-align: center; }
  ```
- **Checking:** `presentlib inspect --native deck.html` counts each authored control and lists those that the static preview only approximates, such as `tab-stops`.

![Slide 4 of the content deck: a glossary of flight-loop roles, a two-column log of the descent calls with each call tabbed to the same stop, and the Apollo 11 plaque in English and Arabic](../images/guide/03-content/paragraph-controls.png)
*Slide preview rendered by presentlib. The glossary uses ▸ bullets with hanging indents. In the log of the eight alarms and calls, a tab takes each call to a stop 78pt from the left, so the calls line up after their times. The plaque text appears in English and in right-to-left Arabic beside a label set vertically.*

## Code blocks and syntax highlighting

### Problem
Displaying source code in technical presentations usually requires pasting formatted HTML or static screenshots that cannot be edited or adjusted later.

### Minimal example

Simplified from slide 5:

```html
<codeblock lang="python" line-numbers highlight="2">
  def escape_velocity(gm: float, radius: float) -> float:
      return sqrt(2 * gm / radius)
</codeblock>
```

### Full example

```html
<codeblock flex="1.2" lang="python" title="escape_velocity.py" line-numbers highlight="9-11">
  from math import sqrt

  # GM in km^3/s^2 (JPL DE440) and mean radius in km
  BODIES = {
      "Earth": (398_600.4355, 6_371.0),
      "Moon": (4_902.8001, 1_737.4),
  }

  def escape_velocity(gm: float, radius: float) -> float:
      """Speed that coasts free of the body, in km/s."""
      return sqrt(2 * gm / radius)

  def orbital_velocity(gm: float, radius: float) -> float:
      """Circular orbit speed at the surface, in km/s."""
      return sqrt(gm / radius)

  for name, (gm, radius) in BODIES.items():
      esc = escape_velocity(gm, radius)
      orb = orbital_velocity(gm, radius)
      print(f"{name}: escape {esc:.2f}, orbit {orb:.2f}")
  # Earth: escape 11.19, orbit 7.91
  # Moon: escape 2.38, orbit 1.68
</codeblock>
```

### How it works
- **Tokenizer:** presentlib includes a zero-dependency built-in syntax highlighter supporting `rust`, `python`, `javascript`, `typescript`, `html`, `css`, `json`, `bash`, `sql`, `yaml`, `toml`, `go`, `c`, `cpp`, and `java`.
- **Alternative tag:** `<pre><code class="language-python">...</code></pre>` is an alias for `<codeblock lang="python">`.
- **Title header:** Adding `title="escape_velocity.py"` renders a title bar above the code.
- **Line numbers:** Add `line-numbers` (or `line-numbers="true"`) to show right-aligned line numbers.
- **Line highlighting:** `highlight="9-11"` (or comma-separated `highlight="1,3-5"`) tints the background behind those lines.
- **Theme control:** `theme="light"` or `theme="dark"` overrides the deck theme's code colours.
- **Raw text parsing:** Code blocks are parsed as raw text. Characters such as `<`, `>`, and `&` do not require entity escaping, so `->` is written as is. The indentation shared with the surrounding HTML is stripped, and relative indentation is kept.

## Mathematical formulas

### Problem
Mathematical formulas need to render crisply at any presentation scale with standard LaTeX syntax.

### Minimal example

```html
<math size="22">v_{\mathrm{esc}} = \sqrt{\frac{2GM}{r}}</math>
```

### Full example

```html
<col class="card" flex="1" gap="10pt">
  <h3>Escape speed from an energy balance</h3>
  <p>A spacecraft coasts free when its kinetic energy matches the energy binding it to the body, <m>\tfrac{1}{2}v^2 = GM/r</m>. Solving for <m>v</m>:</p>
  <math size="22">v_{\mathrm{esc}} = \sqrt{\frac{2GM}{r}}</math>
  <p>For Earth, <m>\sqrt{2 \times 398600 / 6371} \approx 11.19\,\mathrm{km/s}</m>. A circular orbit at the same radius needs <m>1/\sqrt{2}</m> of that, 7.91 km/s.</p>
  <p>Reaching that speed costs propellant. The rocket equation ties the change in speed to the ratio of full to empty mass:</p>
  <math size="22">\Delta v = I_{\mathrm{sp}} g_0 \ln \frac{m_0}{m_f}</math>
  <p class="credit">GM values: JPL Solar System Dynamics, ephemeris DE440.</p>
</col>
```

### How it works
- **Display math:** `<math>` centers a standalone equation by default. Set `text-align` in CSS or on the element to align it to the left or right. `size="22"` sets its font size.
- **Inline math:** `<m>` renders an expression inside running text, such as the energy balance in the first paragraph.
- **Native equations:** Both become PowerPoint equation objects (`m:oMath`), not pictures, so they can be edited in PowerPoint.
- **Raw text parsing:** Mathematical content is parsed as raw text, so backslashes (such as `\frac` or `\sqrt`) do not require double escaping.
- **Upright text:** `\mathrm{...}` sets its contents upright, for labels such as `esc` and `sp` and for units, as in `11.19\,\mathrm{km/s}`, where `\,` is a thin space. Scripts and spacing work inside it, so `\mathrm{km\,s^{-1}}` gives km s⁻¹.

Use `\text{...}` for prose inside an equation. It follows the surrounding typeface, while PowerPoint uses Cambria Math for the mathematical symbols. Operators and commas have automatic spacing. A comma immediately followed by a three-digit group joins the number, so `f(1,000)` has one argument. For two arguments, write `f(1, 000)`. Use `\,`, `\:` (or `\>`), `\;` and `\quad` to add thin, medium, thick and em spaces. Negative space (`\!`) is ignored. `lint --typography` reports inline formulas that would split across lines.

![Slide 5 of the content deck: a Python file that computes escape and orbital speeds beside the escape-speed formula and the rocket equation](../images/guide/03-content/code-and-math.png)
*Slide preview rendered by presentlib. A 22-line Python file with lines 9 to 11 highlighted prints the escape and orbital speeds of Earth and the Moon. The card beside it derives the escape-speed formula, works the Earth case and gives the rocket equation.*

### Display equations in a template text slot

Use one outer paragraph to bind the slot. Inside it, alternate prose with `<math>`.
Each equation occupies a separate PowerPoint paragraph and inherits the slot’s
font size. Set `size="18"` on an equation to override it. Keep all rows of a
derivation in one `aligned` block. Write alignment tabs as `&amp;` in HTML.

```html
<p placeholder="idx:1">
  <p>Sum the first n terms.</p>
  <math>\sum_{i=1}^n i</math>
  <p>Grow the set one step at a time.</p>
  <math margin-top="8pt" margin-bottom="8pt">
    \begin{aligned}
      A_0     &amp;= \varnothing \\
      A_{k+1} &amp;= A_k \cup \{s:\exists a\} \\
              &amp;\quad\cup B_k
    \end{aligned}
  </math>
  <p>Choose the sign.</p>
  <math>f(x)=\begin{cases}1 &amp; x&gt;0 \\ 0 &amp; x\le 0\end{cases}</math>
  <p>Check the result.</p>
</p>
```

Put the alignment tab just before each equals sign. PowerPoint lines up the
ends of the left cells and the starts of the right cells. Start a continuation
row with `&amp;` and add `\quad` for a one-em indent. A row without a tab
ends at the alignment point. Each additional pair of columns takes two more
tabs, one between pairs and one at the next alignment point.

Display paragraphs default to zero space above and below. Start with 0.4 em
on each side (8 pt at 20 pt). Set `margin-top` and `margin-bottom` as attributes
or in CSS. The extra space counts toward the slot height.

Use `<m>` for a short expression such as `x^2` in a sentence. PowerPoint
can draw a formula alone between line breaks at display height while keeping
the prose line spacing. Run `presentlib lint deck.html --typography` to find
fractions, stacked limits and multi-row expressions that may touch the line above.

These PowerPoint for Mac exports use the same 20 pt text slot with single line height.
In the first slide, the upper limit touches “Sum”. In the second, each equation
has its own paragraph with 100% spacing. The two equals signs line up, and
the continuation starts one em inside the right column.

![Inline equations between breaks in PowerPoint](images/slot-inline.png)

![Display equations in separate paragraphs in PowerPoint](images/slot-display.png)

## Images, fitting modes, and cropping

### Problem
Slide layouts often require images to fill specific dimensions, crop out unnecessary margins, or display as circular portraits without preprocessing image files in external graphic software.

### Minimal example

```html
<img class="frame" src="assets/apollo11-liftoff.jpg" fit="cover" alt="The Saturn V rocket rising beside its orange launch tower against a blue sky, flame and smoke at its base." />
```

### Full example

```html
<row gap="16pt" flex="1">
  <col class="card" flex="1">
    <img class="frame" src="assets/apollo11-liftoff.jpg" fit="cover" alt="The Saturn V rocket rising beside its orange launch tower against a blue sky, flame and smoke at its base." />
    <p><code>fit="cover"</code> fills the frame and trims the wide photo to the rocket.</p>
    <p class="credit">Liftoff, 16 July 1969.<br />NASA/KSC, KSC-69P-446</p>
  </col>
  <col class="card" flex="1">
    <img class="frame" src="assets/eagle-lunar-orbit.png" fit="contain" alt="The lunar module Eagle with its four landing legs extended, cut out from a photo taken in lunar orbit." />
    <p><code>fit="contain"</code> keeps the whole lander and leaves the spare space empty.</p>
    <p class="credit">Eagle in lunar orbit, 20 July 1969.<br />NASA/JSC, AS11-44-6581</p>
  </col>
  <col class="card" flex="1">
    <img class="frame" src="assets/aldrin-easep.jpg" style="object-fit: cover; object-position: 78% 50%" alt="The lunar module Eagle standing on the grey lunar surface, with the American flag and the seismometer nearby." />
    <p><code>object-position: 78% 50%</code> moves the crop from Aldrin to Eagle.</p>
    <p class="credit">Aldrin beside the experiments.<br />NASA/JSC, AS11-40-5948</p>
  </col>
  <col class="card" flex="1" align="center">
    <img class="bootprint" src="assets/aldrin-bootprint.jpg" fit="cover" crop="6%, 6%, 6%, 6%" width="200pt" height="200pt" alt="A sharp bootprint pressed into fine grey lunar soil, clipped to a circle." />
    <p><code>crop</code> trims 6% per edge. <code>circle(50%)</code> clips it round.</p>
    <p class="credit">Aldrin's bootprint, a soil test.<br />NASA/JSC, AS11-40-5878</p>
  </col>
</row>
```

```css
.frame {
  height: 250pt;
}

.bootprint {
  clip-path: circle(50%);
}
```

### How it works
- **Source resolution:** `src` resolves relative to the deck file location. Supported formats include PNG, JPEG, WebP, and SVG.
- **Fitting modes:**
  - `fit="contain"` (default): Scales the image to fit entirely within the box while preserving aspect ratio.
  - `fit="cover"`: Scales the image to fill the entire box, clipping overflowing edges.
  - `fit="stretch"`: Stretches the image directly to the box width and height.
- **Focal point:** CSS `object-fit` and `object-position`, in `style` or a stylesheet, choose which part of a covered photo stays in the frame. `78% 50%` keeps the right of the moonwalk photo, where Eagle stands. Edge offsets also work: `object-position: right 12pt bottom 8pt` puts the photo's right edge 12 pt from the frame's right edge and its bottom edge 8 pt from the bottom. The result is a native crop that stays adjustable in PowerPoint.
- **Cropping:** `crop="top, right, bottom, left"` accepts percentage or fractional values (for example `crop="6%, 6%, 6%, 6%"`) to slice inwards from image edges before applying layout fitting.
- **Border radius:** CSS `border-radius` on `<img>` clips the picture shape itself. A radius of at least half the shorter side, such as `999pt`, rounds the ends fully.
- **Clip paths:** CSS `clip-path` cuts a picture to an outline, inside any crop, and PowerPoint keeps it as an editable picture mask. `circle(50%)` clips the bootprint to a circle. `circle()` and `ellipse()` need explicit radii and take an optional centre, as in `ellipse(45% 40% at 60% 50%)`. `polygon(...)` takes percentage or length points. Only pictures can be clipped. See [`clip-path`](../css-reference.md#visual).
- **Responsive sources:** `<picture>` picks the first `<source>` whose `media` query matches the slide's width, height or orientation, then the best local `srcset` candidate. Its `<img>` is the fallback and carries `alt`, `fit` and `crop`; give the size to `<picture>`. Builds select for 1× by default. `presentlib build --image-density 2` picks the `2x` (or wide enough `w`) candidates for the `.pptx` and previews, and `presentlib render --image-density 2` does the same for SVG previews. See [`<picture>` and `<source>`](../html-reference.md#picture-and-source).

  ```html
  <picture width="80pt" height="80pt">
    <source srcset="assets/earth-240.png 1x, assets/earth-480.png 2x" />
    <img src="assets/earth-240.png" alt="Earth seen from space" />
  </picture>
  ```
- **Alt text:** Give every informative picture an `alt` description, or mark it `decorative`. `presentlib lint --accessibility` reports pictures that have neither.

![Slide 6 of the content deck: four NASA photographs framed with cover, contain, object-position and a circular crop](../images/guide/03-content/images.png)
*Slide preview rendered by presentlib. The liftoff photo covers its frame, Eagle in lunar orbit is contained with space to spare, the moonwalk photo is moved from Aldrin to Eagle with `object-position`, and Aldrin's bootprint is cropped and clipped to a circle.*

## Vector graphics and icons

### Problem
Logos, icons, and custom vector diagrams must stay sharp when projected on high-resolution displays and when exported to PDF.

### Minimal example

```html
<icon name="rocket" color="primary" width="36pt" height="36pt" alt="Rocket" />
```

### Full example

Simplified from slide 7, which draws all 29 outline circles and four fact cards:

```html
<col class="card" gap="12pt">
  <svg width="828pt" height="44pt" viewBox="0 0 630 33" alt="To scale, a blue dot for Earth at the left, 29 faint Earth-sized circles in a row, and a tiny grey dot for the Moon at the far right.">
    <circle cx="16" cy="16.5" r="10" fill="#0F62FE" />
    <g fill="none" stroke="#C6C6C6" stroke-width="0.8">
      <circle cx="36" cy="16.5" r="9.6" /><circle cx="56" cy="16.5" r="9.6" /><circle cx="76" cy="16.5" r="9.6" />
      <!-- 26 more circles, 20 units apart, up to cx="596" -->
    </g>
    <circle cx="618.7" cy="16.5" r="2.7" fill="#8D8D8D" />
  </svg>
  <row justify="space-between">
    <p class="note">Earth, 12,756&nbsp;km across</p>
    <p class="note">384,400&nbsp;km apart on average, drawn to the same scale</p>
    <p class="note">Moon, 3,475&nbsp;km across</p>
  </row>
</col>
<grid columns="4" gap="16pt" flex="1">
  <col class="card" gap="10pt">
    <icon name="rocket" color="primary" width="36pt" height="36pt" alt="Rocket" />
    <p class="fact">9:32 a.m. EDT</p>
    <p class="note">Liftoff from Launch Pad 39A on 16 July 1969</p>
    <p class="note"><b>Saturn V AS-506:</b> 363 feet tall, 7.5 million pounds of thrust</p>
  </col>
</grid>
```

### How it works
- **Inline SVG:** `<svg>` elements are packaged into the presentation under `ppt/media/*.svg` and linked via `asvg:svgBlip`. Microsoft 365 and PowerPoint 2019 render the vector cleanly at any zoom level.
- **Scale drawings:** One `viewBox` unit here is about 638 km, so Earth's 12,756 km diameter is 20 units and the Moon sits 602.7 units from Earth's centre.
- **SVG colours:** Colours inside `<svg>` are SVG colours, not theme tokens. A name such as `teal` means CSS teal (`#008080`), so the slide writes the theme's hex values: `#0F62FE` for `primary` and `#8D8D8D` for `subtle`.
- **SVG raster fallback:** For older viewers that do not support SVG pictures, presentlib adds a PNG fallback drawn by a built-in rasterizer that supports paths, polylines, polygons, rectangles, circles, ellipses, and lines, with group styles and transforms.
- **Built-in icons:** `<icon>` provides about 80 built-in Lucide icons (such as `rocket`, `map-pin`, `clock`, `globe`, `check-circle`, `bar-chart-2`). Icons are exported as SVG pictures too. An unknown name renders nothing and prints an advisory, `Unknown name='rocket-ship' on <icon> (the icon will not render)`.
- **Icon styling:** Icons inherit the current text color by default or accept a theme token or hex `color`, `stroke-width` (default `2`), `width`, and `height`. Hyphens and underscores in icon names are interchangeable.

![Slide 7 of the content deck: Earth and the Moon to scale with 29 Earth-sized circles between them, above four fact cards with icons](../images/guide/03-content/vectors-and-icons.png)
*Slide preview rendered by presentlib. An inline SVG draws Earth as a blue dot, 29 outlined Earths and the Moon as a grey speck at their true average distance. Below, four cards with Lucide icons give the liftoff time, the touchdown time, the 21 h 36 min on the surface and the 953,054 miles flown.*

## Native shapes and connectors

### Problem
A process or mission diagram needs lines that stay attached to their boxes when someone moves a box in PowerPoint.

### Minimal example

From slide 8, one stage and the connector into it:

```html
<row id="landing" class="node" x="752pt" y="202pt">
  <shape kind="star" bg="orange" class="glyph" />
  <col><p class="node-title">Touchdown</p><p class="node-time">20 Jul, 20:17 UTC</p></col>
</row>

<connector from="#undock" to="#landing" label="powered descent" />
```

### Full example

```html
<slide name="Mission profile">
  <h1>Apollo 11 went from Pad 39A to the Pacific in eight days</h1>

  <row id="launch" class="node" x="48pt" y="100pt">
    <shape kind="up-arrow" bg="primary" class="glyph" />
    <col><p class="node-title">Launch</p><p class="node-time">16 Jul, 13:32 UTC</p></col>
  </row>
  <row id="tli" class="node" x="224pt" y="100pt">
    <shape kind="arrow" bg="primary" class="glyph" />
    <col><p class="node-title">Leave Earth orbit</p><p class="node-time">after 1.5 orbits</p></col>
  </row>
  <row id="coast-out" class="node" x="400pt" y="100pt">
    <shape kind="parallelogram" bg="subtle" class="glyph" />
    <col><p class="node-title">Coast to the Moon</p><p class="node-time">about three days</p></col>
  </row>
  <row id="loi" class="node" x="576pt" y="100pt">
    <shape kind="ellipse" bg="teal" class="glyph" />
    <col><p class="node-title">Enter lunar orbit</p><p class="node-time">SPS, 357.5 s</p></col>
  </row>
  <row id="undock" class="node" x="752pt" y="100pt">
    <shape kind="trapezoid" bg="navy" class="glyph" />
    <col><p class="node-title">Eagle undocks</p><p class="node-time">100:12 elapsed</p></col>
  </row>
  <row id="columbia" class="node" x="520pt" y="236pt">
    <shape kind="hexagon" bg="navy" class="glyph" />
    <col><p class="node-title">Columbia waits</p><p class="node-time">Collins in orbit</p></col>
  </row>
  <row id="landing" class="node" x="752pt" y="202pt">
    <shape kind="star" bg="orange" class="glyph" />
    <col><p class="node-title">Touchdown</p><p class="node-time">20 Jul, 20:17 UTC</p></col>
  </row>
  <row id="docking" class="node" x="752pt" y="304pt">
    <shape kind="plus" bg="green" class="glyph" />
    <col><p class="node-title">Lift off and dock</p><p class="node-time">128:03 elapsed</p></col>
  </row>
  <row id="tei" class="node" x="752pt" y="406pt">
    <shape kind="left-arrow" bg="primary" class="glyph" />
    <col><p class="node-title">Leave lunar orbit</p><p class="node-time">SPS, 2.5 min</p></col>
  </row>
  <row id="coast-home" class="node" x="576pt" y="406pt">
    <shape kind="parallelogram" bg="subtle" class="glyph" />
    <col><p class="node-title">Coast home</p><p class="node-time">one 11.2 s correction</p></col>
  </row>
  <row id="splashdown" class="node" x="400pt" y="406pt">
    <shape kind="down-arrow" bg="primary" class="glyph" />
    <col><p class="node-title">Splashdown</p><p class="node-time">24 Jul, 16:50 UTC</p></col>
  </row>
  <row id="quarantine" class="node" x="224pt" y="406pt">
    <shape kind="octagon" bg="red" class="glyph" />
    <col><p class="node-title">Quarantine</p><p class="node-time">21 days, to 10 Aug</p></col>
  </row>

  <col id="earth" class="body" x="78pt" y="250pt">
    <img class="planet" src="assets/earth-blue-marble.png" width="100pt" height="100pt" alt="Earth seen from Apollo 17, Africa and Antarctica under white cloud." />
    <p class="credit">Earth</p>
  </col>
  <col class="body" x="232pt" y="198pt" width="262pt">
    <p class="note">Until lunar orbit insertion, Apollo 11 flew a free-return path: it would have swung around the Moon and back to Earth without another burn.</p>
  </col>
  <col class="body" x="410pt" y="292pt">
    <img class="planet" src="assets/moon-full.png" width="84pt" height="84pt" alt="The full Moon, grey maria on a lighter surface." />
    <p class="credit">Moon</p>
  </col>

  <connector from="#earth" to="#launch" from-anchor="top" to-anchor="bottom" arrow-start="oval" />
  <connector from="#launch" to="#tli" />
  <connector from="#tli" to="#coast-out" />
  <connector from="#coast-out" to="#loi" />
  <connector from="#loi" to="#undock" />
  <connector from="#loi" to="#columbia" from-anchor="bottom" to-anchor="top" routing="curved" dashed />
  <connector from="#undock" to="#landing" label="powered descent" />
  <connector from="#landing" to="#docking" label="ascent, 124:22" />
  <connector from="#columbia" to="#docking" from-anchor="right" to-anchor="left" routing="elbow" dashed arrow-end="stealth" label="rendezvous" />
  <connector from="#docking" to="#tei" />
  <connector from="#tei" to="#coast-home" />
  <connector from="#coast-home" to="#splashdown" />
  <connector from="#splashdown" to="#quarantine" />

  <p class="credit" x="48pt" y="492pt" width="864pt">Arrows mark engine burns; dashed lines follow Columbia while Eagle is away. Times: NASA Apollo 11 Mission Overview. Earth: NASA/JSC, AS17-148-22727. Moon: NASA/GSFC.</p>
</slide>
```

```css
.node {
  position: absolute;
  width: 160pt;
  height: 58pt;
  background: white;
  border: 1pt solid border;
  border-radius: 6pt;
  padding: 8pt 10pt;
  gap: 9pt;
  align-items: center;
}

.glyph {
  width: 24pt;
  height: 24pt;
  flex-shrink: 0;
}

.node-title {
  font-size: 12.5pt;
  font-weight: bold;
}

.node-time {
  color: muted;
  font-size: 11pt;
}

.body {
  position: absolute;
  align-items: center;
  gap: 4pt;
}

.planet {
  border-radius: 999pt;
}
```

### How it works
- **Shape kinds:** The `kind` attribute (alias `shape`) supports `rect` (default), `rounded`, `ellipse`, `circle`, `chevron`, `pentagon`, `arrow`, `triangle`, `diamond`, `hexagon`, `octagon`, `trapezoid`, `parallelogram`, `star`, `plus`, `left-arrow`, `up-arrow`, `down-arrow`, `line`, `brace-left`, `brace-right`, `brace-up`, and `brace-down`. Each is a PowerPoint preset, so `star` is the five-point star and `arrow` points right. An unknown kind prints an advisory and draws a rectangle.
- **Shape styling:** Style shapes with `bg` (fill color or gradient), `color` (label color), `line` (border width and color), `radius`, `text-align`, and `valign`. Shape text supports full inline formatting. A shape with no children is a plain glyph, like the one in each stage here.
- **Attachment:** `<connector />` joins elements by ID (`from="#id" to="#id"`). Rectangles, rounded rectangles, ellipses, diamonds, text boxes, and container boxes have native connection sites, so the connector glues to them and follows when you move the shape in PowerPoint. The other presets have no unique site, and lint warns that the connector `cannot attach to a unique native shape site`. Each stage on this slide is a `row` container holding its glyph, so every connector attaches to a container.
- **Anchors:** `from-anchor` and `to-anchor` accept `top`, `right`, `bottom`, `left`, or `center`. Without them, presentlib picks the sides automatically.
- **Routing:** `routing` accepts `straight` (default), `curved`, or `elbow` (or `bent`). `curved` draws PowerPoint's curved connector, as on the dashed line from lunar orbit to Columbia. `elbow` draws PowerPoint's elbow connector, which leaves and enters through the anchor sides you set. A `bottom` to `left` elbow turns once, and a `right` to `left` elbow, like the rendezvous line, turns twice.
- **Group coordinates:** Explicit connector endpoints and `points` use the nearest group's origin. Outside a group they use the slide origin. Shape anchors resolve to the attached shapes.
- **Arrows and lines:** `arrow` accepts `end` (default), `start`, `both`, or `none`. `arrow-start` and `arrow-end` choose the head: `none`, `triangle`, `stealth`, `diamond`, `oval`, or `open`, sized with `arrow-end-width` or `arrow-end-length` (`small`, `medium`, `large`). `dashed` draws a dashed line, and `line-cap` and `line-join` set its ends and corners.
- **Labels:** `label="text"` places a white-filled text box at the midpoint between the connector's ends, so the label interrupts the line in PowerPoint and in the previews. On an elbow that turns once, that point is off the line, so label straight, curved or two-turn connectors.
- **Placement:** The stages use `position: absolute` with `x` and `y` measured from the slide's top-left corner, so the route can turn corners that a row or grid cannot.

![Slide 8 of the content deck: twelve mission stages from launch to quarantine joined by connectors, with Earth and Moon photos](../images/guide/03-content/shapes-and-connectors.png)
*Slide preview rendered by presentlib. Twelve stages, each with a preset glyph such as an up arrow, a trapezoid, a star, a plus or an octagon, are joined by glued connectors from the Earth photo through to quarantine. A curved dashed line runs to Columbia in lunar orbit, and a dashed elbow line with a stealth arrowhead marks the rendezvous.*

## Mermaid diagrams

### Problem
Hand-coding shapes and connectors for large flowcharts or sequence diagrams becomes tedious when nodes and branching logic change frequently.

### Minimal example

```html
<diagram flex="1" alt="Flowchart: USS Hornet on 24 July, by air to Johnston Island, by cargo plane to Ellington Air Force Base in Houston, then by car to the Lunar Receiving Laboratory on 25 July.">
  flowchart TD
    H([USS Hornet, 24 Jul]) -->|by air| J[Johnston Island]
    J -->|cargo plane| E[Ellington AFB, Houston]
    E -->|by car| L(Lunar Receiving Laboratory, 25 Jul)
</diagram>
```

### Full example

```html
<row gap="18pt" flex="1">
  <col class="card" flex="1">
    <diagram flex="1" alt="Flowchart. After Eagle undocks at 100:12, powered descent starts with P63 braking at 102:33. A 1202 alarm at 102:38:22 gets a Go, and P64 approach begins at 102:41:35. A 1201 alarm at 102:42:18 gets a Go, and Armstrong flies P66 to contact light at 102:45:40. A no-go at either alarm would have meant an abort to lunar orbit.">
      flowchart TD
        U([Eagle undocks, 100:12]) --> P63
        subgraph Descent[Powered descent, 756.3 s burn]
          P63[P63 braking, 102:33] --> A1{1202 alarm, 102:38:22}
          A1 -->|Go| P64[P64 approach, 102:41:35]
          P64 --> A2{1201 alarm, 102:42:18}
          A2 -->|Go| P66[P66 landing, Armstrong flying]
          A1 & A2 -.->|No go| Abort[Abort to lunar orbit]
        end
        P66 --> T([Contact light, 102:45:40])
        classDef burn fill:navy,stroke:navy,color:white
        classDef call fill:white,stroke:primary,color:text
        classDef stop fill:white,stroke:red,color:text
        class P63,P64,P66 burn
        class A1,A2 call
        class Abort stop
    </diagram>
  </col>
  <col class="card" flex="1">
    <diagram flex="1" alt="Sequence diagram of air-to-ground calls. Eagle reports a 1202 alarm and Houston answers Go. Houston clears Eagle for landing. Eagle reports a 1201 alarm and Houston answers same type, Go. Eagle reports the Eagle has landed.">
      sequenceDiagram
        participant E as Eagle
        participant H as Houston
        E->>H: 102:38:30 It's a 1202
        H-->>E: 102:38:53 We're Go on that alarm
        H->>E: 102:42:08 You're Go for landing
        E->>H: 102:42:19 Program alarm, 1201
        H-->>E: 102:42:25 Same type, we're Go
        E->>H: 102:45:58 The Eagle has landed
    </diagram>
    <p class="credit">Calls and times: Apollo Lunar Surface Journal, from the NASA air-to-ground transcript.</p>
  </col>
</row>
```

### How it works
- **Compiler architecture:** `<diagram>` compiles a supported Mermaid subset directly into native PowerPoint shapes and connector lines at build time without requiring external browser runtimes or CLI tools.
- **Flowchart syntax (`flowchart` or `graph`):**
  - **Directions:** `TD`, `TB`, `BT`, `LR`, `RL`.
  - **Node shapes:** `A[Rectangle]`, `A(Rounded)`, `A{Diamond}`, `A((Circle))`, `A([Stadium])`, a pill like the undocking and contact-light nodes, and `A[(Cylinder)]`, drawn with PowerPoint's can shape.
  - **Edges:** `-->` (arrow), `---` (line), `-.->` (dashed arrow), `==>` (thick arrow), `<-->` (bidirectional).
  - **Labels & chaining:** `A -->|label| B`, `A & B --> C` (fan-in/fan-out), and chained edges `A --> B --> C`. `A1 & A2 -.->|No go| Abort` draws both abort paths at once.
  - **Subgraphs:** `subgraph Id[Title] ... end` draws a titled box around its members, and nodes outside the group stay outside the box. Edges into the group are routed clear of its title.
  - **Colours:** `style A fill:…,stroke:…,color:…`, `classDef`, and `class` take theme tokens such as `navy` and `primary`, hex values, CSS colour names such as `blue` and `gold`, and `transparent`. A theme token wins over the colour name it shares, so `teal` gives the theme's `#009D9A`. The slide's classes use only theme tokens and `white`. A value presentlib can't read, such as `rebeccapurple`, is ignored without a warning.
- **Sequence diagram syntax (`sequenceDiagram`):**
  - Participants and actors: `participant A as Name`, `actor User`.
  - Messages: `->>` (solid arrow), `-->>` (dashed arrow), `->`, `-->`. Each label sits just above its arrow, as in Mermaid, so a long label doesn't hide the arrow or its direction.
  - Activation markers: `+` and `-` on message targets (e.g. `User->>+CLI: request` and `CLI-->>-User: response`).
  - Notes: `Note right of A: text`, `Note left of A: text`, `Note over A,B: text`.
- **Auto-scaling:** A flowchart scales to fit the element's box. A sequence diagram spreads its participants across the box's width and shrinks, text included, to fit its height. In a box that is too short the text gets small, and lint does not report it: six messages in a 100 pt box come out under 5 pt. Give the diagram `flex="1"` or an explicit `height`, and check the preview.
- **Alt text:** `alt` on a `<diagram>` groups its native parts, so one description covers the whole diagram.

![Slide 9 of the content deck: a Mermaid flowchart of the powered descent beside a sequence diagram of the air-to-ground calls](../images/guide/03-content/mermaid-diagrams.png)
*Slide preview rendered by presentlib. The flowchart runs from undocking through the two alarms to contact light, with navy burn steps, blue-outlined alarm decisions marked Go, and a red-outlined abort inside the powered-descent subgraph. The sequence diagram shows six calls between Eagle and Houston.*

## Before and after: Manual shapes vs. Mermaid diagrams

Both manual shape composition and automated Mermaid diagrams have distinct advantages depending on whether you need pixel-level control or rapid declarative authoring.

### Comparison

```html
<row gap="18pt" flex="1">
  <col class="card" flex="1">
    <h3>Drawn with &lt;shape&gt; and &lt;connector&gt;</h3>
    <grid columns="2" gap="44pt 60pt" flex="1" align="center">
      <shape id="hornet" kind="rounded" bg="navy" class="step" height="64pt">USS Hornet, 24 Jul</shape>
      <shape id="johnston" kind="rounded" bg="primary" class="step" height="64pt">Johnston Island</shape>
      <shape id="lrl" kind="ellipse" bg="green" class="step" height="64pt">Lunar Receiving<br />Laboratory, 25 Jul</shape>
      <shape id="ellington" kind="rounded" bg="primary" class="step" height="64pt">Ellington AFB, Houston</shape>
    </grid>
    <connector from="#hornet" to="#johnston" label="by air" />
    <connector from="#johnston" to="#ellington" label="cargo plane" />
    <connector from="#ellington" to="#lrl" label="by car" />
  </col>
  <col class="card" flex="1">
    <h3>Written as a Mermaid &lt;diagram&gt;</h3>
    <diagram flex="1" alt="Flowchart: USS Hornet on 24 July, by air to Johnston Island, by cargo plane to Ellington Air Force Base in Houston, then by car to the Lunar Receiving Laboratory on 25 July.">
      flowchart TD
        H([USS Hornet, 24 Jul]) -->|by air| J[Johnston Island]
        J -->|cargo plane| E[Ellington AFB, Houston]
        E -->|by car| L(Lunar Receiving Laboratory, 25 Jul)
    </diagram>
  </col>
</row>
```

```css
.step {
  color: white;
  font-size: 13pt;
  font-weight: bold;
  text-align: center;
  vertical-align: middle;
}
```

| Criteria | Manual Shapes & Connectors (`<shape>` + `<connector>`) | Automated Diagrams (`<diagram>`) |
|---|---|---|
| **Authoring speed** | Manual alignment using Flexbox or Grid containers | Fast, declarative text syntax |
| **Edge routing** | Explicit endpoints, anchors, and routing | Automatic layering, with long edges routed around nodes |
| **PowerPoint behavior** | Connectors stay glued when shapes are moved | Nodes are editable shapes. Routes that fit a connector preset stay glued; others keep their drawn paths |
| **Best suited for** | Custom step cards, mission profiles, tailored architecture diagrams | Process flows, decision trees, state machines, sequence lifelines |

![Slide 10 of the content deck: the route of the first Moon samples drawn with shapes and connectors, and again as a Mermaid flowchart](../images/guide/03-content/manual-vs-mermaid.png)
*Slide preview rendered by presentlib. The samples travel from USS Hornet by air to Johnston Island, by cargo plane to Ellington AFB and by car to the Lunar Receiving Laboratory, drawn once as a two-by-two grid of shapes and once as a top-down Mermaid flowchart.*

## Embedded audio and video

### Problem
Presentations for asynchronous review or multimedia briefings require embedded audio recordings or video demonstrations that travel inside the single `.pptx` file.

### Minimal example

```html
<audio src="quindar-pair.wav" width="260pt" height="56pt" alt="Audio clip: a quarter-second beep at 2,525 hertz, one second of silence, then a slightly lower beep at 2,475 hertz." />
```

### Full example

The media deck plays a NASA launch film with English captions on its first slide:

```html
<video src="apollo11-liftoff.mp4" poster="apollo11-liftoff-poster.jpg" width="428pt" height="428pt" alt="Film of the white Saturn V beside its red launch tower on Pad 39A. The engines ignite, exhaust clouds billow out at the base, and the rocket climbs past the top of the tower.">
  <track kind="captions" src="apollo11-liftoff.en.vtt" srclang="en" label="English" />
</video>
```

On its second slide, each of Houston's replies fades in on a click and plays a 2,525 Hz Quindar-style tone, the beep that opened each CAPCOM transmission. An audio player beside the transcript holds both tones.

```css
.houston {
  color: primary;
  animation: pptx-entrance-fade 300ms;
  animation-trigger: on-click;
  animation-sound: url("quindar-intro.wav");
}
```

```html
<slide name="Quindar tones">
  <h1>Each reply from Houston opened with a quarter-second beep</h1>
  <row gap="18pt" flex="1">
    <col class="card" flex="1.62" gap="15pt">
      <h3>Six lines from the landing, in ground elapsed time</h3>
      <p class="line"><b>102:38:30 Eagle</b> It's a 1202.</p>
      <p class="line houston"><b>102:38:53 Houston</b> Roger. We got you... We're Go on that alarm.</p>
      <p class="line"><b>102:42:19 Eagle</b> Program Alarm. 1201</p>
      <p class="line houston"><b>102:42:25 Houston</b> Roger. 1201 alarm. We're Go. Same type. We're Go.</p>
      <p class="line"><b>102:45:58 Eagle</b> Houston, Tranquility Base here. The Eagle has landed.</p>
      <p class="line houston"><b>102:46:06 Houston</b> Roger, Twan... Tranquility. We copy you on the ground. You got a bunch of guys about to turn blue. We're breathing again. Thanks a&nbsp;lot.</p>
      <p class="note">In Slide Show, each click brings in Houston's next reply with the opening tone.</p>
      <p class="credit">Transcript: Apollo Lunar Surface Journal, from the NASA air-to-ground transcript.</p>
    </col>
    <col class="card" flex="1" gap="10pt">
      <h3>Quindar tones</h3>
      <row gap="16pt">
        <col flex="1" gap="2pt">
          <p class="fact">2,525 Hz</p>
          <p class="note">opening tone, 250 ms</p>
        </col>
        <col flex="1" gap="2pt">
          <p class="fact">2,475 Hz</p>
          <p class="note">closing tone, 250 ms</p>
        </col>
      </row>
      <p>Keying the CAPCOM microphone sent the opening tone, which switched the remote transmitters on. Releasing the key sent the closing tone.</p>
      <audio src="quindar-pair.wav" width="260pt" height="56pt" alt="Audio clip: a quarter-second beep at 2,525 hertz, one second of silence, then a slightly lower beep at 2,475 hertz." />
      <p class="note">Press play to hear both tones, one second apart. The lines on the left use only the opening tone.</p>
      <p class="note">make-tone.py synthesises both WAV files. They are not a recording of the mission.</p>
      <p class="credit">Tone values: Wikipedia, "Quindar tones".</p>
    </col>
  </row>
  <notes>Click three times. Each click fades in one of Charlie Duke's replies and plays the 2,525 Hz opening tone.</notes>
</slide>
```

### How to run the media example

The film, its poster and both WAV files sit next to the deck, so it builds as is:

```bash
presentlib lint examples/guide/03-content/media/deck.html --strict --accessibility --typography
presentlib build examples/guide/03-content/media/deck.html --strict -o apollo11-media.pptx
```

The `.pptx` is about 860 KB, most of it the film. Open it in PowerPoint and start Slide Show from the second slide. Each click brings in one reply and plays the tone. [`make-tone.py`](../../examples/guide/03-content/media/make-tone.py) synthesises the two WAV files with the Python standard library. Run `python3 examples/guide/03-content/media/make-tone.py` to write them again, or add a folder argument to write them somewhere else.

### How it works
- **Media embedding:** `<video>` and `<audio>` copy the source media file directly into the `.pptx` bundle. Supported formats are `.mp4`, `.webm` and `.mov` for video, and `.mp3`, `.wav`, `.m4a` and `.ogg` for audio. Instead of `src`, you can list local `<source src="…" type="…">` children; presentlib embeds the first one whose format it supports.
- **Captions:** a `<track>` child adds a local WebVTT file as a PowerPoint caption track. `label` is required, `kind` is `captions` or `subtitles` (the default), and `default` picks the track browser playback shows first. PowerPoint uses its own caption setting, and decompile keeps the track. See [`<video>` and `<audio>`](../html-reference.md#video-and-audio).
- **Playback attributes:**
  - `poster="image.jpg"`: Sets the image shown before playback starts. Here it is a frame from 11 seconds into the clip. If omitted, presentlib generates a dark card with a play icon.
  - `autoplay`: Starts media automatically when the slide is displayed during a slide show.
  - `loop`: Loops media continuously.
  - `muted`: Mutes audio track by default.
- **Dimensions:** Default dimensions are 320x180pt for video and 260x56pt for audio.
- **Sound cues:** `animation-sound: url("quindar-intro.wav")` attaches a PCM WAV file to an animation effect, and it plays when the effect starts. The `.houston` rule gives each reply an on-click fade with the cue. `transition-sound` plays a WAV as a slide enters instead. See [animation sounds](../animations.md#animation-sounds) and [transition sounds](../transitions.md#transition-sounds-and-background-music).
- **Preview rendering:** PNG and SVG previews draw each media element as its poster, or the dark card, with a centered play glyph and the file name along the bottom. They show the full slide, including lines that only fade in during Slide Show.
- **Alt text:** `alt` on `<video>` and `<audio>` describes what the clip shows or sounds like.
- **3D models:** `<model3d src="cube.glb" poster="cube.png" yaw="35" pitch="-25">` embeds a self-contained binary glTF 2.0 file as a PowerPoint 3D model, which can be rotated in versions with 3D model support. `yaw`, `pitch` and `roll` set the first view. The PNG poster is the SVG preview and the fallback for other viewers, so draw it at the same view. Try [`examples/model3d`](../../examples/model3d/README.md), and see [`<model3d>`](../html-reference.md#model3d).

![Slide 1 of the media deck: the poster frame of the Apollo 11 launch film beside six launch-day figures](../images/guide/03-content/video.png)
*Slide preview rendered by presentlib. The poster shows the Saturn V beside its red launch tower with a play button. The card lists the 9:32 a.m. EDT liftoff, the rocket's 363 ft height and 7.5 million lb of thrust, 12 minutes to orbit, and the S-IVB burn at 2 h 44 min that lasted 5 min 48 s.*

![Slide 2 of the media deck: six air-to-ground lines from the landing beside the Quindar tone values and an audio player](../images/guide/03-content/audio-cues.png)
*Slide preview rendered by presentlib. Houston's three replies are in blue; in Slide Show they fade in one click at a time with the opening tone. The card beside them gives both tone frequencies and holds an audio player with the pair of tones.*

## Custom fonts and font embedding

### Problem
Decks shared across different operating systems often experience broken text wrapping and awkward font substitutions when required brand fonts are missing on the viewing machine.

### Minimal example

```css
@font-face {
  font-family: "Brand Sans";
  src: url("fonts/BrandSans-Regular.ttf");
  font-weight: normal;
  font-style: normal;
  font-embed: auto;
}
```

### How it works
- **True layout measurement:** When an `@font-face` rule references a local `.ttf` or `.otf` file, presentlib's layout engine parses the actual font binary to calculate exact glyph metrics and line wrapping at build time.
- **Font embedding in PPTX:** Unless `font-embed: none` is specified, presentlib embeds font data into the presentation package (`ppt/fonts/*.fntdata` and `<p:embeddedFontLst>`). PowerPoint on any machine uses the embedded font without requiring manual font installation.
- **SVG embedding:** In SVG previews, custom fonts are inlined as base64 data URIs so previews render identically in all browsers.

## Edge cases and important considerations

- **Mermaid errors:** A diagram type presentlib does not support, such as `classDiagram` or `erDiagram`, gives a warning, `<diagram> failed to compile: unsupported or unrecognized diagram header: 'classDiagram'`, so `lint --strict` fails, and the diagram's box stays empty. A line presentlib can't use in a supported diagram gives an advisory, which doesn't fail `lint --strict`: each `loop`, `alt`, `else`, `opt`, `par` and `end` line of a sequence diagram (`<diagram>: unsupported Mermaid sequence directive "alt"`), an unknown flowchart direction (`unsupported Mermaid flowchart direction "XY"`), and an edge with no target (`Mermaid flowchart edge is missing an endpoint: "B -->"`). The diagram draws what parsed, so the messages inside a block come out as plain messages. Check the preview.
- **Circular crops:** `clip-path: circle(50%)` on a square image, as on the bootprint on slide 6, or `border-radius: 999pt`, both give a circle. `circle()` and `ellipse()` without radii, and clip paths on elements other than pictures, are not supported.
- **Missing fonts and fallback metrics:** If an `@font-face` file cannot be read, presentlib warns (`@font-face 'Brand Sans' failed to read ...`), builds anyway and measures the text with fallback metrics, so line breaks can differ from the real font. A font whose OS/2 `fsType` flag prohibits embedding also produces a warning.
- **Escaping rules and raw text blocks:**
  - Inside `<codeblock>`, `<math>`, `<m>`, `<svg>`, and `<diagram>`, text is parsed as raw character data. Characters like `<`, `>`, `&`, and `\` must be written directly without escaping.
  - In normal text paragraphs and headings, standard XML entities (`&amp;`, `&lt;`, `&gt;`, `&quot;`, `&#39;`, `&apos;`, `&nbsp;`, `&mdash;`, `&ndash;`, `&ge;`, `&le;`) are decoded. Slide 10 writes `&lt;shape&gt;` to show a tag name in a heading.
  - Inline markdown (such as `**bold**` or `*italic*`) is not parsed; use standard HTML tags (`<b>`, `<i>`).
- **Connector attachment sites:** `<connector from="#a" to="#b">` connects to cardinal points on rectangles, rounded rectangles, ellipses, diamonds, text boxes, and container boxes. Attaching a connector to another preset, such as a chevron, brace, hexagon, or star, triggers a lint warning. Wrap the preset in a container and connect to that.
- **Tab characters:** Whitespace in text collapses. A tab, written literally or as `&#9;`, survives only in a paragraph that sets `tab-stops`. Anywhere else it becomes a space.
- **Nested list settings:** A nested list can set its own marker, numbering, indent and item spacing. Decompile recovers nested bullet markers and numbering from PowerPoint paragraphs. See [Lists and nested levels](#lists-and-nested-levels).
- **SVG PNG fallback limitations:** PowerPoint 2019 and Microsoft 365 draw the native SVG. Older versions draw a PNG that presentlib rasterizes from it. The PNG includes rounded corners, elliptical arcs, basic gradients defined in the SVG, and transformed text. Filters, blurs, masks, clip paths, embedded `<image>` elements and `<foreignObject>` are left out of the PNG, with an advisory such as `SVG PNG fallback does not fully render filter effects; retained in SVG.` Nested `<tspan>` positioning is simplified. The SVG itself keeps everything.

## See also

- [HTML Reference](../html-reference.md): comprehensive attribute listings for [text](../html-reference.md#text-and-inline-markup), [lists](../html-reference.md#lists), [shapes and images](../html-reference.md#shapes-images-dividers-math), [HTML5 widgets](../html-reference.md#html5-widgets), [vector graphics and media](../html-reference.md#vector-graphics-icons-and-media), [diagrams](../html-reference.md#diagrams), [code blocks](../html-reference.md#code-blocks), and [native authoring controls](../html-reference.md#native-powerpoint-authoring-controls).
- [CSS Reference](../css-reference.md): supported properties, units, theme tokens, and [`@font-face`](../css-reference.md#font-face).
- [Object animations](../animations.md) and [slide transitions](../transitions.md): effects, triggers, and sound cues.
- [Diagram Providers](../diagram-providers.md): configuring external diagram engines (draw.io, Mermaid CLI, custom providers).
- [API Reference](../api-reference.md): CLI commands, flags, and build options.
- Previous: [2. Layout and styling](02-layout-and-styling.md)
- Next: [4. Data visualization](04-data-visualization.md)
