# Usage: python3 -I tools/stabilizer_qiskit.py   (needs Qiskit 1.x or 2.x: pip install qiskit)
#
# Checks the stabiliser measurements shown on the circuit slide. stabilizer_circuit() is quoted verbatim in
# the deck (slides/*.html); this script exits with an error if the two differ. Qubits 0 to 3 are data qubits and
# qubit 4 is the ancilla (measure qubit). The ancilla's outcome is written to classical bit 0.
#
#   Z check (Z0 Z1 Z2 Z3): four CNOTs from the data qubits onto the ancilla. Outcome 1 = odd Z parity.
#   X check (X0 X1 X2 X3): Hadamard the ancilla, four CNOTs from it onto the data, Hadamard, measure.
#
# Qiskit orders bitstrings little-endian (qubit 0 rightmost); the checks below index qubits explicitly.
import inspect
import glob
import itertools
import os
import re
import sys
import textwrap

from qiskit import QuantumCircuit
from qiskit.quantum_info import Statevector


def stabilizer_circuit(basis="Z"):
    qc = QuantumCircuit(5, 1)  # q0-q3 data, q4 ancilla
    qc.reset(4)
    if basis == "X":
        qc.h(4)
    for q in range(4):  # gate order sets how ancilla faults spread
        if basis == "Z":
            qc.cx(q, 4)  # data controls, ancilla target
        else:
            qc.cx(4, q)  # ancilla controls, data target
    if basis == "X":
        qc.h(4)
    qc.measure(4, 0)
    return qc


def ancilla_one(prep, basis):
    """Probability that the ancilla reads 1 after `prep` on the data qubits (measurement dropped)."""
    qc = QuantumCircuit(5)
    qc.compose(prep, qubits=range(4), inplace=True)
    qc.compose(stabilizer_circuit(basis).remove_final_measurements(inplace=False), inplace=True)
    return Statevector(qc).probabilities([4])[1]


def main():
    # Z check: every computational basis state of the data, ancilla = parity of the bits.
    for bits in itertools.product([0, 1], repeat=4):
        prep = QuantumCircuit(4)
        for q, b in enumerate(bits):
            if b:
                prep.x(q)
        p1 = ancilla_one(prep, "Z")
        assert abs(p1 - (sum(bits) % 2)) < 1e-12, (bits, p1)
    # X check: every product of |+> and |->, ancilla = number of |-> states mod 2.
    for signs in itertools.product([0, 1], repeat=4):
        prep = QuantumCircuit(4)
        for q, s in enumerate(signs):
            if s:
                prep.x(q)
            prep.h(q)
        p1 = ancilla_one(prep, "X")
        assert abs(p1 - (sum(signs) % 2)) < 1e-12, (signs, p1)
    # Measuring Z0Z1Z2Z3 must not disturb a code state: (|0000> + |1111>)/sqrt(2) stays put, ancilla 0.
    ghz = QuantumCircuit(4)
    ghz.h(0)
    for q in range(1, 4):
        ghz.cx(0, q)
    assert ancilla_one(ghz, "Z") < 1e-12
    before = QuantumCircuit(5)
    before.compose(ghz, qubits=range(4), inplace=True)
    after = before.compose(stabilizer_circuit("Z").remove_final_measurements(inplace=False))
    assert Statevector(after).equiv(Statevector(before))

    # The deck quotes stabilizer_circuit() verbatim.
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
    deck = "".join(open(p, encoding="utf-8").read() for p in
                   [os.path.join(root, "deck.html")] + sorted(glob.glob(os.path.join(root, "slides", "*.html"))))
    blocks = re.findall(r'<codeblock lang="python" title="tools/stabilizer_qiskit.py"[^>]*>\n(.*?)\n\s*</codeblock>', deck, re.S)
    if not any(textwrap.dedent(b).strip() == inspect.getsource(stabilizer_circuit).strip() for b in blocks):
        sys.exit("the deck does not quote stabilizer_circuit() verbatim")
    import qiskit
    print(f"ok: Z and X weight-4 checks return the data parity (Qiskit {qiskit.__version__})")
    print(stabilizer_circuit("Z").draw(output="text"))


if __name__ == "__main__":
    main()
