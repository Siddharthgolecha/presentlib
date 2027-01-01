"""Characterization tests for the Markdown subset converter."""

from __future__ import annotations

import unittest
from typing import Any

from presentlib._codec import SerializeContext
from presentlib._markdown import render_markdown


def _encode(source: str, **kwargs: Any) -> list[dict[str, Any]]:
    ctx = SerializeContext(set())
    return [element._encode(ctx) for element in render_markdown(source, **kwargs)]


def _kinds(source: str) -> list[str]:
    return [node["kind"] for node in _encode(source)]


class MarkdownBlockTests(unittest.TestCase):
    def test_empty_and_blank_sources_render_nothing(self) -> None:
        self.assertEqual(_encode(""), [])
        self.assertEqual(_encode("\n\n   \n"), [])

    def test_headings_levels_one_to_six(self) -> None:
        for level in range(1, 7):
            with self.subTest(level=level):
                self.assertEqual(
                    _encode(f"{'#' * level} Title"),
                    [{"kind": f"h{level}", "id": f"h{level}-1", "text": "Title"}],
                )

    def test_seven_hashes_is_a_paragraph(self) -> None:
        self.assertEqual(
            _encode("####### Title"),
            [{"kind": "p", "id": "p-1", "text": "####### Title"}],
        )

    def test_hash_without_space_is_a_paragraph(self) -> None:
        self.assertEqual(_kinds("#Title"), ["p"])

    def test_heading_with_inline_markup(self) -> None:
        self.assertEqual(
            _encode("# Hi **b**"),
            [
                {
                    "kind": "h1",
                    "id": "h1-1",
                    "children": [
                        {"kind": "text", "id": "text-2", "text": "Hi "},
                        {"kind": "b", "id": "b-3", "text": "b"},
                    ],
                }
            ],
        )

    def test_multi_line_paragraph_is_joined_with_spaces(self) -> None:
        self.assertEqual(
            _encode("first line\n  second line\nthird line"),
            [{"kind": "p", "id": "p-1", "text": "first line second line third line"}],
        )

    def test_blank_line_separates_paragraphs(self) -> None:
        self.assertEqual(
            _encode("one\n\n\ntwo"),
            [
                {"kind": "p", "id": "p-1", "text": "one"},
                {"kind": "p", "id": "p-2", "text": "two"},
            ],
        )

    def test_paragraph_is_terminated_by_every_block_start(self) -> None:
        cases = {
            "heading": ("# H", "h1"),
            "bullet": ("- item", "ul"),
            "star bullet": ("* item", "ul"),
            "numbered": ("1. item", "ol"),
            "rule": ("---", "divider"),
            "fence": ("```", "codeblock"),
        }
        for name, (block, kind) in cases.items():
            with self.subTest(name=name):
                self.assertEqual(_kinds(f"para\n{block}"), ["p", kind])

    def test_unordered_list(self) -> None:
        self.assertEqual(
            _encode("- x\n* y\n  - z"),
            [
                {
                    "kind": "ul",
                    "id": "ul-1",
                    "children": [
                        {"kind": "li", "id": "li-2", "text": "x"},
                        {"kind": "li", "id": "li-3", "text": "y"},
                        {"kind": "li", "id": "li-4", "text": "z"},
                    ],
                }
            ],
        )

    def test_ordered_list(self) -> None:
        self.assertEqual(
            _encode("1. a\n2. b\n10. c"),
            [
                {
                    "kind": "ol",
                    "id": "ol-1",
                    "children": [
                        {"kind": "li", "id": "li-2", "text": "a"},
                        {"kind": "li", "id": "li-3", "text": "b"},
                        {"kind": "li", "id": "li-4", "text": "c"},
                    ],
                }
            ],
        )

    def test_list_item_with_inline_markup(self) -> None:
        self.assertEqual(
            _encode("- *em* tail"),
            [
                {
                    "kind": "ul",
                    "id": "ul-1",
                    "children": [
                        {
                            "kind": "li",
                            "id": "li-2",
                            "children": [
                                {"kind": "i", "id": "i-3", "text": "em"},
                                {"kind": "text", "id": "text-4", "text": " tail"},
                            ],
                        }
                    ],
                }
            ],
        )

    def test_adjacent_bullet_and_numbered_lists_stay_separate(self) -> None:
        self.assertEqual(_kinds("- a\n1. b\n- c"), ["ul", "ol", "ul"])

    def test_list_run_ends_at_blank_line(self) -> None:
        self.assertEqual(_kinds("- a\n\n- b"), ["ul", "ul"])

    def test_list_run_ends_at_non_list_line(self) -> None:
        self.assertEqual(_kinds("- a\nplain"), ["ul", "p"])

    def test_horizontal_rule(self) -> None:
        self.assertEqual(
            _encode("---\n-----  \n"),
            [
                {"kind": "divider", "id": "divider-1"},
                {"kind": "divider", "id": "divider-2"},
            ],
        )

    def test_two_dashes_is_a_paragraph(self) -> None:
        self.assertEqual(_kinds("--"), ["p"])

    def test_fenced_code_with_language(self) -> None:
        self.assertEqual(
            _encode("```py\ncode\n  indented\n```"),
            [
                {
                    "kind": "codeblock",
                    "id": "codeblock-1",
                    "attrs": {"lang": "py"},
                    "text": "code\n  indented",
                }
            ],
        )

    def test_fenced_code_without_language(self) -> None:
        self.assertEqual(
            _encode("```\nraw\n```"),
            [{"kind": "codeblock", "id": "codeblock-1", "text": "raw"}],
        )

    def test_fenced_code_keeps_block_syntax_and_blank_lines_verbatim(self) -> None:
        self.assertEqual(
            _encode("```\n# not heading\n\n- not list\n```"),
            [
                {
                    "kind": "codeblock",
                    "id": "codeblock-1",
                    "text": "# not heading\n\n- not list",
                }
            ],
        )

    def test_empty_fenced_code(self) -> None:
        self.assertEqual(
            _encode("```\n```"),
            [{"kind": "codeblock", "id": "codeblock-1", "text": ""}],
        )

    def test_unclosed_fence_consumes_rest_of_source(self) -> None:
        self.assertEqual(
            _encode("```\nunclosed\nx"),
            [{"kind": "codeblock", "id": "codeblock-1", "text": "unclosed\nx"}],
        )

    def test_block_after_fence_is_parsed_normally(self) -> None:
        self.assertEqual(_kinds("```\nx\n```\nafter"), ["codeblock", "p"])

    def test_source_is_dedented(self) -> None:
        self.assertEqual(
            _encode("\n    # T\n    body\n"),
            [
                {"kind": "h1", "id": "h1-1", "text": "T"},
                {"kind": "p", "id": "p-2", "text": "body"},
            ],
        )

    def test_mixed_document_order(self) -> None:
        source = "# T\npara\n\n- a\n- b\n\n1. c\n\n---\n```py\nx\n```\nend"
        self.assertEqual(
            _kinds(source), ["h1", "p", "ul", "ol", "divider", "codeblock", "p"]
        )


