# Diagram providers

Presentlib's default provider compiles flowcharts and sequence diagrams into editable PowerPoint objects. Use the optional local draw.io and Mermaid providers for additional diagram types or artwork, or register an executable that wraps a library of your choice. CLI builds and Studio use the same providers.

```html
<diagram engine="drawio" src="architecture.drawio" height="300pt"></diagram>
<diagram engine="mermaid" output="svg" height="300pt">
  stateDiagram-v2
    [*] --> Draft
    Draft --> Review
    Review --> Published
</diagram>
```

```mermaid
flowchart TD
    D[diagram element] --> E{engine attribute}
    E -->|absent or presentlib| P[Built-in Rust engine: flowchart and sequence]
    E -->|drawio| DR[draw.io Desktop, needs src and config path]
    E -->|mermaid| M[Mermaid CLI mmdc, needs config path]
    E -->|any other name| C[Custom provider registered under providers]
    P --> N[Native PowerPoint shapes and connectors]
    DR --> I[SVG or PNG image]
    M --> I
    C --> R{Response type}
    R -->|svg or png| I
    R -->|native| N
```

`src` is relative to the deck directory and supplies the entire source. Mermaid also accepts an inline block. Draw.io reads the first page of a local `.drawio` document. Diagrams scale uniformly inside the box allocated by the slide layout. Standalone browser WASM continues to use the default provider and reports an error when an external engine is selected.

| `output` | SVG preview and PowerPoint |
|---|---|
| `auto` (default) | Embed vector output as one picture when both formats can display it. Use a provider-rendered PNG with a warning when the SVG is incompatible. Structured output stays editable. |
| `svg` | Require compatible vector output. SVG pictures are selectable as one object in PowerPoint. |
| `native` | Require structured output. Supported elements become individual PowerPoint objects. The optional draw.io and Mermaid adapters return images. |

Presentlib normalizes vector images so text and styling display in desktop presentation viewers. Text within a vector picture can become outlines. Use `output="native"` when you need to edit the text in PowerPoint.

## Local setup

1. Install [draw.io Desktop 32.8.0](https://github.com/jgraph/drawio-desktop/releases/tag/v32.8.0) and configure the path to its executable. On macOS this is typically `/Applications/draw.io.app/Contents/MacOS/draw.io`.
2. Install [Mermaid CLI 12.2.0](https://github.com/mermaid-js/mermaid-cli/releases/tag/12.2.0) with `npm install --save-exact @mermaid-js/mermaid-cli@12.2.0` in your tools folder. Configure the path to `node_modules/.bin/mmdc` in that folder. The CLI also needs Chromium. To use an installed Chrome binary, set `mermaid_puppeteer_config` to a Puppeteer JSON file containing its `executablePath`.
3. Use [the example config](../examples/diagram-providers/providers.json) as a starting point. Set up only the providers the deck uses. Bare executable names use `PATH`. Relative paths that include a directory resolve from the configuration file. Custom providers also run with that directory as their working directory.

```sh
presentlib build examples/diagram-providers/deck.html --diagram-config examples/diagram-providers/providers.json --svg preview
presentlib dev examples/diagram-providers/deck.html --diagram-config examples/diagram-providers/providers.json
```

Presentlib starts the configured programs locally. Install dependencies before building. The programs run with your user permissions, so use a configuration and providers you trust. Restart Studio after changing provider configuration. Diagram source edits trigger a rebuild. If a build fails, Studio shows the error and keeps the previous preview visible until the next successful build.

## Custom provider protocol

Register a name under `providers` with a `command` and optional `args`. For instance, use `"command": "node", "args": ["steps.mjs"]` to run the [editable steps example](../examples/guide/08-integration/providers/steps.mjs), which the example config runs from chapter 8's folder. A provider can import a locally installed JavaScript library, invoke an existing CLI, or be written in another language.

Presentlib writes one JSON request to stdin and closes the stream. The request contains `version: 1`, `source`, `width_pt`, `height_pt`, `theme`, and `output`. Return one JSON object on stdout, then exit. Write diagnostics to stderr. Provider calls have a 30-second timeout and a 32 MiB output limit.

| Response | Fields beyond `version: 1` and `type` |
|---|---|
| `svg` | `svg` contains the entire static, self-contained SVG. Optional `fallback_png` is base64 PNG data for automatic mode. |
| `png` | `png` is base64 PNG data. |
| `native` | `width_pt`, `height_pt`, and `elements`. Element coordinates are in points relative to the provider viewport. |

Native elements use one of these forms:

- `{"type":"shape","shape":"rounded","rect":[0,0,120,40],"label":"Start"}`. Optional `fill`, `stroke`, `font_size`, and `bold`.
- `{"type":"text","rect":[0,60,120,30],"text":"Review"}`. Optional `font_size` and `bold`.
- `{"type":"connector","points":[[120,20],[145,20],[145,50]],"arrow":"end"}`. Optional `stroke`, `dashed`, `label`, and `label_at` as a point pair.

Colors use `{"r":15,"g":98,"b":254,"a":1.0}`. Coordinates should remain within the declared viewport. SVGs can refer to IDs inside the graphic and embed raster images. Provide a PNG fallback for browser-only markup, external resources, or other output the host cannot embed as static SVG.
