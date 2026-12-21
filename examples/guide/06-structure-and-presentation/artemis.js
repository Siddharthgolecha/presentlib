// Artemis II figures for the chapter 6 decks. artemis-ii.json holds the values as NASA
// published them, mostly in miles, feet and pounds. This script converts them once, so
// every deck shows the same numbers.
const A = loadJSON("artemis-ii.json");

const KM_PER_MILE = 1.609344;
const M_PER_FT = 0.3048;
const KG_PER_LB = 0.45359237;
const N_PER_LBF = 4.4482216;

const fmt = (n, digits = 0) =>
  n.toLocaleString("en-US", { minimumFractionDigits: digits, maximumFractionDigits: digits });
const km = (miles) => Math.round(miles * KM_PER_MILE);

// Mission elapsed time from the published launch and splashdown times.
const elapsedMin = Math.round((Date.parse(A.splashdown.at) - Date.parse(A.launch.at)) / 60000);
const met = {
  d: Math.floor(elapsedMin / 1440),
  h: Math.floor((elapsedMin % 1440) / 60),
  m: elapsedMin % 60,
};

const fig = {
  farthestKm: fmt(km(A.flyby.farthestMiles)),
  apollo13Km: fmt(km(A.flyby.apollo13Miles)),
  beyondKm: fmt(km(A.flyby.farthestMiles - A.flyby.apollo13Miles)),
  closestKm: fmt(km(A.flyby.closestMiles)),
  totalKm: fmt(km(A.splashdown.totalMiles)),
  totalMillionKm: fmt(km(A.splashdown.totalMiles) / 1e6, 2),
  splashKmh: fmt(A.splashdown.mph * KM_PER_MILE),
  met: met.d + " d " + met.h + " h " + met.m + " min",
  metLong: met.d + " days, " + met.h + " hour and " + met.m + " minutes",
  burn: Math.floor(A.tli.burnSeconds / 60) + " min " + (A.tli.burnSeconds % 60) + " s",
  engineKn: fmt((A.tli.engineThrustLbf * N_PER_LBF) / 1000, 1),
  slsHeightM: fmt(A.sls.heightFt * M_PER_FT),
  slsMassT: fmt((A.sls.massLb * KG_PER_LB) / 1000),
  slsThrustMn: fmt((A.sls.thrustLbf * N_PER_LBF) / 1e6, 1),
  interfaceKm: fmt(A.entryFacts.interfaceFt * M_PER_FT / 1000),
  heatShieldC: fmt(Math.round((A.entryFacts.heatShieldF - 32) * 5 / 9 / 50) * 50),
  drogueKm: fmt(A.entryFacts.drogueFt * M_PER_FT / 1000, 1),
  mainsKm: fmt(A.entryFacts.mainsFt * M_PER_FT / 1000, 1),
  mainsKmh: fmt(A.entryFacts.mainsMph * KM_PER_MILE),
};

const units = [
  { from: "Miles", to: "kilometres", factor: KM_PER_MILE },
  { from: "Feet", to: "metres", factor: M_PER_FT },
  { from: "Pounds", to: "kilograms", factor: KG_PER_LB },
  { from: "Pounds of thrust", to: "newtons", factor: N_PER_LBF },
];

const src = (key) => A.sources[key];
const sourceList = Object.keys(A.sources).map((key) => Object.assign({ key }, A.sources[key]));
