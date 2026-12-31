"""Compare unpacked OPC parts, native editability, geometry and diagnostics."""

import argparse
import base64
import io
import json
from pathlib import Path
import posixpath
import re
import subprocess
import xml.etree.ElementTree as ET
import zipfile

import presentlib_rs

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("inputs", type=Path)
parser.add_argument("outputs", type=Path)
parser.add_argument("rust", type=Path)
parser.add_argument("--native-only", action="store_true")
args = parser.parse_args()
inputs, outputs, rust = args.inputs, args.outputs, args.rust
hosts = ["python", "node"] if args.native_only else ["python", "node", "browser"]
names = sorted(inputs.glob("*.json"))
requests = [path.read_bytes() for path in names]
reference = subprocess.run(
    [rust], input=b"\n".join(requests) + b"\n", check=True, stdout=subprocess.PIPE
)
lines = reference.stdout.splitlines()
assert len(lines) == len(names)
maximum = 0


def normalize(result, case, host):
    global maximum
    assert result["version"] == 1
    if case.startswith("bad-"):
        assert not result["ok"] and result["diagnostics"], (case, host)
        assert not {"pptxBase64", "svgs", "layout"}.intersection(result)
        return {}
    assert result["ok"], (case, host, result["diagnostics"])
    if case == "lint":
        assert result["slideCount"] == 2 and not {
            "pptxBase64",
            "svgs",
            "layout",
        }.intersection(result)
        return {}
    raw = base64.b64decode(result["pptxBase64"], validate=True)
    destination = outputs / host
    destination.mkdir(parents=True, exist_ok=True)
    (destination / f"{case}.pptx").write_bytes(raw)
    normalized = {}
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        assert z.testzip() is None and len(z.namelist()) == len(set(z.namelist()))
        slides = [
            key
            for key in z.namelist()
            if re.fullmatch(r"ppt/slides/slide[0-9]+.xml", key)
        ]
        assert len(slides) == result["slideCount"] > 0
        types = ET.fromstring(z.read("[Content_Types].xml"))
        fallbacks = {e.attrib["Extension"] for e in types.findall("{*}Default")}
        overrides = {
            e.attrib["PartName"].lstrip("/") for e in types.findall("{*}Override")
        }
        assert overrides.issubset(z.namelist())
        for part in z.namelist():
            if not part.endswith("/") and part != "[Content_Types].xml":
                assert part in overrides or part.rsplit(".", 1)[-1] in fallbacks, (
                    case,
                    part,
                    "untyped",
                )
        for key in slides:
            native = ET.fromstring(z.read(key))
            names = [
                n.get("name") for n in native.findall(".//{*}cNvPr") if n.get("name")
            ]
            # Generic template paragraphs share the default name "p". PowerPoint
            # targets cNvPr IDs; only explicit authored names must be unique.
            ids = [n.attrib["id"] for n in native.findall(".//{*}cNvPr")]
            assert len(ids) == len(set(ids)), (case, key, "duplicate native ID")
            for element in native.findall(".//{*}spTgt"):
                assert (
                    names.count(
                        next(
                            n.get("name")
                            for n in native.findall(".//{*}cNvPr")
                            if n.get("id") == element.get("spid")
                        )
                    )
                    == 1
                )
            if case == "bound":
                assert names.count("brandtitle") == names.count("brandbody") == 1
            for timing in native.findall(".//{*}spTgt"):
                assert (
                    sum(
                        n.get("id") == timing.get("spid")
                        for n in native.findall(".//{*}cNvPr")
                    )
                    == 1
                )

        for key in z.namelist():
            assert (
                not key.startswith("/")
                and ".." not in key.split("/")
                and "\\" not in key
            )
            data = z.read(key)
            if key.endswith((".xml", ".rels")):
                root = ET.fromstring(data)
                if key.endswith(".rels"):
                    ids = set()
                    for rel in root:
                        assert rel.attrib["Id"] not in ids
                        ids.add(rel.attrib["Id"])
                        if rel.get("TargetMode") != "External":
                            path = posixpath.normpath(
                                posixpath.join(
                                    posixpath.dirname(posixpath.dirname(key)),
                                    rel.attrib["Target"],
                                )
                            ).lstrip("/")
                            assert path in z.namelist(), (case, key, path)
                    root[:] = sorted(root, key=lambda rel: rel.attrib["Id"])
                if key in slides:
                    ids = [node.attrib["id"] for node in root.findall(".//{*}cNvPr")]
                    assert len(ids) == len(set(ids)), (case, key)
                    for node in root.findall(".//{*}spTgt"):
                        assert node.attrib["spid"] in ids
                if key == "docProps/core.xml":
                    for tag in ["created", "modified"]:
                        for node in root.findall("{*}" + tag):
                            node.text = "timestamp"
                data = ET.canonicalize(ET.tostring(root)).encode()
            elif key.endswith(".xlsx"):
                with zipfile.ZipFile(io.BytesIO(data)) as embedded:
                    assert embedded.testzip() is None
                    data = {part: embedded.read(part) for part in embedded.namelist()}
            normalized[key] = data
        slide = z.read("ppt/slides/slide1.xml")
        if case == "cropped":
            assert b"srcRect" in slide and b"blipFill" in slide
        if case == "units":
            page = result["layout"]["slides"][0]
            assert (page["width"], page["height"]) == (820, 480)
            nodes = {node["id"]: node for node in page["nodes"]}
            assert (
                nodes["hero"]["y"] < nodes["m"]["y"]
                and nodes["m"]["x"] < nodes["n"]["x"]
            )
        if case == "advanced":
            assert b"oMath" in slide and any(
                k.startswith("ppt/diagrams/") for k in z.namelist()
            )
        if case == "media":
            assert b"audioFile" in slide and any(
                k.endswith(".wav") for k in z.namelist()
            )
        if case == "styles":
            assert b"metric" in slide and b'b="1"' in slide
            assert b"Product" in z.read("docProps/core.xml")
            size = ET.fromstring(z.read("ppt/presentation.xml")).find("{*}sldSz")
            assert int(size.attrib["cx"]) * 3 == int(size.attrib["cy"]) * 4
        if case == "hello":
            assert b"Editable &lt;text&gt; &amp; numbers" in slide
        if case == "visuals":
            assert b"<p:pic>" in slide and b'name="accent"' in slide
        if case == "data":
            assert b"<a:tbl>" in slide and b"<c:chart" in slide
            chart = z.read("ppt/charts/chart1.xml")
            assert b"112" in chart and any(k.endswith(".xlsx") for k in z.namelist())
        if case == "motion":
            assert (
                b"<p:transition" in slide
                and b"<p:timing>" in slide
                and b'<p:spTgt spid="2"' in slide
            )
        if case in ("template", "bound"):
            assert b"Auto title" in slide and b"<p:ph" in slide
        if case == "responsive":
            assert len(result["svgs"]) == len(result["layout"]["slides"]) == 2
            for page, svg in enumerate(result["svgs"], 1):
                (destination / f"preview-{page}.svg").write_text(svg, encoding="utf8")
    return normalized


