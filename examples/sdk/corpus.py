"""Write platform-neutral version-one inputs for the SDK parity gate."""

from base64 import b64encode
from io import BytesIO
import wave
from pathlib import Path
import json
import sys

root = Path(__file__).resolve().parents[2]
fixture = json.loads(Path(__file__).with_name("results.json").read_text())
cases = {}


def document(spec, **options):
    return dict(version=1, input=dict(type="document", document=spec), **options)


def source(markup, **options):
    return dict(
        version=1,
        input=dict(type="source", entry="deck.html", files={"deck.html": markup}),
        **options,
    )


def single(children):
    return document(
        dict(
            version=1,
            title="Quarterly results",
            slides=[dict(id="intro", children=children)],
        )
    )


def paragraph(text):
    return dict(id="body", kind="p", text=text)


cases["hello"] = single(
    [
        dict(id="heading", kind="h1", text="Quarterly results"),
        paragraph("Editable <text> & numbers"),
    ]
)
cases["responsive"] = document(fixture, outputs=["pptx", "svg", "layout"])
cases["long"] = single(
    [
        dict(
            id="columns",
            kind="row",
            attrs={"gap": "10pt"},
            children=[
                dict(
                    id="left",
                    kind="column",
                    attrs={"flex": "1", "padding": "8pt"},
                    children=[
                        paragraph(
                            "Change the length of this sentence to check wrapping. " * 3
                        )
                    ],
                ),
                dict(id="right", kind="p", attrs={"flex": "1"}, text="Right column"),
            ],
        )
    ]
)
cases["visuals"] = single(
    [
        dict(
            id="accent",
            kind="shape",
            attrs={
                "kind": "rect",
                "width": "80pt",
                "height": "40pt",
                "fill": "#126b74",
            },
        ),
        dict(
            id="mark",
            kind="img",
            attrs={
                "src": "img/logo.png",
                "width": "80pt",
                "height": "80pt",
                "fit": "cover",
            },
        ),
    ]
)
cases["visuals"]["assets"] = {
    "img/logo.png": "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
}
cases["data"] = document(dict(fixture, slides=fixture["slides"][1:]))
cases["motion"] = document(
    dict(fixture, slides=[dict(fixture["slides"][1], fade=True)])
)
cases["template"] = source(
    '<deck template="brand.potx" bind="auto" footers="template"><slide layout="Light/Title and Content"><h1>Auto title</h1><p>Auto content</p></slide></deck>',
    assets={
        "brand.potx": b64encode(
            (root / "test-support/templates/fixture-rev1.potx").read_bytes()
        ).decode()
    },
)
cases["bound"] = document(
    dict(
        version=1,
        title="Brand",
        template="brand.potx",
        slides=[
            dict(
                id="brand",
                layout="Light/Title and Content",
                children=[
                    dict(kind="h1", id="brandtitle", text="Auto title"),
                    dict(kind="p", id="brandbody", text="Auto content"),
                ],
            )
        ],
    ),
    assets=cases["template"]["assets"],
)
cases["bad-missing-template"] = document(dict(fixture, template="none.potx"))
cases["bad-reference"] = single(
    [dict(id="missing", kind="img", attrs={"src": "https://example.invalid/"})]
)
cases["bad-chart"] = single(
    [
        dict(
            id="invalid",
            kind="chart",
            attrs={"categories": "Q1,Q2"},
            children=[
                dict(
                    kind="series", id="short", attrs={"name": "Revenue", "values": "1"}
                )
            ],
        )
    ]
)
cases["bad-capability"] = document(fixture, require=["remote-script"])
cases["bad-attrs"] = single([dict(paragraph("test"), attrs={"onload": "forbidden"})])
cases["bad-attribute-path"] = single(
    [dict(kind="img", id="path", attrs={"src": "private/../logo.png"})]
)
cases["bad-asset-escape"] = document(fixture, assets={"../project.png": "YQ=="})
cases["bad-file"] = source("<deck><slide/></deck>")
cases["bad-file"]["input"]["files"]["../control.html"] = "untrusted"
cases["bad-outputs"] = document(fixture, outputs=["video"])
cases["bad-resource"] = document(dict(fixture, slides=fixture["slides"] * 101))
cases["bad-template"] = document(
    dict(fixture, template="bad.potx"), assets={"bad.potx": "AQID"}
)
cases["lint"] = document(fixture, outputs=["lint"])
cases["control"] = source(
    "<deck><slide><h1>Quarterly results</h1><p>Editable &lt;text&gt; &amp; numbers</p></slide></deck>"
)
cases["bad-version"] = document(dict(fixture, version=2))
cases["bad-duplicate"] = single([paragraph("first"), paragraph("second")])
cases["bad-id"] = single([dict(paragraph("first"), id="")])
cases["bad-feature"] = single([dict(paragraph("first"), kind="unsupported")])
cases["bad-image"] = single([dict(id="item", kind="img", attrs={"src": "absent.png"})])
cases["bad-number"] = single([dict(paragraph("first"), attrs={"width": "NaN"})])
cases["bad-overflow"] = single([dict(paragraph("first"), attrs={"height": "1e100"})])
cases["bad-path"] = single(
    [dict(id="item", kind="img", attrs={"src": "../private.png"})]
)
cases["bad-network"] = single(
    [dict(id="item", kind="img", attrs={"src": "https://example.invalid/a"})]
)
cases["bad-script"] = source(
    '<deck><script>throw Error("forbidden")</script><slide/></deck>'
)
cases["bad-large"] = source("x" * (2 * 1024 * 1024 + 1))
cases["bad-strict"] = source(
    "<deck><slide><p>{{ example }}</p></slide></deck>", strict=True
)
child = paragraph("excessive depth")
for depth in range(52):
    child = dict(kind="column", id=f"group{depth}", children=[child])
