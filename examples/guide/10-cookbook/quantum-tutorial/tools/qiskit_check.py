"""Run the Qiskit listings on slide 11 of deck.html and record their state vectors.

The deck shows two Python code blocks, titled bell.py and grover.py. This script takes them out of
deck.html, runs each one as written, and writes Qiskit's Statevector amplitudes and the listing's
own probabilities_dict() to data/qiskit.json. It also runs grover.py with one and three
iterations, where the diffuser's global phase decides the signs of the amplitudes. tutorial.js
reads the file at build time and stops the build if any value differs from its own simulation by
more than 1e-12.

Needs Qiskit 1.x or 2.x:

    python3 -m venv venv
    venv/bin/python -I -m pip install qiskit
    venv/bin/python -I tools/qiskit_check.py

Bit strings are Qiskit's: q0 is the rightmost character.
"""

import datetime
import html
import json
import platform
import re
import sys
import textwrap
from pathlib import Path

import qiskit
from qiskit.quantum_info import Statevector

RECIPE = Path(__file__).resolve().parent.parent
DECK = RECIPE / "deck.html"
OUT = RECIPE / "data" / "qiskit.json"

# Each listing, and the circuit variable it leaves behind.
LISTINGS = {"bell.py": "bell", "grover.py": "grover"}


def listing(deck, title):
    pattern = r'<codeblock lang="python" title="' + re.escape(title) + r'"[^>]*>\n(.*?)</codeblock>'
    found = re.findall(pattern, deck, flags=re.S)
    if len(found) != 1:
        sys.exit(f"qiskit_check: expected one code block titled {title} in deck.html, found {len(found)}")
    return html.unescape(textwrap.dedent(found[0])).strip() + "\n"


def run(code, title, name):
    scope = {"__name__": "__listing__"}
    exec(compile(code, title, "exec"), scope)
    circuit, probs = scope.get(name), scope.get("probs")
    if circuit is None or probs is None:
        sys.exit(f"qiskit_check: {title} should define {name} and probs")
    state = Statevector(circuit)
    n = circuit.num_qubits
    amplitudes = {format(i, f"0{n}b"): [float(a.real), float(a.imag)] for i, a in enumerate(state.data)}
    probabilities = {str(label): float(p) for label, p in sorted(probs.items())}
    total = sum(probabilities.values())
    if abs(total - 1) > 1e-12:
        sys.exit(f"qiskit_check: {title} probabilities sum to {total}")
    return {"listing": title, "qubits": n, "global_phase": float(circuit.global_phase),
            "amplitudes": amplitudes, "probabilities": probabilities}


def main():
    deck = DECK.read_text(encoding="utf-8")
    record = {
        "about": "Qiskit Statevector results for the bell.py and grover.py listings in deck.html, "
                 "and for grover.py with 1 and 3 iterations. Written by tools/qiskit_check.py; "
                 "bit strings list q(n-1) ... q0.",
        "qiskit": qiskit.__version__,
        "python": platform.python_version(),
        "generated": datetime.date.today().isoformat(),
    }
    for title, name in LISTINGS.items():
        record[name] = run(listing(deck, title), title, name)
        print(f"{title}: {record[name]['probabilities']}")
    # The listing runs two iterations. One and three iterations check the signs as well: there the
    # diffuser's global phase does not cancel.
    code = listing(deck, "grover.py")
    loop = "for _ in range(2):"
    if code.count(loop) != 1:
        sys.exit(f"qiskit_check: grover.py should contain {loop!r} once")
    record["grover_iterations"] = {
        str(k): run(code.replace(loop, f"for _ in range({k}):"), f"grover.py with {k} iterations", "grover")
        for k in (1, 3)
    }
    OUT.parent.mkdir(exist_ok=True)
    OUT.write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
    print(f"wrote {OUT.relative_to(RECIPE)} with Qiskit {qiskit.__version__}")


if __name__ == "__main__":
    main()
