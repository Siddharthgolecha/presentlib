#!/usr/bin/env python3
"""Derive data/gmpp-2026.csv from the NISTA Major Projects Annual Report 2025-26 data.

Input: NISTA_Major_Projects_Annual_Report_2025-2026_Data.csv, published on GOV.UK under the Open
Government Licence v3.0 (see ../SOURCES.md for the URL). Download it yourself; this script never
touches the network. Standard library only.

Usage: python3 -I tools/derive-gmpp.py SOURCE.csv data/gmpp-2026.csv

One output row per project, in the source order:

  id            Major Projects ID, as published
  project       project name; names published in capitals are set in title case
  department    department acronym, as published
  category      Annual Report category
  rating        Red, Amber or Green; Exempt when no rating is published
  assessed_by   NISTA when the rating is NISTA's, SRO when it is the senior responsible owner's
  wlc_m         whole-life cost in GBP million, 2024/25 prices; empty when not published
  start, end    ISO dates; for a Low/Mid/High range the Mid date (else High, else Low)
"""
import csv
import re
import sys

RAG = {"RED": "Red", "AMBER": "Amber", "GREEN": "Green"}
NISTA = "IPA Delivery Confidence Assessment"  # the column keeps its pre-2025 name
SRO = "SRO Delivery Confidence Assessment"
WLC = "Whole Life Cost (£m, Presented in 2024/25 Real Prices)"
SMALL = {"AND", "OF", "THE", "TO", "FOR", "IN", "ON", "AT"}
KEEP = {"UK", "HMRC", "AUKUS", "MBT", "SIXEP", "MODNET"}


def title_word(word, first):
    if word in KEEP or any(ch.isdigit() for ch in word) and not re.fullmatch(r"\d+(ST|ND|RD|TH)", word):
        return word
    if not first and word in SMALL:
        return word.lower()
    return "-".join(part[:1] + part[1:].lower() for part in word.split("-"))


def project_name(name):
    name = " ".join(name.split())
    if name != name.upper():
        return name
    out, in_parens = [], False
    for i, word in enumerate(name.split(" ")):
        if word.startswith("("):
            in_parens = True
        out.append(word if in_parens else title_word(word, i == 0))
        if word.endswith(")"):
            in_parens = False
    return " ".join(out)


def iso(date):
    match = re.fullmatch(r"(\d{2})/(\d{2})/(\d{4})", date.strip())
    return f"{match[3]}-{match[2]}-{match[1]}" if match else ""


def schedule_date(text):
    text = text.strip()
    if "Low:" in text or "Mid:" in text or "High:" in text:
        points = dict(re.findall(r"(Low|Mid|High):\s*(\d{2}/\d{2}/\d{4})", text))
        for key in ("Mid", "High", "Low"):
            if key in points:
                return iso(points[key])
        return ""
    return iso(text)


def cost(text):
    value = text.replace(",", "").strip()
    return value if re.fullmatch(r"\d+(\.\d+)?", value) else ""


def derive(row):
    nista, sro = row[NISTA].strip().upper(), row[SRO].strip().upper()
    if nista in RAG:
        rating, by = RAG[nista], "NISTA"
    elif sro in RAG:
        rating, by = RAG[sro], "SRO"
    else:
        rating, by = "Exempt", ""
    return {
        "id": row["Major Projects ID"].strip(),
        "project": project_name(row["Project Name"]),
        "department": row["Department"].strip(),
        "category": row["Annual Report Category"].strip(),
        "rating": rating,
        "assessed_by": by,
        "wlc_m": cost(row[WLC]),
        "start": schedule_date(row["Start Date"]),
        "end": schedule_date(row["End Date"]),
    }


def main(src, dst):
    with open(src, newline="", encoding="utf-8-sig") as f:
        rows = [derive(row) for row in csv.DictReader(f)]
    with open(dst, "w", newline="", encoding="utf-8") as f:
        writer = csv.DictWriter(f, fieldnames=list(rows[0]), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    print(f"wrote {dst}: {len(rows)} projects")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2])
