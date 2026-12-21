# Usage: python3 -I tools/fit_lambda.py
#
# The Python equivalent of the fits in qec.js, standard library only. It prints the logical error per
# cycle for each distance and the fitted Lambda, so the numbers on the slides can be checked by hand.
# The functions between the two "codeblock" markers are quoted verbatim on the fitting-code slide;
# the script exits with an error if deck.html no longer matches them.
import json
import math
import os
import re
import sys
import textwrap

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.join(HERE, "..")

# codeblock: start
def weighted_line(x, y, w):
    """Slope, its standard error and chi-squared of a weighted straight-line fit."""
    sw = sum(w)
    xm = sum(wi * xi for wi, xi in zip(w, x)) / sw
    ym = sum(wi * yi for wi, yi in zip(w, y)) / sw
    sxx = sum(wi * (xi - xm) ** 2 for wi, xi in zip(w, x))
    m = sum(wi * (xi - xm) * (yi - ym) for wi, xi, yi in zip(w, x, y)) / sxx
    chi2 = sum(wi * (yi - ym - m * (xi - xm)) ** 2 for wi, xi, yi in zip(w, x, y))
    return m, 1 / math.sqrt(sxx), chi2


def error_per_cycle(rounds, shots, errors):
    """One code and basis: ln(1 - 2 p_L) = c + t ln(1 - 2 eps)."""
    x, y, w = [], [], []
    for t, n, k in zip(rounds, shots, errors):
        p = k / n
        x.append(t)
        y.append(math.log(1 - 2 * p))
        w.append((1 - 2 * p) ** 2 * n / (4 * p * (1 - p)))
    m, sm, chi2 = weighted_line(x, y, w)
    sm *= max(1.0, math.sqrt(chi2 / (len(x) - 2)))  # drift: excess residuals
    return (1 - math.exp(m)) / 2, math.exp(m) * sm / 2


def fit_lambda(distances, eps, sigma):
    """ln eps_d against x = (d + 1) / 2; the slope is m = -ln Lambda."""
    x = [(d + 1) / 2 for d in distances]
    y = [math.log(e) for e in eps]
    w = [(e / s) ** 2 for e, s in zip(eps, sigma)]
    m, sm, _ = weighted_line(x, y, w)
    return math.exp(-m), math.exp(-m) * sm
# codeblock: end


def mean_eps(fits):
    """Average over codes and bases; the uncertainty of the mean is sqrt(sum sigma_i^2) / n."""
    n = len(fits)
    return sum(e for e, _ in fits) / n, math.sqrt(sum(s * s for _, s in fits)) / n


def by_distance(rows, experiment, decoder, first_round=0):
    groups = {}
    for r in rows:
        if r["experiment"] == experiment and r["decoder"] == decoder and r["rounds"] >= first_round:
            groups.setdefault((r["distance"], r["patch"], r["basis"]), []).append(r)
    out = {}
    for (d, _, _), runs in sorted(groups.items()):
        runs.sort(key=lambda r: r["rounds"])
        fit = error_per_cycle([r["rounds"] for r in runs], [r["shots"] for r in runs], [r["errors"] for r in runs])
        out.setdefault(d, []).append(fit)
    return {d: mean_eps(f) for d, f in out.items()}


def main():
    data = json.load(open(os.path.join(ROOT, "data", "zenodo-logical-errors.json")))
    pub = json.load(open(os.path.join(ROOT, "data", "published.json")))
    rows = [dict(zip(data["columns"], r)) for r in data["rows"]]
    print("2025, Zenodo, cycles 10 to 250")
    for decoder in data["sources"]["2025"]["decoders"]:
        eps = by_distance(rows, "2025", decoder)
        ds = sorted(eps)
        lam, sl = fit_lambda(ds, [eps[d][0] for d in ds], [eps[d][1] for d in ds])
        cells = "  ".join(f"eps_{d} = ({eps[d][0] * 1e3:.2f} ± {eps[d][1] * 1e3:.2f})e-3" for d in ds)
        print(f"  {decoder}: {cells}  Lambda = {lam:.3f} ± {sl:.3f}")
    e = pub["qec2025"]["eps"]
    for decoder in ("nn", "libra"):
        lam, sl = fit_lambda(e["distances"], e[decoder]["value"], e[decoder]["sigma"])
        print(f"  Table S1, {decoder}: Lambda = {lam:.3f} ± {sl:.3f}")
    eps = by_distance(rows, "2023", "tensor_network_contraction", first_round=pub["qec2023"]["fitFrom"])
    print("2023, Zenodo, cycles 3 to 25: " + "  ".join(f"eps_{d} = ({eps[d][0] * 100:.3f} ± {eps[d][1] * 100:.3f})%" for d in sorted(eps)))

    src = open(__file__, encoding="utf-8").read()
    quoted = src.split("# codeblock: start\n")[1].split("# codeblock: end")[0].strip()
    deck = open(os.path.join(ROOT, "deck.html"), encoding="utf-8").read()
    block = re.search(r'<codeblock lang="python" title="tools/fit_lambda.py"[^>]*>\n(.*?)\n\s*</codeblock>', deck, re.S)
    if not block or textwrap.dedent(block.group(1)).strip() != quoted:
        sys.exit("deck.html does not quote the fitting functions verbatim")
    print("ok: deck.html quotes the fitting functions verbatim")


if __name__ == "__main__":
    main()
