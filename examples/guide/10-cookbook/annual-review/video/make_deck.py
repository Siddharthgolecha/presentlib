"""Copy the review deck to <work>/deck-timed/ and time each slide to its narration.

  python video/make_deck.py
  presentlib build <work>/deck-timed/deck.html --strict -o <work>/deck-timed/deck.pptx

Only advance-after, and the closing sign-off's exit, change: the slides are otherwise the deck in
this repository, which stays silent and untimed. ANIM_END is when each slide's own animations end,
measured on the deck the video was made from; measure again after changing a slide's animations."""
import json, re, shutil
import paths
HERE = paths.HERE
SRC = paths.DECK
OUT = paths.TIMED
shutil.copytree(SRC, OUT, ignore=shutil.ignore_patterns("video", "tools", "*.pptx", ".*"), dirs_exist_ok=True)
clips = json.loads((HERE / "clips.json").read_text())
TAIL = 800          # after the voice ends, before the next transition starts
ANIM_END = {"open": 0, "title": 1250, "cover": 1430, "income": 3910, "products": 3150, "trend": 2280,
            "regions": 2950, "margins": 3300, "cash": 3670, "balance": 2470, "figures": 780,
            "sources": 870, "close": 2600, "end": 1550}
html = (SRC / "deck.html").read_text()
js = (SRC / "review.js").read_text()
plan = {}
for name, c in clips.items():
    voice_end = c["lead"] + c["ms"]
    if name == "close":
        leave = max(2300, voice_end + 400)
        adv = leave + 1700
        old = 'signOff: seq(show(300, 700), leave(2300, "fade", 300))'
        assert old in js
        js = js.replace(old, f'signOff: seq(show(300, 700), leave({leave}, "fade", 300))')
    elif name == "end":
        adv = max(ANIM_END[name], voice_end) + 3000
    elif name == "title":
        adv = max(2800, voice_end + TAIL)
    else:
        adv = max(ANIM_END[name] + 800, voice_end + TAIL)
    plan[name] = adv
    m = re.search(r'<slide name="' + name + r'"[^>]*>', html)
    tag = m[0]
    new = re.sub(r'\s*advance-after="\d+ms"', "", tag)
    new = new.replace(f'<slide name="{name}"', f'<slide name="{name}" advance-after="{adv}ms"', 1)
    html = html.replace(tag, new, 1)
(OUT / "deck.html").write_text(html)
(OUT / "review.js").write_text(js)
print(json.dumps(plan))
print("total holds", sum(plan.values()) / 1000, "s")
