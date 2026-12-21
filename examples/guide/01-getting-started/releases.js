// Release figures for deck.html, deck-dark.html and absolute-positions.html.
// data/releases.json counts the top-level CHANGELOG.md entries of each version and records the
// git tag times; fetch_data.py regenerates it. Every number on the slides is computed here.

const DATA = loadJSON("data/releases.json");
const DAY_MS = 24 * 60 * 60 * 1000;
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

function check(ok, what) {
  if (!ok) throw new Error("data/releases.json does not reconcile: " + what);
}
const sum = (xs) => xs.reduce((a, b) => a + b, 0);
// "9\u00a0Dec": a no-break space keeps the day and month on one line.
const day = (iso) => Number(iso.slice(8, 10)) + "\u00a0" + MONTHS[Number(iso.slice(5, 7)) - 1];
const percent = (part, whole) => Math.round((part / whole) * 100) + "%";

// One entry per tag. CHANGELOG.md records 0.2.1 as a development snapshot that shipped in
// v0.3.0, so an untagged version is folded into the next tagged one, and its note must say so.
const releases = [];
let pending = [];
for (const v of DATA.releases) {
  check(sum(DATA.kinds.map((k) => v.entries[k])) > 0, v.version + " has changelog entries");
  if (!v.tag) {
    pending.push(v);
    continue;
  }
  check(v.tagged.slice(0, 10) === v.date, v.tag + " is tagged on its changelog date");
  pending.forEach((p) => check(p.note.includes(v.tag), p.version + " is folded into " + v.tag));
  const parts = pending.concat([v]);
  const count = (kind) => sum(parts.map((p) => p.entries[kind]));
  releases.push({
    tag: v.tag, date: v.date, day: day(v.date), time: new Date(v.tagged).getTime(),
    added: count("Added"), changed: count("Changed"), fixed: count("Fixed"),
    other: count("Security") + count("Breaking Changes"), breaking: count("Breaking Changes"),
  });
  pending = [];
}
check(pending.length === 0, "every version reaches a tag");
releases.forEach((r) => (r.total = r.added + r.changed + r.fixed + r.other));
releases.forEach((r, i) => check(i === 0 || r.time > releases[i - 1].time, r.tag + " follows the tag before it"));

const first = releases[0];
const last = releases[releases.length - 1];
const totals = { added: 0, changed: 0, fixed: 0, other: 0, breaking: 0, total: 0 };
releases.forEach((r) => Object.keys(totals).forEach((k) => (totals[k] += r[k])));
const allEntries = sum(DATA.releases.map((v) => sum(DATA.kinds.map((k) => v.entries[k]))));
check(totals.total === allEntries, "release totals add up to every changelog entry");

// Gaps between consecutive tags, in days.
const gaps = releases.slice(1).map((r, i) => ({ from: releases[i].tag, to: r.tag, days: (r.time - releases[i].time) / DAY_MS }));
const sortedGaps = gaps.map((g) => g.days).sort((a, b) => a - b);
const medianGap = sortedGaps.length % 2
  ? sortedGaps[(sortedGaps.length - 1) / 2]
  : (sortedGaps[sortedGaps.length / 2 - 1] + sortedGaps[sortedGaps.length / 2]) / 2;
const longest = gaps.reduce((a, b) => (b.days > a.days ? b : a));
const calendarDays = Math.round((Date.parse(last.date) - Date.parse(first.date)) / DAY_MS) + 1;

const biggest = releases.reduce((a, b) => (b.total > a.total ? b : a));
const lastBreaking = releases.filter((r) => r.breaking > 0).pop();
const sinceBreaking = releases.length - 1 - releases.indexOf(lastBreaking);
const everyAdded = releases.every((r) => r.added > 0);

// Title slide: one column per release, its height proportional to the release's entries.
const BAR_MAX = 150;
releases.forEach((r) => (r.bar = Math.round((r.total / biggest.total) * BAR_MAX)));
const headline = `${releases.length} releases in ${calendarDays} days`;
const lead = `presentlib went from ${first.tag} on ${day(first.date)} to ${last.tag} on ${day(last.date)} ` +
  `2026. Each column is one release, sized by its changelog entries.`;
const source = `Source: presentlib CHANGELOG.md and git tags, read ${day(DATA.retrieved)} ${DATA.retrieved.slice(0, 4)}. ` +
  `0.2.1 shipped inside v0.3.0 and is counted there.`;

// Second slide: six stat cards, each with a value, a change, context and a source.
const title = `${biggest.tag} was the biggest release so far`;
const cards = [
  { label: "Releases shipped", value: String(releases.length),
    change: `plus ${DATA.candidates.length} release candidates`,
    context: `${first.tag} on ${first.day} to ${last.tag} on ${last.day}`, source: "Source: git tags" },
  { label: "Release cadence", value: medianGap.toFixed(1) + " days",
    change: `median of ${gaps.length} gaps`,
    context: `The longest was ${longest.days.toFixed(1)} days, from ${longest.from} to ${longest.to}`, source: "Source: git tag times" },
  { label: "Changelog entries", value: String(totals.total),
    change: `${biggest.total} in ${biggest.tag}, the most`,
    context: "Counted as top-level entries under each release heading", source: "Source: CHANGELOG.md" },
  { label: "Added", value: String(totals.added),
    change: `${last.added} in ${last.tag}`,
    context: `${percent(totals.added, totals.total)} of all entries${everyAdded ? "; every release added features" : ""}`,
    source: "Source: CHANGELOG.md" },
  { label: "Fixed", value: String(totals.fixed),
    change: `${last.fixed} in ${last.tag}`,
    context: `${percent(last.fixed, totals.fixed)} of all fixes landed in the latest release`, source: "Source: CHANGELOG.md" },
  { label: "Breaking changes", value: String(totals.breaking),
    change: `none in the last ${sinceBreaking} releases`,
    context: `The last one shipped in ${lastBreaking.tag}`, source: "Source: CHANGELOG.md" },
];
