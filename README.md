# presentlib

**presentlib** builds **native, editable `.pptx` slides** from a declarative YAML/JSON component spec or a matching Python builder API. Layouts are resolved in exact points using `fontTools` font metrics so text never overflows or clips, and charts/tables/shapes are emitted as native PowerPoint OOXML elements.

## Quickstart

### CLI
```bash
# Build a .pptx from a YAML/JSON spec
uv run presentlib build examples/proposal_sample.yaml -o out.pptx --strict

# Check a spec for layout overflow or out-of-bounds elements
uv run presentlib lint examples/proposal_sample.yaml --strict

# Export the JSON Schema (for LLM structured outputs / validation)
uv run presentlib schema -o schema.json

# Render PNG previews (requires LibreOffice: brew install --cask libreoffice)
uv run presentlib preview out.pptx
```

### Python Builder
```python
from presentlib import Deck, Row, Spacer, Stat, Text

deck = Deck(title="Q4 Update", theme="default")
deck.slide(
    Row(
        Text("Q4 Update", style="title"),
        Spacer(),
        Stat("96%", "satisfaction", value_color="primary"),
        align="center",
    )
)
deck.save("out.pptx", strict=True)
```

## Documentation
- [Component Reference](docs/components.md)
- [LLM Prompt Guide](docs/llms.txt)
- Examples: `examples/proposal_sample.yaml`

## License
MIT
