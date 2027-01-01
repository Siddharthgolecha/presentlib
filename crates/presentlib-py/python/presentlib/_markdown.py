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


def _starts_new_block(stripped: str) -> bool:
    """Whether a stripped line begins a non-paragraph block (or is blank)."""
    return (
        not stripped
        or bool(_HEADING_RE.match(stripped))
        or bool(_UL_RE.match(stripped))
        or bool(_OL_RE.match(stripped))
        or bool(_HR_RE.match(stripped))
        or bool(_FENCE_RE.match(stripped))
    )


def _parse_fenced_code(
    lines: list[str], idx: int, fence: re.Match[str], kwargs: dict[str, Any]
) -> tuple[Element, int]:
    lang = fence.group(1) or None
    idx += 1
    code_lines: list[str] = []
    while idx < len(lines) and not lines[idx].strip().startswith("```"):
        code_lines.append(lines[idx])
        idx += 1
    idx += 1  # consume closing fence
    return CodeBlock("\n".join(code_lines), lang=lang, **kwargs), idx


def _parse_rule(idx: int, kwargs: dict[str, Any]) -> tuple[Element, int]:
    return Divider(**kwargs), idx + 1


def _parse_heading(
    idx: int, heading: re.Match[str], kwargs: dict[str, Any]
) -> tuple[Element, int]:
    level = len(heading.group(1))
    inlines = _parse_inline(heading.group(2).strip())
    return Heading(*inlines, level=level, **kwargs), idx + 1


def _parse_list(
    lines: list[str],
    idx: int,
    item_re: re.Pattern[str],
    list_cls: type[BulletList | NumberedList],
    kwargs: dict[str, Any],
) -> tuple[Element, int]:
    items: list[Element] = []
    while idx < len(lines):
        match = item_re.match(lines[idx].strip())
        if not match:
            break
        items.append(ListItem(*_parse_inline(match.group(1).strip()), _attach=False))
        idx += 1
    return list_cls(*items, **kwargs), idx


def _parse_paragraph(
    lines: list[str], idx: int, kwargs: dict[str, Any]
) -> tuple[Element, int]:
    para_lines = [lines[idx].strip()]
    idx += 1
    while idx < len(lines) and not _starts_new_block(lines[idx].strip()):
        para_lines.append(lines[idx].strip())
        idx += 1
    return Paragraph(*_parse_inline(" ".join(para_lines)), **kwargs), idx


def _parse_block(lines: list[str], idx: int, kwargs: dict[str, Any]) -> tuple[Element, int]:
    """Parse the non-blank block starting at ``lines[idx]``; return it and the next index."""
    stripped = lines[idx].strip()
    if fence := _FENCE_RE.match(stripped):
        return _parse_fenced_code(lines, idx, fence, kwargs)
    if _HR_RE.match(stripped):
        return _parse_rule(idx, kwargs)
    if heading := _HEADING_RE.match(stripped):
        return _parse_heading(idx, heading, kwargs)
    if _UL_RE.match(stripped):
        return _parse_list(lines, idx, _UL_RE, BulletList, kwargs)
    if _OL_RE.match(stripped):
        return _parse_list(lines, idx, _OL_RE, NumberedList, kwargs)
    return _parse_paragraph(lines, idx, kwargs)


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
        if not lines[idx].strip():
            idx += 1
            continue
        element, idx = _parse_block(lines, idx, kwargs)
        emitted.append(element)
    return emitted
