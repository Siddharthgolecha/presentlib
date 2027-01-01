# From deck files to the SDK

Existing .html projects can stay on the existing source path indefinitely. Scripted data loaders, advanced diagrams, media and HTML-rich CSS presets keep their current host. Use a static source request for editable PPTX plus layout inspection or SVG in a single call. Use a direct document when an application already has titles, chart data and authored structure.

## Author the slide in Python

The `presentlib` package, new in 0.12, builds the deck as Python objects and compiles it in one Rust call. See [Authoring from Python](python.md) for the full API.

```python
import presentlib as pl

deck = pl.Deck("Quarterly results")
with deck.slide(id="intro"):
    heading = pl.h1("Quarterly results", id="heading")
result = deck.compile(outputs=("layout", "pptx"), strict=True)
print(result.box_of(heading).width)
result.save_pptx("quarterly-results.pptx")
```

`Deck.compile` serializes the deck and calls `presentlib_rs.compile_document`. An application that already holds a version 1 document can call that function directly:

```python
import json
from presentlib_rs import compile_document

document = {
    "version": 1,
    "title": "Quarterly results",
    "slides": [
        {"id": "intro", "children": [{"kind": "h1", "id": "heading", "text": "Quarterly results"}]}
    ],
}
result = compile_document(json.dumps(document), outputs=["layout", "pptx"], strict=True)
print(result.layout["slides"][0]["width"])
editable_bytes = result.pptx
```

## Compile virtual source from Python

To keep existing markup, pass it as a static virtual project. `pl.SourceProject("deck.html", files).compile(...)` returns the same result type as `Deck.compile`. The low-level route sends a version 1 request as JSON text:

```python
from base64 import b64decode
import json
from presentlib_rs import compile_request

files = {"deck.html": '<deck><slide><h1 id="heading">Quarterly results</h1></slide></deck>'}
request = {
    "version": 1,
    "input": {"type":"source", "entry":"deck.html", "files":files},
    "outputs": ["layout", "pptx"],
}
report = json.loads(compile_request(json.dumps(request)))
if not report["ok"]:
    raise ValueError(report["diagnostics"])
print(report["layout"]["slides"][0]["width"])
editable_bytes = b64decode(report["pptxBase64"], validate=True)
```

The paired source and document requests in [the test corpus](../../examples/sdk/corpus.py) use the same title, size, body, author IDs and decoded punctuation. The [comparison](../../examples/sdk/parity.py) checks the actual native XML and geometry. The title is an editable placeholder when a compatible template is supplied. Ordinary decks keep native text. Markup-looking text stays literal in document mode.

## Existing host choices

| You already use | Preserve or migrate |
|---|---|
| CLI with build scripts, local assets and template policy | Keep the CLI. Static project requests accept explicitly staged virtual files. Use the native Rust feature to compile a file under a selected policy. |
| Python legacy HTML input | Continue using build_file, build_str, render_svgs and lint_file with the original arguments and types. See [clean-wheel compatibility test](../../examples/sdk/wheel_smoke.py). |
| Python authoring | Install the wheel and import `presentlib`. Start with the [sales brief quickstart](../../examples/python/quickstart.py) and [Authoring from Python](python.md). `presentlib_rs` also has a low-level `Presentation` builder; see the [full working deck](../../examples/sdk/author.py). |
| server-side Node preview | Install the native tarball matching your operating system. Await compile with both outputs. [CommonJS](../../examples/sdk/author.cjs) and [typed example](../../examples/sdk/author.ts). |
| browser programmatic input | Pass the same typed object to compileRequest. This import is type-only and does not load the native addon. Continue sending markup with isolated script expansion through the existing compile API. |
| existing .pptx file | Use native analysis or supply a supported master as a virtual template. Rebuilding a source deck is a fresh export. File-preserving editing belongs to Phase 2.4. |

### Security and interoperability

1. Put HTML, static CSS and any includes in one virtual project. Use canonical names with forward slashes. Stage images and the template separately as approved bytes.
2. Select one security scope. SDK requests are untrusted and static. Local legacy Python and CLI retain the trusted-local default and restricted and untrusted selectors. Use an explicit profile for files. Never forward an untrusted string to the trusted file compiler. No API changes the workspace permission profile.
3. Pin the same fonts, template revision, CSS and engine when comparing outputs. Opt into strict layout checks and process diagnostics before writing. A failed request returns zero artifacts. Builders produce owned in-memory exports and add no file writers.
4. Save the original authored spec separately from PowerPoint output. Version, validated IDs and notes are inputs. Inspection is derived and invalidated by content or resource changes. Do not persist array offsets or generated OOXML shape IDs across recompiles.
5. Reject unsupported capabilities before producing a deliverable. There is no implicit browser, remote chart renderer, CLI subprocess or network fallback in native Node. Use the existing source workflows for advanced HTML authoring.

The private npm package, Python wheel and raw WASM files are local staging products. Publishing is a separate maintainer decision. See [the capability matrix](hosts.md) and [contract](public-contract.md).

## Moving existing authored JSON

Use the version-one schema, stable author IDs and ordered arrays. Move a slide by its declared ID. The project request and the authored object share the same envelope version. Use one documented response field per requested artifact. Unsupported features should be handled using the capabilities list and their diagnostics. The current compiler is pre-1.0. Incompatible schema changes are opt-in through an explicit version increment.
