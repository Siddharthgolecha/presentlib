"""Zero-dependency safe Markdown subset converter emitting PresentLib elements."""

from __future__ import annotations

import re
import textwrap
from typing import Any

from ._elements import (
    Bold,
    BulletList,
    CodeBlock,
    Divider,
    Element,
    Heading,
    InlineCode,
    Italic,
    Link,
    ListItem,
    NumberedList,
    Paragraph,
    TextRun,
)

_INLINE_RE = re.compile(
    r"(\*\*(?P<bold>.+?)\*\*"
    r"|\*(?P<italic>.+?)\*"
    r"|`(?P<code>[^`]+)`"
    r"|\[(?P<label>[^\]]+)\]\((?P<href>[^)]+)\))"
)
_HEADING_RE = re.compile(r"^(#{1,6})\s+(.*)$")
_UL_RE = re.compile(r"^[-*]\s+(.*)$")
_OL_RE = re.compile(r"^\d+\.\s+(.*)$")
_HR_RE = re.compile(r"^-{3,}\s*$")
_FENCE_RE = re.compile(r"^```(\w*)\s*$")


def _parse_inline(text: str) -> list[Element]:
    nodes: list[Element] = []
    pos = 0
    for match in _INLINE_RE.finditer(text):
        if match.start() > pos:
            nodes.append(TextRun(text[pos : match.start()]))
        if match.group("bold") is not None:
            nodes.append(Bold(match.group("bold"), _attach=False))
        elif match.group("italic") is not None:
            nodes.append(Italic(match.group("italic"), _attach=False))
        elif match.group("code") is not None:
            nodes.append(InlineCode(match.group("code"), _attach=False))
        elif match.group("label") is not None:
            nodes.append(
                Link(match.group("label"), href=match.group("href"), _attach=False)
            )
        pos = match.end()
    if pos < len(text):
        nodes.append(TextRun(text[pos:]))
    return nodes


def render_markdown(source: str, **kwargs: Any) -> list[Element]:
    """Parse dedented Markdown into real PresentLib elements in the active container.

    Supports headings (``#``–``######``), paragraphs, unordered/ordered lists,
    fenced code blocks, horizontal rules (``---``), and inline ``**bold**``,
    ``*italic*``, `` `code` ``, and ``[label](url)``.
    """
    lines = textwrap.dedent(source).strip("\n").splitlines()
    emitted: list[Element] = []
    idx = 0
    while idx < len(lines):
        raw = lines[idx]
        stripped = raw.strip()
        if not stripped:
            idx += 1
            continue

        fence = _FENCE_RE.match(stripped)
        if fence:
            lang = fence.group(1) or None
            idx += 1
            code_lines: list[str] = []
            while idx < len(lines) and not lines[idx].strip().startswith("```"):
                code_lines.append(lines[idx])
                idx += 1
            idx += 1  # consume closing fence
            emitted.append(CodeBlock("\n".join(code_lines), lang=lang, **kwargs))
            continue

        if _HR_RE.match(stripped):
            emitted.append(Divider(**kwargs))
            idx += 1
            continue

        heading = _HEADING_RE.match(stripped)
        if heading:
            level = len(heading.group(1))
            inlines = _parse_inline(heading.group(2).strip())
            emitted.append(Heading(*inlines, level=level, **kwargs))
            idx += 1
            continue

        if _UL_RE.match(stripped):
            items: list[Element] = []
            while idx < len(lines):
                m = _UL_RE.match(lines[idx].strip())
                if not m:
                    break
                items.append(ListItem(*_parse_inline(m.group(1).strip()), _attach=False))
                idx += 1
            emitted.append(BulletList(*items, **kwargs))
            continue

        if _OL_RE.match(stripped):
            items = []
            while idx < len(lines):
                m = _OL_RE.match(lines[idx].strip())
                if not m:
                    break
                items.append(ListItem(*_parse_inline(m.group(1).strip()), _attach=False))
                idx += 1
            emitted.append(NumberedList(*items, **kwargs))
            continue

        para_lines = [stripped]
        idx += 1
        while idx < len(lines):
            nxt = lines[idx].strip()
            if (
                not nxt
                or _HEADING_RE.match(nxt)
                or _UL_RE.match(nxt)
                or _OL_RE.match(nxt)
                or _HR_RE.match(nxt)
                or _FENCE_RE.match(nxt)
            ):
                break
            para_lines.append(nxt)
            idx += 1
        emitted.append(Paragraph(*_parse_inline(" ".join(para_lines)), **kwargs))

    return emitted