cases["bad-depth"] = single([child])
cases["advanced"] = source(
    r'<deck><slide><h1>Release readiness</h1><math size="20">E=mc^2</math><smartart type="chevron" height="100pt" alt="Review workflow"><item title="Review">Check results</item><item title="Approve">Approve the release</item></smartart></slide></deck>'
)
# A silence-only PCM test fixture, with no external file or codec dependency.

media = BytesIO()
with wave.open(media, "wb") as audio:
    audio.setparams((1, 2, 8000, 8000, "NONE", "none"))
    audio.writeframes(bytes(16000))
cases["media"] = source(
    '<deck><slide><h1>Embedded audio</h1><audio src="silence.wav" width="150pt" height="32pt" alt="One second of silence" /></slide></deck>',
    assets={"silence.wav": b64encode(media.getvalue()).decode()},
)
cases["styles"] = document(
    dict(
        version=1,
        title="Theme",
        size="4:3",
        theme="dark",
        author="Product",
        stylesheet="#lead { color: var(--primary); font-size: 24pt; }",
        slides=[
            dict(
                id="rich",
                children=[
                    dict(
                        kind="p",
                        id="lead",
                        text="Primary ",
                        children=[
                            dict(
                                kind="span",
                                id="emphasis",
                                text="metric",
                                attrs={"font-weight": "bold"},
                            )
                        ],
                    )
                ],
            )
        ],
    ),
    outputs=["layout", "svg", "pptx"],
)
cases["equivalent"] = source(
    '<deck title="Quarterly results" size="16:9"><slide id="intro" name="intro"><h1 id="heading">Quarterly results</h1><p id="body">Editable &lt;text&gt; &amp; numbers</p></slide></deck>',
    outputs=["pptx", "svg", "layout"],
)
cases["hello"]["outputs"] = ["pptx", "svg", "layout"]
cases["grid"] = single(
    [
        dict(
            id="responsive-grid",
            kind="grid",
            attrs={"columns": "2", "gap": "8pt"},
            children=[
                dict(id="first", kind="p", text="Growth"),
                dict(id="second", kind="p", text="Outlook"),
                dict(id="third", kind="p", text="Total"),
                dict(id="fourth", kind="p", text="Forecast"),
            ],
        )
    ]
)
cases["grid"]["outputs"] = ["pptx", "layout", "svg"]
cases["absolute"] = single(
    [
        dict(
            id="overlay",
            kind="shape",
            attrs={
                "position": "absolute",
                "left": "96pt",
                "top": "72pt",
                "width": "120pt",
                "height": "56pt",
                "fill": "#126b74",
                "kind": "rect",
            },
        )
    ]
)
cases["absolute"]["outputs"] = ["pptx", "layout"]
cases["bad-animation"] = single(
    [dict(paragraph("Future"), attrs={"animate": "unsupported"})]
)
cases["bad-virtual-alias"] = source(
    "<deck><slide/></deck>", assets={"deck.html": "AQID"}
)
cases["bad-nonfinite"] = single(
    [dict(paragraph("value"), attrs={"font-size": "Infinity"})]
)
cases["bad-capability-limit"] = document(fixture, require=["pptx"] * 65)
cases["bad-unit"] = single([dict(paragraph("measure"), attrs={"width": "99furlongs"})])
cases["bad-template-path"] = document(dict(fixture, template="../../escape.potx"))
cases["bad-version-key"] = dict(document(fixture), debugHost=True)
cases["bad-virtual-font"] = document(fixture, require=["system-fonts"])
cases["cropped"] = single(
    [
        dict(
            kind="img",
            id="sample",
            attrs={
                "src": "assets/sample.png",
                "width": "240pt",
                "height": "75pt",
                "fit": "cover",
            },
        )
    ]
)
cases["cropped"]["assets"] = {
    "assets/sample.png": b64encode(
        (root / "examples/assets/sample.png").read_bytes()
    ).decode()
}
cases["units"] = document(
    dict(
        version=1,
        title="Custom page",
        size="820x480",
        stylesheet="#hero { font-size: 26pt; color: #0B5563; }",
        slides=[
            dict(
                id="sample",
                children=[
                    dict(
                        kind="column",
                        id="stack",
                        attrs={"gap": "12pt", "padding": "16pt"},
                        children=[
                            dict(kind="h1", id="hero", text="Title"),
                            dict(
                                kind="row",
                                id="main",
                                attrs={"gap": "10pt"},
                                children=[
                                    dict(
                                        kind="p",
                                        id="m",
                                        attrs={"flex": "1"},
                                        text="Body copy",
                                    ),
                                    dict(
                                        kind="p",
                                        id="n",
                                        attrs={"flex": "1"},
                                        text="More copy",
                                    ),
                                ],
                            ),
                        ],
                    )
                ],
            )
        ],
    ),
    outputs=["layout", "pptx"],
)
cases["bad-blocked-host"] = document(fixture, require=["active-object"])
cases["bad-strict-collision"] = document(
    dict(fixture, slides=[dict(fixture["slides"][0], layout="Host only")])
)
cases["bad-depth-tree"] = document(dict(fixture, slides=fixture["slides"] * 102))
cases["bad-script-capability"] = source(
    "<deck><slide/></deck>", require=["isolated-js"]
)
cases["bad-complex"] = document(
    dict(
        version=1,
        title="limits",
        slides=[
            dict(
                id="over",
                children=[dict(id="e" + str(i), kind="p") for i in range(100001)],
            )
        ],
    )
)
out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
for name, request in cases.items():
    (out / f"{name}.json").write_text(
        json.dumps(request, separators=(",", ":")), encoding="utf8"
    )
