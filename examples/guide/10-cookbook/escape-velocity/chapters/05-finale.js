// Finale: seventy years in numbers, then the credits roll.

// ---------------------------------------------------------------------------------------------
// F.1 · The stat wall reads left to right in caption order; the machines line up first.
// ---------------------------------------------------------------------------------------------
const FIN_GRID = { x: 60, y: 122, colW: 172, rowH: 88, cols: 5 };
const finStats = memo(function () {
  return stats("finale").map((s, i) => Object.assign({}, s, {
    x: FIN_GRID.x + (i % FIN_GRID.cols) * FIN_GRID.colW,
    y: FIN_GRID.y + Math.floor(i / FIN_GRID.cols) * FIN_GRID.rowH,
  }));
});

const FIN_ROW = { x: 62, slot: 76, t0: 500, step: 170 };
function finArt(key) {
  if (key === "saturnV") return A.saturnV("#ffffff");
  if (key === "shuttle") return A.shuttle("#ffffff");
  if (key === "iss") return A.station("iss", "#ffffff");
  if (key === "rover") return A.rover(1, true, "#ffffff");
  return A[key];
}
const finCraft = memo(function () {
  return data("finCraft").map((c, i) => {
    const art = finArt(c.art);
    const pulse = c.pulse ? loop("emphasis-pulse", cue("finale", c.pulse[0]) + c.pulse[1], 700, 1, sfx("ting-" + (1 + (i % 3)))) : [];
    return Object.assign({}, c, {
      x: FIN_ROW.x + i * FIN_ROW.slot, vb: art.vb, svg: art.svg,
      seq: seq(enter(FIN_ROW.t0 + i * FIN_ROW.step, "rise-up", 700), pulse),
    });
  });
});

// ---------------------------------------------------------------------------------------------
// F.2 · Credits. Every block rides PowerPoint's Credits entrance, which starts one slide height
// below the block's place and ends one slide height above it. All blocks share one place, so a
// block whose delay trails the previous one by (height + gap) / speed follows it up the screen
// like one continuous roll. Heights are estimated from text length; strict lint catches a block
// that grows past the slide.
// ---------------------------------------------------------------------------------------------
const FIN_ROLL = { top: 40, speed: 0.09, gap: 44, t0: 1900, titleH: 122, photoW: 330, sourceW: 466, line: 10, itemGap: 3 };
function finRollMs() { return Math.round(1080 / FIN_ROLL.speed); }
function finLines(text, width) { return Math.max(1, Math.ceil(text.length * 8 * 0.5 / width)); }
function finColH(items, width) {
  return items.reduce((h, t) => h + finLines(t, width) * FIN_ROLL.line + FIN_ROLL.itemGap, 15);
}
// Chapter blocks list the photographs and the sources their scenes cite, in screening order.
const finChapters = memo(function () {
  const seen = {};
  return Object.keys(FILM.chapters).map((key) => {
    const sources = [];
    FILM.beats.filter((b) => b.chapter === key).forEach((b) => (b.sources || []).forEach((k) => {
      if (seen[k]) return;
      if (!FILM.sources[k]) throw new Error("beat " + b.id + " cites unknown source " + k);
      seen[k] = true;
      sources.push(FILM.sources[k]);
    }));
    const photos = FILM.credits.filter((c) => c.chapter === key)
      .map((c) => ({ title: c.title, by: c.credit + " · " + c.id }));
    const h = 18 + Math.max(finColH(photos.map((p) => p.title + " · " + p.by), FIN_ROLL.photoW), finColH(sources, FIN_ROLL.sourceW));
    return { key, label: FILM.chapters[key], photos, photoHead: photos.length ? ["PHOTOGRAPHS"] : [], sources, h };
  }).filter((c) => c.sources.length || c.photos.length);
});
const finRoll = memo(function () {
  const D = finRollMs();
  const roll = (t) => enter(t, "credits", D);
  let t = FIN_ROLL.t0;
  const title = { seq: roll(t) };
  let prevH = FIN_ROLL.titleH;
  const blocks = finChapters().map((c) => {
    t += (prevH + FIN_ROLL.gap) / FIN_ROLL.speed;
    prevH = c.h;
    return Object.assign({}, c, { seq: roll(t) });
  });
  // The end card fades in once the last block has climbed above it.
  const endAt = Math.round(t + (FIN_ROLL.top + prevH + 540 - 140) / FIN_ROLL.speed);
  return { title, blocks, endAt, endSeq: enter(endAt, "fade", 1200, sfx("shimmer")), earthSeq: seq(enter(endAt - 300, "fade-zoom", 1400), [fx("emphasis-grow-shrink", endAt + 1100, 5200, { options: { amount: 116 } })]) };
});
// The closing line waits for the roll, so the credits beat's narration lead is set from it.
beat("credits").lead = finRoll().endAt + 700;
