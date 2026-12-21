"""Narration script for the annual review video: what each slide's voice-over says, as captions
show it. tokens() turns each display word into the words the voice reads, so caption cues can be
timed from the aligned speech."""
from __future__ import annotations

import re
import sys
from pathlib import Path

import paths  # noqa: E402,F401  (puts the film's tools on the path)
from narrate import cardinal, ordinal, year, ONES  # noqa: E402

# slide name -> (ms after the slide's content starts that the voice begins, display text)
SCRIPT = {
    "open": (500, "This is an independent review of Apple's fiscal 2026 results, built with presentlib from "
                  "the company's published financial statements. It is not an official Apple presentation, "
                  "and it is not affiliated with or endorsed by Apple."),
    "title": (300, "Here is Apple's fiscal year 2026, in review."),
    "cover": (600, "Fiscal 2026 ended on the 26th of September, and it was a record year. Net sales rose 15.1%, "
                   "to $478.8 billion, against growth of 6.4% the year before. Net income grew 18%, to $132.2 "
                   "billion, and diluted earnings per share rose 20.4%, to $8.98. Gross margin widened by almost "
                   "two points, to 48.8%, and operating cash flow climbed 30.2%, to $145.1 billion. Along the "
                   "bottom, iPhone brought in more than half of all sales, and Services another quarter."),
    "income": (600, "Here is how those sales became profit, reading from left to right. The five categories feed "
                    "products, at $355.5 billion, and services, at $123.3 billion, which together make net sales. "
                    "After the cost of sales, $233.6 billion was left as gross margin, or 48.8% of sales. "
                    "Operating expenses took $75.5 billion, including $45.8 billion for research and development, "
                    "which leaves operating income of $158.1 billion, a margin of 33%. After tax, at a rate of "
                    "17%, net income came to $132.2 billion, or 27.6% of sales."),
    "products": (600, "By category, iPhone did most of the work. Its sales rose 21.2%, to $254.1 billion, adding "
                      "$44.5 billion, or 71% of the year's growth. Services grew 13%, to $123.3 billion, and Mac "
                      "grew 12.5%, to $37.9 billion. Wearables and Home, and iPad, were both close to flat, each "
                      "down three tenths of a percent. In the September quarter alone, iPhone grew 17.5%, and Mac "
                      "almost 24%. The bar along the bottom is drawn to scale, starting from last year's $416.2 "
                      "billion and adding each category's change, $62.7 billion in all."),
    "trend": (600, "Over four years, net sales grew 24.9%, from $383.3 billion in fiscal 2023, and net income grew "
                   "36.3%. Most of that growth came in the latest year. On the right, each small chart has its own "
                   "scale. Net income dipped in fiscal 2024, then rose two years running. Gross margin climbed "
                   "every year, from 44.1% to 48.8%, and research and development rose to 9.6% of sales, its "
                   "highest share in the four years."),
    "regions": (600, "All five regions grew, and Greater China grew fastest, up 28% to $82.4 billion, after falling "
                     "3.8% the year before. Rest of Asia Pacific grew 18.3%, and Europe, which includes India, the "
                     "Middle East and Africa, grew 14.9%. The Americas grew 11.1%, and Japan 7.7%. The Americas "
                     "remain the largest segment, at $198.1 billion, or 41.4% of sales, which means 58.6% comes "
                     "from outside the Americas. On the map, a darker shade means faster growth, and the bar below "
                     "shows each segment's size."),
    "margins": (600, "Services earn about twice the margin of products. Of each product dollar, 39.3¢ was gross "
                     "margin, up from 36.8¢ a year earlier, while each services dollar kept 76.2¢. So services, at "
                     "a quarter of net sales, brought in two-fifths of gross margin. Out of every dollar of sales, "
                     "51.2¢ went to the cost of sales, 9.6¢ to research and development, 6.2¢ to selling, general "
                     "and administrative costs, and 5.7¢ to tax, leaving 27.6¢ of net income. The gross margin rate "
                     "has risen every year, from 44.1% in fiscal 2023 to 48.8%. In the September quarter it was "
                     "47.9%, including about one point from tariff refunds, according to Apple's results release."),
    "cash": (600, "Cash flow grew even faster than profit. Starting from net income, and adding back depreciation, "
                  "share-based pay and other non-cash items, gives $160 billion before working capital. Working "
                  "capital took $14.9 billion, which leaves operating cash flow of $145.1 billion, up 30.2%. Most "
                  "of it went back to shareholders, with $86.4 billion of share repurchases and $15.7 billion of "
                  "dividends, $102.1 billion in all. Apple also repaid $18.3 billion of debt, and spent $9 billion "
                  "on capital expenditure. Over four years, $411 billion has been returned to shareholders, and "
                  "this year the share count fell 1.6%, to 14.53 billion."),
    "balance": (600, "At year end, total assets were $404.5 billion, up 12.6%, and both columns are drawn to that "
                     "one scale. Cash and marketable securities came to $136.9 billion, against $80.1 billion of "
                     "debt, so net cash rose to $56.8 billion, from $33.8 billion a year earlier. Debt fell from "
                     "$98.7 billion, as $18.3 billion was repaid. Shareholders' equity reached $112.1 billion, and "
                     "retained earnings turned positive. Inventories are still small, at $14.5 billion, but that "
                     "is two and a half times last year's level."),
    "figures": (600, "This table holds the figures behind every chart, from fiscal 2023 to fiscal 2026, and each "
                     "sparkline shows a line's four-year shape on its own scale. Over three years, diluted earnings "
                     "per share rose 46%, from $6.13 to $8.98. Research and development grew 32.5% this year, "
                     "faster than any other line in the table, while share repurchases eased for a second year."),
    "sources": (600, "Every number in this review comes from Apple's published statements, including its "
                     "fourth-quarter results release of the 2nd of November 2026. Each value is computed when the "
                     "deck is built, and the build stops if the statements don't reconcile. Fiscal years end on "
                     "the last Saturday of September, and growth compares with the year before unless stated."),
    "close": (300, "Thank you for watching, and here is the takeaway. Services made 25.8% of fiscal 2026 sales, "
                   "but 40.2% of gross margin."),
    "end": (900, "This review was made with presentlib, from Apple's published statements."),
}