geometry = {}
for path, line, request in zip(names, lines, requests, strict=True):
    name = path.stem
    expected = json.loads(line)
    parts = normalize(expected, name, "rust")
    if "layout" in expected:
        geometry[name] = [
            {
                node["id"]: tuple(node[k] for k in ("x", "y", "width", "height"))
                for node in page["nodes"]
                if node["id"]
            }
            for page in expected["layout"]["slides"]
        ]
    if name == "grid":
        nodes = geometry[name][0]
        assert (
            nodes["first"][0] < nodes["second"][0]
            and nodes["first"][1] < nodes["third"][1]
        ), nodes
    if name == "absolute":
        assert geometry[name][0]["overlay"] == (96, 72, 120, 56), geometry[name]
    if name == "responsive":
        assert geometry[name][0]["revenue"][0] < geometry[name][0]["margin"][0]
        assert geometry[name][1]["data"][0] < geometry[name][1]["trend"][0]

    python = json.loads(presentlib_rs.compile_request(request.decode()))
    for host in hosts:
        report = (
            python
            if host == "python"
            else json.loads((outputs / host / path.name).read_bytes())
        )
        actual = normalize(report, name, host)
        assert report["diagnostics"] == expected["diagnostics"], (
            name,
            host,
            report["diagnostics"],
            expected["diagnostics"],
        )
        assert parts.keys() == actual.keys(), (name, host)
        if name == "bound":
            assert any(
                b"Auto title" in value
                for key, value in actual.items()
                if key.startswith("ppt/slides/slide") and key.endswith(".xml")
            )
        if "svgs" in expected:
            assert report["svgs"] == expected["svgs"], (name, host, "SVG")
        for part in parts:
            assert parts[part] == actual[part], (name, host, part)
        if "layout" in expected:
            for a, b in zip(
                expected["layout"]["slides"], report["layout"]["slides"], strict=True
            ):
                assert (a["width"], a["height"]) == (b["width"], b["height"])
                for left, right in zip(a["nodes"], b["nodes"], strict=True):
                    assert left["id"] == right["id"]
                    difference = max(
                        abs(left[k] - right[k]) for k in ("x", "y", "width", "height")
                    )
                    maximum = max(maximum, difference)
                    assert difference <= 0.5, (name, host, left, right)
assert geometry["hello"] == geometry["equivalent"], (
    geometry["hello"],
    geometry["equivalent"],
)
for host in ["rust", *hosts]:
    with (
        zipfile.ZipFile(outputs / host / "hello.pptx") as obj,
        zipfile.ZipFile(outputs / host / "equivalent.pptx") as html,
    ):
        for part in [
            "ppt/slides/slide1.xml",
            "ppt/presentation.xml",
            "ppt/slides/_rels/slide1.xml.rels",
        ]:
            assert ET.canonicalize(obj.read(part)) == ET.canonicalize(
                html.read(part)
            ), (host, part)
print(
    f"{len(names)} requests across {', '.join(['rust', *hosts])}. Max layout delta {maximum} pt."
)