class MarkdownInlineTests(unittest.TestCase):
    def test_bold_italic_code_and_link(self) -> None:
        self.assertEqual(
            _encode("para **b** *i* `c` [l](http://u) tail"),
            [
                {
                    "kind": "p",
                    "id": "p-1",
                    "children": [
                        {"kind": "text", "id": "text-2", "text": "para "},
                        {"kind": "b", "id": "b-3", "text": "b"},
                        {"kind": "text", "id": "text-4", "text": " "},
                        {"kind": "i", "id": "i-5", "text": "i"},
                        {"kind": "text", "id": "text-6", "text": " "},
                        {"kind": "code", "id": "code-7", "text": "c"},
                        {"kind": "text", "id": "text-8", "text": " "},
                        {
                            "kind": "a",
                            "id": "a-9",
                            "attrs": {"href": "http://u"},
                            "text": "l",
                        },
                        {"kind": "text", "id": "text-10", "text": " tail"},
                    ],
                }
            ],
        )

    def test_inline_markup_across_joined_lines(self) -> None:
        self.assertEqual(
            _encode("**a\nb**"),
            [
                {
                    "kind": "p",
                    "id": "p-1",
                    "children": [{"kind": "b", "id": "b-2", "text": "a b"}],
                }
            ],
        )

    def test_unmatched_markers_stay_plain_text(self) -> None:
        self.assertEqual(
            _encode("a * b ` c"),
            [{"kind": "p", "id": "p-1", "text": "a * b ` c"}],
        )


class MarkdownKwargsTests(unittest.TestCase):
    def test_kwargs_are_forwarded_to_each_block_element(self) -> None:
        source = "# H\npara\n\n- a\n\n1. b\n\n---\n```\nx\n```"
        nodes = _encode(source, classes="c")
        self.assertEqual(
            [node["kind"] for node in nodes],
            ["h1", "p", "ul", "ol", "divider", "codeblock"],
        )
        for node in nodes:
            with self.subTest(kind=node["kind"]):
                self.assertEqual(node["attrs"], {"class": "c"})

    def test_kwargs_are_not_forwarded_to_inline_nodes_or_list_items(self) -> None:
        nodes = _encode("- **b**", classes="c")
        (list_node,) = nodes
        self.assertEqual(list_node["attrs"], {"class": "c"})
        (item,) = list_node["children"]
        self.assertNotIn("attrs", item)
        self.assertNotIn("attrs", item["children"][0])

    def test_each_block_gets_an_independent_element(self) -> None:
        elements = render_markdown("a\n\nb", classes="c")
        self.assertEqual(len(elements), 2)
        self.assertIsNot(elements[0], elements[1])


if __name__ == "__main__":
    unittest.main()