SAY = {"presentlib": "present lib"}


def decimal(text: str) -> str:
    whole, _, frac = text.partition(".")
    words = cardinal(int(whole))
    if frac:
        words += " point " + " ".join(ONES[int(d)] for d in frac)
    return words


def dollars_cents(text: str) -> str:
    whole, _, cents = text.partition(".")
    out = cardinal(int(whole)) + (" dollar" if whole == "1" else " dollars")
    if cents:
        out += " and " + cardinal(int(cents)) + " cents"
    return out


def tokens(text: str) -> list[tuple[str, str]]:
    """(display token, spoken words) for each whitespace token of the display text."""
    raw = text.split()
    out = []
    said_dollars = False  # after a slide's first amount, "billion" is enough
    for k, tok in enumerate(raw):
        m = re.fullmatch(r"([\"'(]?)(.*?)([.,;:!?)\"']*)", tok)
        lead, core, trail = m[1], m[2], m[3]
        nxt = raw[k + 1] if k + 1 < len(raw) else ""
        prev = raw[k - 1] if k else ""
        if core in SAY:
            say = SAY[core]
        elif re.fullmatch(r"\$\d+(\.\d+)?", core) and re.match(r"(billion|million)", nxt):
            say = decimal(core[1:])
        elif re.fullmatch(r"\$\d+\.\d\d", core):
            say = dollars_cents(core[1:])
        elif re.fullmatch(r"(billion|million)", core) and prev.startswith("$"):
            say = core if said_dollars else core + " dollars"
            said_dollars = True
        elif re.fullmatch(r"\d+(\.\d+)?%", core):
            say = decimal(core[:-1]) + " percent"
        elif re.fullmatch(r"\d+(\.\d+)?¢", core):
            say = decimal(core[:-1]) + " cents"
        elif re.fullmatch(r"(19|20)\d\d", core):
            say = year(int(core))
        elif re.fullmatch(r"\d+(st|nd|rd|th)", core):
            say = ordinal(int(core[:-2]))
        elif re.fullmatch(r"\d+(\.\d+)?", core):
            say = decimal(core)
        else:
            if re.search(r"\d|[$%¢&]", core):
                raise SystemExit(f"no spoken form for {tok!r}")
            say = core
        out.append((tok, lead + say + trail))
    return out


def spoken(text: str) -> str:
    return " ".join(s for _, s in tokens(text))


if __name__ == "__main__":
    total = 0
    for name, (_, text) in SCRIPT.items():
        say = spoken(text)
        total += len(say.split())
        print(f"[{name}] {say}\n")
    print(total, "spoken words")
