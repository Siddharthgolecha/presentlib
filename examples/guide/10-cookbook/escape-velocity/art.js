// Escape Velocity: flat vector artwork. Each entry returns { vb, svg } so a slide can write
// <svg viewBox="{{ A.x.vb }}">{{ A.x.svg }}</svg> and still own its class, size and morph-id.

function tag(name, attrs, inner) {
  const a = Object.keys(attrs).map((k) => k + '="' + attrs[k] + '"').join(" ");
  return inner === undefined ? "<" + name + " " + a + "/>" : "<" + name + " " + a + ">" + inner + "</" + name + ">";
}
function grad(id, stops, opts) {
  const o = opts || {};
  const s = stops.map(([off, c, op]) => tag("stop", op === undefined ? { offset: off, "stop-color": c } : { offset: off, "stop-color": c, "stop-opacity": op })).join("");
  return o.linear
    ? tag("linearGradient", { id, x1: o.x1 || 0, y1: o.y1 || 0, x2: o.x2 || 0, y2: o.y2 === undefined ? 1 : o.y2 }, s)
    : tag("radialGradient", { id, cx: o.cx || "50%", cy: o.cy || "50%", r: o.r || "50%" }, s);
}

export const A = {
  earth: {
    vb: "0 0 200 200",
    svg: "<defs>" + grad("ev-ocean", [[0, "#9be7ff"], [0.45, "#2f9be8"], [1, "#0a3a8c"]], { cx: "36%", cy: "32%", r: "75%" }) +
      grad("ev-night", [[0, "#020b26", 0], [0.62, "#020b26", 0], [1, "#020b26", 0.62]], { cx: "30%", cy: "28%", r: "92%" }) + "</defs>" +
      '<circle cx="100" cy="100" r="98" fill="url(#ev-ocean)"/>' +
      '<path d="M56 38 C70 30 88 34 92 46 C96 58 84 62 86 74 C88 88 74 96 70 110 C66 124 56 126 50 114 C44 100 50 90 42 80 C34 70 40 46 56 38 Z" fill="#7ee0a8"/>' +
      '<path d="M112 84 C126 78 146 82 150 96 C154 110 142 116 146 130 C150 146 136 164 122 160 C110 156 114 140 106 130 C98 120 98 90 112 84 Z" fill="#7ee0a8"/>' +
      '<path d="M120 30 C134 26 152 34 156 44 C146 46 136 52 124 48 C116 46 112 34 120 30 Z" fill="#b5f0cc"/>' +
      '<path d="M30 60 C50 52 64 60 80 56 M108 66 C126 60 150 66 172 60 M24 120 C44 114 60 124 84 118 M110 150 C128 146 150 152 168 146" stroke="#ffffff" stroke-opacity="0.75" stroke-width="5" stroke-linecap="round" fill="none"/>' +
      '<circle cx="100" cy="100" r="98" fill="url(#ev-night)"/>' +
      '<circle cx="100" cy="100" r="98.5" fill="none" stroke="#c7f0ff" stroke-opacity="0.7" stroke-width="2"/>',
  },
  // Earth's limb seen from orbit: the top of a huge globe across the bottom of the frame.
  limb: {
    vb: "0 0 960 130",
    svg: "<defs>" + grad("ev-limb", [[0, "#8fe0ff"], [0.1, "#2f8fe0"], [0.55, "#0b3a8c"], [1, "#04163f"]], { linear: true, y2: 1 }) +
      grad("ev-glow", [[0, "#bfefff", 0], [0.75, "#9fdcff", 0.28], [1, "#9fdcff", 0]], { linear: true, y2: 1 }) + "</defs>" +
      '<path d="M -40 130 C 160 -6 800 -6 1000 130 Z" fill="url(#ev-glow)"/>' +
      '<path d="M -40 130 C 160 10 800 10 1000 130 Z" fill="url(#ev-limb)"/>' +
      '<path d="M 150 96 C 240 74 320 80 400 70 C 470 62 540 74 620 66 M 600 98 C 680 84 760 90 840 104" stroke="#ffffff" stroke-opacity="0.5" stroke-width="6" stroke-linecap="round" fill="none"/>' +
      '<path d="M 250 116 C 300 90 360 98 420 90 C 460 86 470 106 430 116 Z" fill="#7ee0a8" fill-opacity="0.75"/>',
  },
  moon: {
    vb: "0 0 200 200",
    svg: "<defs>" + grad("ev-moon", [[0, "#f4f4f5"], [0.55, "#c4c4cc"], [1, "#6b6b78"]], { cx: "38%", cy: "34%", r: "78%" }) + "</defs>" +
      '<circle cx="100" cy="100" r="98" fill="url(#ev-moon)"/>' +
      '<ellipse cx="72" cy="70" rx="26" ry="20" fill="#8e8e9a" fill-opacity="0.55"/>' +
      '<ellipse cx="120" cy="58" rx="18" ry="14" fill="#8e8e9a" fill-opacity="0.45"/>' +
      '<ellipse cx="116" cy="118" rx="32" ry="24" fill="#8e8e9a" fill-opacity="0.5"/>' +
      '<circle cx="62" cy="134" r="10" fill="none" stroke="#7a7a86" stroke-width="3"/>' +
      '<circle cx="150" cy="92" r="7" fill="none" stroke="#7a7a86" stroke-width="2.5"/>' +
      '<circle cx="92" cy="158" r="6" fill="none" stroke="#7a7a86" stroke-width="2"/>' +
      '<circle cx="40" cy="96" r="5" fill="none" stroke="#7a7a86" stroke-width="2"/>',
  },
  // Lunar surface panorama for the landing scenes.
  surface: {
    vb: "0 0 960 200",
    svg: "<defs>" + grad("ev-ground", [[0, "#b9b9c3"], [0.35, "#8d8d99"], [1, "#4b4b56"]], { linear: true, y2: 1 }) + "</defs>" +
      '<path d="M 0 40 C 160 20 300 34 480 26 C 660 18 800 30 960 22 L 960 200 L 0 200 Z" fill="url(#ev-ground)"/>' +
      '<ellipse cx="160" cy="90" rx="70" ry="12" fill="#6f6f7b"/><ellipse cx="160" cy="86" rx="62" ry="8" fill="#9a9aa6"/>' +
      '<ellipse cx="700" cy="70" rx="46" ry="8" fill="#6f6f7b"/><ellipse cx="700" cy="67" rx="40" ry="5" fill="#9a9aa6"/>' +
      '<ellipse cx="420" cy="150" rx="120" ry="22" fill="#5d5d69"/><ellipse cx="420" cy="144" rx="108" ry="15" fill="#83838f"/>' +
      '<ellipse cx="860" cy="160" rx="60" ry="12" fill="#5d5d69"/><ellipse cx="60" cy="170" rx="40" ry="8" fill="#5d5d69"/>',
  },
  sun: {
    vb: "0 0 200 200",
    svg: "<defs>" + grad("ev-sun", [[0, "#ffffff"], [0.18, "#fff7d6"], [0.4, "#fde68a", 0.85], [1, "#f59e0b", 0]], { r: "50%" }) + "</defs>" +
      '<circle cx="100" cy="100" r="100" fill="url(#ev-sun)"/>',
  },
  sputnik: {
    vb: "0 0 240 120",
    svg: "<defs>" + grad("ev-metal", [[0, "#ffffff"], [0.5, "#d4d8e0"], [1, "#7c8494"]], { cx: "36%", cy: "30%", r: "70%" }) + "</defs>" +
      '<line x1="74" y1="46" x2="236" y2="8" stroke="#e5e7eb" stroke-width="2.2"/>' +
      '<line x1="78" y1="52" x2="238" y2="40" stroke="#e5e7eb" stroke-width="2.2"/>' +
      '<line x1="78" y1="66" x2="238" y2="82" stroke="#e5e7eb" stroke-width="2.2"/>' +
      '<line x1="74" y1="74" x2="236" y2="114" stroke="#e5e7eb" stroke-width="2.2"/>' +
      '<circle cx="50" cy="60" r="34" fill="url(#ev-metal)"/>' +
      '<path d="M 20 52 C 34 46 66 46 80 52" stroke="#9aa3b2" stroke-width="1.5" fill="none"/>',
  },
  vostok: {
    vb: "0 0 200 120",
    svg: "<defs>" + grad("ev-vostok", [[0, "#ffffff"], [0.6, "#cfd6e2"], [1, "#7c8494"]], { cx: "36%", cy: "30%", r: "70%" }) + "</defs>" +
      '<path d="M 92 40 L 168 26 L 168 94 L 92 80 Z" fill="#dfe5ee"/>' +
      '<rect x="164" y="34" width="22" height="52" rx="3" fill="#9aa3b2"/>' +
      '<line x1="168" y1="26" x2="196" y2="8" stroke="#e5e7eb" stroke-width="2"/><line x1="168" y1="94" x2="196" y2="112" stroke="#e5e7eb" stroke-width="2"/>' +
      '<circle cx="64" cy="60" r="44" fill="url(#ev-vostok)"/>' +
      '<circle cx="48" cy="48" r="9" fill="#0a2a6b"/><circle cx="48" cy="48" r="4" fill="#60a5fa"/>' +
      '<line x1="64" y1="16" x2="64" y2="2" stroke="#e5e7eb" stroke-width="2.5"/>',
  },
  // Saturn V in metres (1 unit = 1 m). Pieces can be placed separately for the staging scene.
  saturnLes: { vb: "-3 0 6 11", svg: '<polygon points="0,0 0.6,2 0.6,7 1.6,10 -1.6,10 -0.6,7 -0.6,2" fill="#ffffff"/><rect x="-0.9" y="8" width="1.8" height="2.6" fill="#f97316"/>' },
  saturnUpper: {
    vb: "-6 10 12 41",
    svg: '<polygon points="0,10 2,13.5 -2,13.5" fill="#e5e7eb"/>' +
      '<rect x="-2" y="13.5" width="4" height="7.5" fill="#ffffff"/>' +
      '<polygon points="-2,21 2,21 3.3,29 -3.3,29" fill="#e5e7eb"/>' +
      '<rect x="-3.3" y="29" width="6.6" height="1" fill="#111827"/>' +
      '<rect x="-3.3" y="30" width="6.6" height="17" fill="#ffffff"/><rect x="-3.3" y="44" width="6.6" height="3" fill="#111827"/>' +
      '<polygon points="-3.3,47 3.3,47 5.05,51 -5.05,51" fill="#e5e7eb"/>',
  },
  saturnSecond: {
    vb: "-6 51 12 17",
    svg: '<rect x="-5.05" y="51" width="10.1" height="17" fill="#ffffff"/><rect x="-5.05" y="51" width="10.1" height="1.6" fill="#111827"/><rect x="-5.05" y="64" width="3" height="4" fill="#111827"/><rect x="2.05" y="64" width="3" height="4" fill="#111827"/>',
  },
  saturnFirst: {
    vb: "-9 68 18 43",
    svg: '<rect x="-5.05" y="68" width="10.1" height="38" fill="#ffffff"/>' +
      '<rect x="-5.05" y="68" width="3.4" height="8" fill="#111827"/><rect x="1.65" y="68" width="3.4" height="8" fill="#111827"/>' +
      '<rect x="-1.7" y="90" width="3.4" height="10" fill="#111827"/>' +
      '<polygon points="-5.05,96 -8.6,106 -5.05,106" fill="#111827"/><polygon points="5.05,96 8.6,106 5.05,106" fill="#111827"/>' +
      '<polygon points="-4.4,106 -2.4,106 -1.9,111 -4.9,111" fill="#475569"/><polygon points="2.4,106 4.4,106 4.9,111 1.9,111" fill="#475569"/><polygon points="-1,106 1,106 1.4,111 -1.4,111" fill="#475569"/>',
  },
  // Whole Saturn V silhouette for line-ups (metres).
  saturnV: function (fill) {
    const f = fill || "#ffffff";
    return { vb: "-9 0 18 111", svg: '<path d="M0 0 L0.6 2 L0.6 7 L1.6 10 L2 13.5 L2 21 L3.3 29 L3.3 47 L5.05 51 L5.05 106 L8.6 106 L5.05 96 L5.05 111 L-5.05 111 L-5.05 96 L-8.6 106 L-5.05 106 L-5.05 51 L-3.3 47 L-3.3 29 L-2 21 L-2 13.5 L-1.6 10 L-0.6 7 L-0.6 2 Z" fill="' + f + '"/>' };
  },
  sls: function (fill, core) {
    const f = fill || "#ffffff";
    return {
      vb: "-9 0 18 98",
      svg: '<path d="M0 0 L0.5 2 L0.5 6 L1.4 9 L2.6 13 L2.6 20 L4.2 26 L4.2 98 L-4.2 98 L-4.2 26 L-2.6 20 L-2.6 13 L-1.4 9 L-0.5 6 L-0.5 2 Z" fill="' + (core || f) + '"/>' +
        '<path d="M-5 22 L-3.6 18 L-2.2 22 L-2.2 92 L-5 92 Z" fill="' + f + '"/><path d="M5 22 L3.6 18 L2.2 22 L2.2 92 L5 92 Z" fill="' + f + '"/>' +
        '<polygon points="-5.2,92 -2,92 -1.6,98 -5.6,98" fill="' + f + '"/><polygon points="2,92 5.2,92 5.6,98 1.6,98" fill="' + f + '"/>',
    };
  },
  person: function (fill) {
    const f = fill || "#ffffff";
    return { vb: "-0.5 0 1 1.8", svg: '<circle cx="0" cy="0.13" r="0.12" fill="' + f + '"/><path d="M-0.22 0.3 L0.22 0.3 L0.26 0.9 L0.14 0.9 L0.14 1.8 L0.02 1.8 L0 1.05 L-0.02 1.8 L-0.14 1.8 L-0.14 0.9 L-0.26 0.9 Z" fill="' + f + '"/>' };
  },
  csm: {
    vb: "0 0 120 50",
    svg: '<polygon points="0,25 26,6 26,44" fill="#e5e7eb"/><rect x="26" y="6" width="60" height="38" fill="#ffffff"/><polygon points="86,14 104,10 104,40 86,36" fill="#9aa3b2"/><rect x="36" y="16" width="10" height="18" fill="#cbd5e1"/>',
  },
  lm: {
    vb: "0 0 140 130",
    svg: '<polygon points="44,10 96,10 110,34 98,56 42,56 30,34" fill="#d4d8e0"/><polygon points="58,22 82,22 86,40 54,40" fill="#1f2937"/>' +
      '<rect x="62" y="0" width="16" height="10" fill="#e5e7eb"/>' +
      '<polygon points="34,56 106,56 112,88 28,88" fill="#f5b528"/><rect x="40" y="62" width="60" height="20" fill="#e19a12"/>' +
      '<line x1="34" y1="80" x2="8" y2="122" stroke="#e5e7eb" stroke-width="4"/><line x1="106" y1="80" x2="132" y2="122" stroke="#e5e7eb" stroke-width="4"/>' +
      '<line x1="56" y1="88" x2="48" y2="122" stroke="#e5e7eb" stroke-width="3"/><line x1="84" y1="88" x2="92" y2="122" stroke="#e5e7eb" stroke-width="3"/>' +
      '<ellipse cx="8" cy="124" rx="9" ry="3" fill="#e5e7eb"/><ellipse cx="132" cy="124" rx="9" ry="3" fill="#e5e7eb"/><ellipse cx="48" cy="124" rx="7" ry="2.5" fill="#e5e7eb"/><ellipse cx="92" cy="124" rx="7" ry="2.5" fill="#e5e7eb"/>',
  },
  orion: {
    vb: "0 0 120 60",
    svg: '<polygon points="0,30 30,8 30,52" fill="#e5e7eb"/><rect x="30" y="10" width="46" height="40" fill="#ffffff"/><rect x="40" y="18" width="14" height="24" fill="#cbd5e1"/>' +
      '<rect x="76" y="22" width="44" height="6" fill="#1e3a8a"/><rect x="76" y="32" width="44" height="6" fill="#1e3a8a"/>',
  },
  shuttle: function (fill) {
    const f = fill || "#ffffff";
    return { vb: "0 0 200 80", svg: '<path d="M4 50 C10 40 30 34 50 34 L150 34 L176 8 L190 8 L184 36 L196 44 L196 56 L150 58 L120 72 L60 72 L50 58 L20 58 C10 58 4 56 4 50 Z" fill="' + f + '"/><path d="M14 44 C20 40 32 38 40 38 L36 46 L16 48 Z" fill="#1f2937" fill-opacity="0.8"/>' };
  },
  hubble: {
    vb: "0 0 220 120",
    svg: '<rect x="10" y="14" width="44" height="92" fill="#1e3a8a"/><rect x="166" y="14" width="44" height="92" fill="#1e3a8a"/>' +
      '<line x1="54" y1="60" x2="166" y2="60" stroke="#e5e7eb" stroke-width="3"/>' +
      '<rect x="66" y="34" width="104" height="52" rx="4" fill="#e5e7eb"/><rect x="120" y="34" width="50" height="52" fill="#cbd5e1"/>' +
      '<polygon points="66,34 48,24 48,96 66,86" fill="#d4d8e0"/><rect x="170" y="42" width="16" height="36" fill="#9aa3b2"/>' +
      '<line x1="10" y1="37" x2="54" y2="37" stroke="#60a5fa" stroke-width="1.5"/><line x1="10" y1="60" x2="54" y2="60" stroke="#60a5fa" stroke-width="1.5"/><line x1="10" y1="83" x2="54" y2="83" stroke="#60a5fa" stroke-width="1.5"/>' +
      '<line x1="166" y1="37" x2="210" y2="37" stroke="#60a5fa" stroke-width="1.5"/><line x1="166" y1="60" x2="210" y2="60" stroke="#60a5fa" stroke-width="1.5"/><line x1="166" y1="83" x2="210" y2="83" stroke="#60a5fa" stroke-width="1.5"/>',
  },
  voyager: {
    vb: "0 0 200 140",
    svg: '<ellipse cx="70" cy="56" rx="54" ry="16" fill="#f4f4f5"/><path d="M16 56 C30 80 110 80 124 56" fill="#d4d4d8"/>' +
      '<line x1="70" y1="40" x2="70" y2="10" stroke="#e5e7eb" stroke-width="2"/>' +
      '<rect x="56" y="70" width="28" height="18" fill="#a1a1aa"/><circle cx="70" cy="79" r="6" fill="#fbbf24"/>' +
      '<line x1="84" y1="80" x2="196" y2="132" stroke="#e5e7eb" stroke-width="2"/><line x1="56" y1="84" x2="10" y2="132" stroke="#e5e7eb" stroke-width="2"/>' +
      '<rect x="0" y="126" width="22" height="10" fill="#a1a1aa"/><rect x="186" y="128" width="12" height="8" fill="#a1a1aa"/>',
  },
  record: {
    vb: "0 0 100 100",
    svg: "<defs>" + grad("ev-gold", [[0, "#fff3c4"], [0.5, "#f2c14e"], [1, "#a8741a"]], { cx: "35%", cy: "30%", r: "80%" }) + "</defs>" +
      '<circle cx="50" cy="50" r="48" fill="url(#ev-gold)"/>' +
      '<circle cx="50" cy="50" r="40" fill="none" stroke="#8a5a10" stroke-width="0.6"/><circle cx="50" cy="50" r="33" fill="none" stroke="#8a5a10" stroke-width="0.6"/>' +
      '<circle cx="50" cy="50" r="26" fill="none" stroke="#8a5a10" stroke-width="0.6"/><circle cx="50" cy="50" r="12" fill="#8a5a10"/><circle cx="50" cy="50" r="2.5" fill="#fff3c4"/>' +
      '<path d="M18 30 L30 30" stroke="#5a3b08" stroke-width="1.4"/>',
  },
  hex: function (fill) {
    return { vb: "0 0 86.6 100", svg: '<polygon points="43.3,1 85.6,25.5 85.6,74.5 43.3,99 1,74.5 1,25.5" fill="' + (fill || "#f2c14e") + '"/><polygon points="43.3,10 77,29.5 43.3,49 9.6,29.5" fill="#fff3c4" fill-opacity="0.45"/>' };
  },
  sunshield: {
    vb: "0 0 420 140",
    svg: '<polygon points="10,70 120,10 330,10 410,70 330,130 120,130" fill="#f0abfc" fill-opacity="0.35"/>' +
      '<polygon points="26,70 128,18 322,18 394,70 322,122 128,122" fill="#e9d5ff" fill-opacity="0.45"/>' +
      '<polygon points="44,70 136,26 314,26 376,70 314,114 136,114" fill="#f5f3ff" fill-opacity="0.55"/>' +
      '<polygon points="62,70 144,34 306,34 358,70 306,106 144,106" fill="#ffffff" fill-opacity="0.65"/>' +
      '<polygon points="80,70 152,42 298,42 340,70 298,98 152,98" fill="#ffffff" fill-opacity="0.85"/>',
  },
  rover: function (scale, mast, fill) {
    const f = fill || "#ffffff";
    const s = scale;
    const W = 60 * s, H = 26 * s;
    const wheels = [0.1, 0.5, 0.9].map((k) => '<circle cx="' + (k * W).toFixed(1) + '" cy="' + (H * 1.3).toFixed(1) + '" r="' + (H * 0.32).toFixed(1) + '" fill="' + f + '"/>').join("");
    const body = '<rect x="' + (0.08 * W).toFixed(1) + '" y="' + (H * 0.45).toFixed(1) + '" width="' + (0.84 * W).toFixed(1) + '" height="' + (H * 0.5).toFixed(1) + '" fill="' + f + '"/>' +
      '<line x1="' + (0.1 * W).toFixed(1) + '" y1="' + (H * 1.3).toFixed(1) + '" x2="' + (0.5 * W).toFixed(1) + '" y2="' + (H * 0.9).toFixed(1) + '" stroke="' + f + '" stroke-width="' + (1.6 * s).toFixed(1) + '"/>' +
      '<line x1="' + (0.9 * W).toFixed(1) + '" y1="' + (H * 1.3).toFixed(1) + '" x2="' + (0.5 * W).toFixed(1) + '" y2="' + (H * 0.9).toFixed(1) + '" stroke="' + f + '" stroke-width="' + (1.6 * s).toFixed(1) + '"/>';
    const m = mast ? '<rect x="' + (0.72 * W).toFixed(1) + '" y="' + (-H * 0.9).toFixed(1) + '" width="' + (2.2 * s).toFixed(1) + '" height="' + (H * 1.4).toFixed(1) + '" fill="' + f + '"/><rect x="' + (0.66 * W).toFixed(1) + '" y="' + (-H * 1.15).toFixed(1) + '" width="' + (9 * s).toFixed(1) + '" height="' + (4.6 * s).toFixed(1) + '" fill="' + f + '"/>' : "";
    return { vb: "-" + (H * 0.4).toFixed(1) + " " + (-H * 1.2).toFixed(1) + " " + (W + H * 0.8).toFixed(1) + " " + (H * 2.9).toFixed(1), svg: body + wheels + m };
  },
  planet: function (id, c1, c2, c3, ringed) {
    return {
      vb: ringed ? "0 0 240 120" : "0 0 120 120",
      svg: "<defs>" + grad("ev-" + id, [[0, c1], [0.55, c2], [1, c3]], { cx: "36%", cy: "32%", r: "78%" }) + "</defs>" +
        (ringed
          ? '<ellipse cx="120" cy="60" rx="116" ry="22" fill="none" stroke="' + c1 + '" stroke-opacity="0.7" stroke-width="10"/><circle cx="120" cy="60" r="46" fill="url(#ev-' + id + ')"/><path d="M 30 62 C 70 84 170 84 210 62" stroke="' + c1 + '" stroke-opacity="0.9" stroke-width="10" fill="none"/>'
          : '<circle cx="60" cy="60" r="58" fill="url(#ev-' + id + ')"/>' + (id === "jupiter" ? '<path d="M8 44 C40 38 80 50 112 44 M4 66 C40 60 80 72 116 66 M10 84 C44 80 76 90 110 84" stroke="#9a5b2e" stroke-opacity="0.45" stroke-width="6" fill="none"/><ellipse cx="80" cy="76" rx="10" ry="6" fill="#c2410c" fill-opacity="0.7"/>' : "")),
    };
  },
  // Space stations as side-on silhouettes (relative widths roughly to scale).
  station: function (kind, fill) {
    const f = fill || "#ffffff";
    const shapes = {
      salyut: { vb: "0 0 60 30", svg: '<rect x="4" y="10" width="20" height="10" fill="' + f + '"/><rect x="24" y="8" width="26" height="14" fill="' + f + '"/><rect x="50" y="12" width="8" height="6" fill="' + f + '"/><rect x="14" y="0" width="5" height="30" fill="' + f + '" fill-opacity="0.75"/><rect x="38" y="0" width="5" height="30" fill="' + f + '" fill-opacity="0.75"/>' },
      skylab: { vb: "0 0 90 50", svg: '<rect x="4" y="18" width="48" height="16" fill="' + f + '"/><rect x="52" y="22" width="18" height="8" fill="' + f + '"/><rect x="70" y="20" width="14" height="12" fill="' + f + '"/><polygon points="60,0 66,0 66,52 60,52" fill="' + f + '" fill-opacity="0.75"/><rect x="18" y="34" width="22" height="14" fill="' + f + '" fill-opacity="0.75"/>' },
      mir: { vb: "0 0 110 60", svg: '<rect x="10" y="26" width="90" height="10" fill="' + f + '"/><rect x="48" y="4" width="10" height="52" fill="' + f + '"/><rect x="30" y="10" width="6" height="40" fill="' + f + '" fill-opacity="0.75"/><rect x="72" y="8" width="6" height="44" fill="' + f + '" fill-opacity="0.75"/><rect x="0" y="22" width="12" height="18" fill="' + f + '" fill-opacity="0.75"/><rect x="98" y="22" width="12" height="18" fill="' + f + '" fill-opacity="0.75"/>' },
      iss: { vb: "0 0 220 110", svg: '<rect x="6" y="52" width="208" height="6" fill="' + f + '"/>' + [10, 40, 154, 184].map((x) => '<rect x="' + x + '" y="2" width="24" height="46" fill="' + f + '" fill-opacity="0.8"/><rect x="' + x + '" y="62" width="24" height="46" fill="' + f + '" fill-opacity="0.8"/>').join("") + '<rect x="98" y="30" width="24" height="56" fill="' + f + '"/><rect x="74" y="64" width="72" height="10" fill="' + f + '"/>' },
      tiangong: { vb: "0 0 80 50", svg: '<rect x="30" y="20" width="22" height="10" fill="' + f + '"/><rect x="36" y="2" width="10" height="18" fill="' + f + '"/><rect x="36" y="30" width="10" height="18" fill="' + f + '"/><rect x="4" y="22" width="26" height="6" fill="' + f + '"/><rect x="52" y="22" width="24" height="6" fill="' + f + '"/><rect x="2" y="8" width="8" height="34" fill="' + f + '" fill-opacity="0.75"/><rect x="70" y="8" width="8" height="34" fill="' + f + '" fill-opacity="0.75"/>' },
    };
    return shapes[kind];
  },
  // ISS assembly pieces in one 400 x 220 frame (each piece shares the frame for exact docking).
  issPiece: function (part) {
    const parts = {
      zarya: '<rect x="150" y="104" width="46" height="14" rx="3" fill="#ffffff"/><rect x="160" y="84" width="8" height="12" fill="#fde68a"/><rect x="160" y="126" width="8" height="12" fill="#fde68a"/>',
      unity: '<rect x="196" y="102" width="20" height="18" rx="3" fill="#f5f5f4"/>',
      zvezda: '<rect x="104" y="105" width="46" height="12" rx="3" fill="#ffffff"/><rect x="118" y="80" width="10" height="20" fill="#fde68a"/><rect x="118" y="122" width="10" height="20" fill="#fde68a"/>',
      destiny: '<rect x="216" y="104" width="34" height="14" rx="3" fill="#ffffff"/>',
      truss: '<rect x="70" y="72" width="260" height="8" fill="#ffffff"/><rect x="206" y="80" width="6" height="22" fill="#ffffff"/>',
      arrays: [76, 108, 268, 300].map((x) => '<rect x="' + x + '" y="6" width="24" height="64" fill="#fde68a"/><rect x="' + x + '" y="82" width="24" height="64" fill="#fde68a" fill-opacity="0.9"/>').join(""),
      columbus: '<rect x="250" y="96" width="18" height="12" rx="2" fill="#ffffff"/>',
      kibo: '<rect x="250" y="114" width="30" height="12" rx="2" fill="#ffffff"/><rect x="282" y="116" width="10" height="8" fill="#f5f5f4"/>',
      tranquility: '<rect x="200" y="120" width="12" height="26" rx="2" fill="#ffffff"/><circle cx="206" cy="152" r="5" fill="#bfdbfe"/>',
    };
    return { vb: "0 0 400 220", svg: parts[part] };
  },
  // Small pictograms.
  boot: { vb: "0 0 40 60", svg: '<path d="M10 2 C22 0 30 8 30 20 L32 40 C34 54 22 60 14 56 C6 52 6 44 8 36 L6 18 C5 10 6 3 10 2 Z" fill="#ffffff"/><path d="M8 14 L28 14 M7 22 L30 22 M8 30 L31 30 M9 38 L32 38 M11 46 L30 46" stroke="#4b4b56" stroke-width="2"/>' },
  seismo: { vb: "0 0 60 60", svg: '<polygon points="30,8 46,22 30,36 14,22" fill="#e5e7eb"/><rect x="26" y="36" width="8" height="12" fill="#e5e7eb"/><rect x="2" y="20" width="12" height="4" fill="#60a5fa"/><rect x="46" y="20" width="12" height="4" fill="#60a5fa"/><polygon points="22,48 38,48 42,56 18,56" fill="#9ca3af"/>' },
  reflector: { vb: "0 0 60 60", svg: '<polygon points="6,30 54,18 54,40 6,52" fill="#e5e7eb"/>' + [0, 1, 2, 3].map((i) => '<circle cx="' + (14 + i * 11) + '" cy="' + (36 - i * 2.6) + '" r="3.2" fill="#1f2937"/>').join("") + '<rect x="28" y="44" width="4" height="14" fill="#9ca3af"/>' },
  flag: { vb: "0 0 60 60", svg: '<rect x="8" y="4" width="3" height="54" fill="#e5e7eb"/><rect x="11" y="6" width="40" height="24" fill="#ffffff"/><rect x="11" y="6" width="16" height="12" fill="#1d4ed8"/>' + [0, 1, 2].map((i) => '<rect x="27" y="' + (8 + i * 8) + '" width="24" height="3" fill="#dc2626"/>').join("") + '<rect x="11" y="22" width="16" height="3" fill="#dc2626"/>' },
  camera: { vb: "0 0 60 60", svg: '<rect x="8" y="18" width="40" height="28" rx="3" fill="#e5e7eb"/><circle cx="28" cy="32" r="9" fill="#1f2937"/><circle cx="28" cy="32" r="4" fill="#60a5fa"/><rect x="48" y="24" width="8" height="16" fill="#9ca3af"/>' },
  ingenuity: { vb: "0 0 60 50", svg: '<rect x="4" y="6" width="52" height="3" fill="#ffffff"/><rect x="8" y="12" width="44" height="3" fill="#ffffff"/><rect x="28" y="4" width="3" height="22" fill="#ffffff"/><rect x="22" y="24" width="16" height="10" rx="2" fill="#ffffff"/><line x1="24" y1="34" x2="14" y2="48" stroke="#ffffff" stroke-width="2"/><line x1="36" y1="34" x2="46" y2="48" stroke="#ffffff" stroke-width="2"/>' },
  // Newton's mountain on top of a small Earth.
  mountain: { vb: "0 0 80 50", svg: '<polygon points="0,50 34,6 40,0 46,6 80,50" fill="#e7d6b5"/><polygon points="34,6 40,0 46,6 43,12 37,12" fill="#ffffff"/>' },
};
