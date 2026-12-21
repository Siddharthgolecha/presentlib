# Sources

The deck uses no external data. Every amplitude, probability, angle and ket on the slides is computed while the deck builds, by the state-vector simulator in [`tutorial.js`](tutorial.js). The only recorded input is [`data/qiskit.json`](data/qiskit.json): Qiskit's results for the code shown on slide 11, kept so the build can compare the two simulations without running Python.

## Methods and notation

| Source | Used for |
|---|---|
| Nielsen, M. A. and Chuang, I. L. (2010). *Quantum Computation and Quantum Information*, 10th anniversary edition. Cambridge University Press. [doi:10.1017/CBO9780511976667](https://doi.org/10.1017/CBO9780511976667) | Dirac notation, composite systems (§2.2.8), the Bell states (§1.3.6), the phase oracle (§6.1.1), the geometric picture and the iteration count of Grover search (§6.1.3, §6.1.4) |
| Grover, L. K. (1996). A fast quantum mechanical algorithm for database search. *Proceedings of the 28th Annual ACM Symposium on Theory of Computing (STOC '96)*, 212–219. [doi:10.1145/237814.237866](https://doi.org/10.1145/237814.237866) | The algorithm and the inversion about the mean |
| Boyer, M., Brassard, G., Høyer, P. and Tapp, A. (1998). Tight bounds on quantum searching. *Fortschritte der Physik* 46(4–5), 493–505. [arXiv:quant-ph/9605034](https://arxiv.org/abs/quant-ph/9605034) | The success probability sin²((2k + 1)θ) with sin θ = 1/√N, checked against the simulation for k = 0 to 7 |
| Gühne, O. and Tóth, G. (2009). Entanglement detection. *Physics Reports* 474, 1–75. [doi:10.1016/j.physrep.2009.02.004](https://doi.org/10.1016/j.physrep.2009.02.004) | The witness ⟨ZZ⟩ + ⟨XX⟩ ≤ 1 for separable two-qubit states |
| Cross, A. et al. (2022). OpenQASM 3: A broader and deeper quantum assembly language. *ACM Transactions on Quantum Computing* 3(3), article 12. [doi:10.1145/3505636](https://doi.org/10.1145/3505636) | The note on `qiskit.qasm3.dumps` on slide 11 |
| Javadi-Abhari, A. et al. (2024). Quantum computing with Qiskit. [arXiv:2405.08810](https://arxiv.org/abs/2405.08810) | The Qiskit listings on slide 11 |

The text of these works is not reproduced. The slides cite them for definitions and closed forms that the deck then computes itself.

## Software

| Software | Version | Licence | Used for |
|---|---|---|---|
| [Qiskit](https://github.com/Qiskit/qiskit) | 2.6.3, with NumPy 2.5.5, on Python 3.12.13 | Apache-2.0 | Running the two listings on slide 11 in [`tools/qiskit_check.py`](tools/qiskit_check.py). Qiskit is not needed to build the deck |

The listings use only `QuantumCircuit` and `qiskit.quantum_info.Statevector`, with no deprecated API. The recorded file comes from Qiskit 2.6.3. Run under Qiskit 1.4.6 on the same day, the tool wrote identical amplitudes and probabilities. No vendor branding is used; Qiskit appears as the name of a library.

## Bit order

The deck follows Qiskit's convention throughout. Basis state *i* has qubit *q* equal to bit *q* of *i*, and a bit string or ket lists q(n−1) … q1 q0, so q0 is the rightmost character. Slide 2 says so once. The chart categories, the kets, the code and `data/qiskit.json` all use this order.

## What is checked at build time

[`tutorial.js`](tutorial.js) stops the build with a message when:

- a state's probabilities do not sum to 1 within 10⁻¹², after any column of gates;
- H on q0 does not leave a product state, or CNOT does not entangle it (the test c₀₀c₁₁ − c₀₁c₁₀ = 0);
- ⟨ZZ⟩ + ⟨XX⟩ does not separate the Bell state (2) from the measured mixture and the product state (at most 1);
- an oracle step is not exactly a sign flip of the marked item 110, or a diffuser step is not exactly a ↦ 2 × mean − a with the mean unchanged;
- the simulated chance of 110 after k iterations differs from sin²((2k + 1)θ) for any k from 0 to 7, or a rotation angle in the slide 10 diagram differs from (2k + 1)θ;
- ⌊(π/4)√N⌋ differs from the rounded optimum;
- any amplitude or probability recorded from Qiskit differs from the simulation by more than 10⁻¹². Four runs are compared: the Bell circuit, and Grover search with 1, 2 and 3 iterations. With 1 and 3 iterations the diffuser's global phase decides the signs, so the comparison also checks that phase.

## Rerun the Qiskit check

The tool reads the two code blocks titled `bell.py` and `grover.py` from `deck.html`, runs them as written, and rewrites `data/qiskit.json`. Run it after editing either listing. From this folder:

```sh
python3 -m venv venv
venv/bin/python -I -m pip install qiskit
venv/bin/python -I tools/qiskit_check.py
```

The run recorded here took place on 19 December 2026. The largest difference between Qiskit and the deck's simulation was 3.9 × 10⁻¹⁵.
