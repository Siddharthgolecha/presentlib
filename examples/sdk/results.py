import json
from pathlib import Path
from presentlib_rs import Presentation

document = json.loads(Path(__file__).with_name("results.json").read_text())
deck = Presentation(document["title"])
for slide in document["slides"]:
    deck.add_slide(slide)
Path("results.pptx").write_bytes(bytes(deck.pptx_bytes()))
