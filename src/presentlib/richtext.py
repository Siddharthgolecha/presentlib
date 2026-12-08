"""Tiny inline markup for rich text.

Supported syntax (all nestable)::

    **bold**   *italic*   [link text](https://url)
    {primary:coloured text}   {#FA4D56:hex coloured}
    x^{2}  (superscript)   H_{2}O  (subscript)
    \\*  escapes a markup character
    a newline starts a new paragraph

Text may also be given as a list of explicit run dicts, e.g.
``[{"text": "88.8%", "bold": true, "color": "primary"}, " positive"]``.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, replace
from typing import Callable, Optional


@dataclass(frozen=True)
class Run:
    text: str
    bold: Optional[bool] = None
    italic: Optional[bool] = None
    color: Optional[str] = None
    link: Optional[str] = None
    baseline: Optional[str] = None  # "super" | "sub"
    size: Optional[float] = None
    underline: Optional[bool] = None
    weight: Optional[str] = None

    def same_style(self, o: "Run") -> bool:
        return (self.bold, self.italic, self.color, self.link, self.baseline, self.size, self.underline, self.weight) == (
            o.bold, o.italic, o.color, o.link, o.baseline, o.size, o.underline, o.weight)


Paragraph = list[Run]
_LINK = re.compile(r"\[([^\]]*)\]\(([^)\s]+)\)")
_COLOR = re.compile(r"\{(#?[A-Za-z0-9_]+):")


def _match_brace(s: str, start: int) -> int:
    """Index of the '}' matching the '{' just before ``start``; -1 if none."""
    depth = 1
    i = start
    while i < len(s):
        c = s[i]
        if c == "\\":
            i += 2
            continue
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
            if depth == 0:
                return i
        i += 1
    return -1


def _find_close(s: str, marker: str, start: int) -> int:
    i = start
    while i < len(s):
        if s[i] == "\\":
            i += 2
            continue
        if s.startswith(marker, i):
            if marker == "*" and s.startswith("**", i):
                # skip over a nested bold span
                j = _find_close(s, "**", i + 2)
                if j < 0:
                    return -1
                i = j + 2
                continue
            return i
        i += 1
    return -1


def parse_inline(s: str, style: Run, is_color: Callable[[str], bool]) -> list[Run]:
    out: list[Run] = []
    buf: list[str] = []

    def flush():
        if buf:
            out.append(replace(style, text="".join(buf)))
            buf.clear()

    i = 0
    while i < len(s):
        c = s[i]
        if c == "\\" and i + 1 < len(s):
            buf.append(s[i + 1])
            i += 2
            continue
        if s.startswith("**", i):
            j = _find_close(s, "**", i + 2)
            if j > i + 2:
                flush()
                out += parse_inline(s[i + 2 : j], replace(style, bold=True), is_color)
                i = j + 2
                continue
        if c == "*" and i + 1 < len(s) and not s[i + 1].isspace():
            j = _find_close(s, "*", i + 1)
            if j > i + 1 and not s[j - 1].isspace():
                flush()
                out += parse_inline(s[i + 1 : j], replace(style, italic=True), is_color)
                i = j + 1
                continue
        if c == "[":
            m = _LINK.match(s, i)
            if m:
                flush()
                out += parse_inline(m.group(1), replace(style, link=m.group(2)), is_color)
                i = m.end()
                continue
        if c == "{":
            m = _COLOR.match(s, i)
            if m and is_color(m.group(1)):
                j = _match_brace(s, m.end())
                if j > 0:
                    flush()
                    out += parse_inline(s[m.end() : j], replace(style, color=m.group(1)), is_color)
                    i = j + 1
                    continue
        if c in "^_" and s.startswith("{", i + 1):
            j = _match_brace(s, i + 2)
            if j > 0:
                flush()
                out += parse_inline(s[i + 2 : j], replace(style, baseline="super" if c == "^" else "sub"), is_color)
                i = j + 1
                continue
        buf.append(c)
        i += 1
    flush()
    return out


def _merge(runs: list[Run]) -> list[Run]:
    merged: list[Run] = []
    for r in runs:
        if not r.text:
            continue
        if merged and merged[-1].same_style(r):
            merged[-1] = replace(merged[-1], text=merged[-1].text + r.text)
        else:
            merged.append(r)
    return merged


def parse(text, is_color: Callable[[str], bool] = lambda _: False, markup: bool = True) -> list[Paragraph]:
    """Parse text (markup string or list of runs) into paragraphs of runs."""
    if isinstance(text, (int, float)):
        text = str(text)
    if isinstance(text, str):
        paras = text.split("\n")
        if not markup:
            return [[Run(p)] if p else [] for p in paras]
        return [_merge(parse_inline(p, Run(""), is_color)) for p in paras]
    # list of runs / strings
    paragraphs: list[Paragraph] = [[]]
    for item in text:
        if isinstance(item, str):
            sub = parse(item, is_color, markup)
            paragraphs[-1].extend(sub[0])
            for p in sub[1:]:
                paragraphs.append(list(p))
            continue
        d = dict(item)
        t = str(d.pop("text", ""))
        parts = t.split("\n")
        for k, part in enumerate(parts):
            if k:
                paragraphs.append([])
            if part:
                paragraphs[-1].append(Run(part, **d))
    return [_merge(p) for p in paragraphs]


def plain(text) -> str:
    return "\n".join("".join(r.text for r in p) for p in parse(text))
