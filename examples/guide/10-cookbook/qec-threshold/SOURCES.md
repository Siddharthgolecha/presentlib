# Sources

This talk is an independent example. It is not affiliated with or endorsed by Google Quantum AI, its
collaborators or any other cited group, and it shows no lab or company logo. All sources below were
retrieved on 19 December 2026. The deck builds offline from the committed files.

## Data

| Source | Licence | Used for |
|---|---|---|
| Google Quantum AI, Data for "Quantum error correction below the surface code threshold", Zenodo, version 1.0.0 (2024). https://doi.org/10.5281/zenodo.13273331, archive `google_105Q_surface_code_d3_d5_d7.zip` | CC BY 4.0 | `data/zenodo-logical-errors.json` (experiment `2025`) and `data/zenodo-patches.json` |
| Google Quantum AI Team, Data for "Suppressing quantum errors by scaling a surface code logical qubit", Zenodo (2022). https://doi.org/10.5281/zenodo.6804040, archive `google_qec3v5_experiment_data.zip` | CC BY 4.0 | `data/zenodo-logical-errors.json` (experiment `2023`) |

From the 2025 archive, `tools/fetch_zenodo.py` reads, for every 105-qubit surface code patch, basis
and number of cycles, `obs_flips_actual.b8` and `decoding_results/<decoder>/obs_flips_predicted.b8`
for two decoders: `libra_decoder_with_rl_optimized_prior` and
`correlated_matching_decoder_with_rl_optimized_prior`. It uses cycles 10 to 250. The 13-cycle runs
are the decoder calibration data, and the neural-network predictions are not in the archive. The
script also reads `<patch>/Z/r10/metadata.json` for each patch's qubit coordinates. From the 2023
archive it reads `obs_flips_actual.01` and `obs_flips_predicted_by_tensor_network_contraction.01` for
every distance-3 and distance-5 run. Each row of the output gives shots and logical errors. A logical
error is a shot whose prediction differs from the measured observable flip. The archives are 5.7 GB
and 315 MB. The script never downloads them whole. It reads each zip's central directory with HTTP
Range requests, fetches only the members it needs and checks each one against its CRC-32.

## Papers

| Source | Licence | Used for |
|---|---|---|
| Google Quantum AI and Collaborators. Quantum error correction below the surface code threshold. *Nature* 638, 920–926 (2025). https://doi.org/10.1038/s41586-024-08449-y, arXiv:2408.13687, with its Supplementary Information | CC BY-NC-ND 4.0 | Numbers quoted in `data/published.json`, each with the table, figure or section it comes from (SI Tables S1, S5, S6 and S7, Fig. S14, Figs. 1–4, main text, Outlook). No figure is reproduced or redrawn. |
| Author Correction, *Nature* 653, E5 (2026). https://doi.org/10.1038/s41586-026-10559-8 | as above | Checked: it relabels Fig. 3a only and changes no number used here. |
| Google Quantum AI. Suppressing quantum errors by scaling a surface code logical qubit. *Nature* 614, 676–681 (2023). https://doi.org/10.1038/s41586-022-05434-1, arXiv:2207.06431 | CC BY 4.0 | Numbers quoted in `data/published.json` (Fig. 3 and main text). arXiv's journal reference gives pages 678–681; the deck uses Nature's 676–681. |
| Bravyi, S., Cross, A. W., Gambetta, J. M., Maslov, D., Rall, P. & Yoder, T. J. High-threshold and low-overhead fault-tolerant quantum memory. *Nature* 627, 778–782 (2024). https://doi.org/10.1038/s41586-024-07107-7, arXiv:2308.07915 | CC BY 4.0 | Numbers on the overhead slide (abstract, Table 1, Fig. 3, main text). The paper says both "nearly 3,000" (abstract) and "more than 3,000" (main text) for the surface code, and the slide quotes both. |
| Fowler, A. G., Mariantoni, M., Martinis, J. M. & Cleland, A. N. Surface codes: towards practical large-scale quantum computation. *Phys. Rev. A* 86, 032324 (2012). https://doi.org/10.1103/PhysRevA.86.032324, arXiv:1208.0928 | cited only | The scaling law and the measure-Z and measure-X circuits of Figs. 1b and 1c, which the deck redraws with Qiskit. |
| Bonilla Ataides, J. P., Tuckett, D. K., Bartlett, S. D., Flammia, S. T. & Brown, B. J. The XZZX surface code. *Nat. Commun.* 12, 2172 (2021). https://doi.org/10.1038/s41467-021-22274-1, arXiv:2009.07851 | cited only | The ZXXZ variant the 2025 device measures. |
| Bausch, J. et al. Learning high-accuracy error decoding for quantum processors. *Nature* 635, 834–840 (2024). https://doi.org/10.1038/s41586-024-08148-8, arXiv:2310.05900 | cited only | The neural-network decoder. |
| Jones, C. Improved accuracy for decoding surface codes with matching synthesis. arXiv:2408.12135 (2024) | cited only | Libra. |
| Shutty, N., Newman, M. & Villalonga, B. Efficient near-optimal decoding of the surface code through ensembling. arXiv:2401.12434 (2024) | cited only | The harmonised ensemble inside Libra. |
| Fowler, A. G. Optimal complexity correction of correlated errors in the surface code. arXiv:1310.0863 (2013) | cited only | Correlated matching. |

`references.json` holds the same list. The deck numbers its footnotes and builds the reference
slide from it.

## Checks

- `qec.js` throws, and the build stops, if any of these fail:
  - its weighted fit to SI Table S1 differs from the published Λ by more than the published
    uncertainty;
  - a value recomputed from Zenodo lies outside the combined 1σ of the published one;
  - a patch, shot or qubit count differs from the paper;
  - the SI Table S6 error budget does not add up to its Λ, or its overprediction and shares differ
    from the main text;
  - SI Table S5's coherence and cycle time differ from the main text.
- `figures.js` stops the build if the drawn patch is wrong: a Z and an X check that do not commute
  on any of the 14 patches, a logical string that a Z check sees, or an error that does not light
  the checks the slide says it does.
- `tools/fit_lambda.py` is the Python equivalent of the fits. It prints the same numbers and exits
  with an error unless the deck quotes `weighted_line()`, `error_per_cycle()` and `fit_lambda()`
  verbatim, each in its own code block, and quotes no other listing from the file. Standard library
  only.
- `tools/stabilizer_qiskit.py` checks both stabiliser circuits with Qiskit:
  - Z parity on all 16 basis states;
  - X parity on all 16 products of |+⟩ and |−⟩;
  - a four-qubit GHZ state passes unchanged.

  It also exits with an error if the Qiskit slide no longer quotes `stabilizer_circuit()` verbatim.
  It was run with Qiskit 2.6.3 (Apache License 2.0), numpy 2.5.5, scipy 1.18.1 and rustworkx 0.18.1
  on Python 3.12.13. Qiskit is not needed to build the deck.
- `tools/render_circuits.py` draws `assets/check-z.svg` and `assets/check-x.svg` from the same
  `stabilizer_circuit()` with Qiskit's matplotlib drawer, in the deck's palette, and rewrites the SVG
  into plain paths that presentlib embeds as a vector.

## Rerun

From this folder:

```sh
# Refetch 1,366 Zenodo members (about 11 MB compressed) and rewrite both data files.
# The cache folder must be new and empty, outside the repository.
python3 -I tools/fetch_zenodo.py data/zenodo-logical-errors.json --cache ~/Library/Caches/qec-zenodo

# Print the fits and check the fitting-code slide.
python3 -I tools/fit_lambda.py

# Check the stabiliser circuits in a throwaway virtual environment.
python3 -m venv ~/Library/Caches/qec-qiskit
~/Library/Caches/qec-qiskit/bin/pip install qiskit matplotlib pylatexenc
~/Library/Caches/qec-qiskit/bin/python -I tools/stabilizer_qiskit.py

# Redraw the two circuit drawings in assets/.
MPLCONFIGDIR=~/Library/Caches/qec-mpl ~/Library/Caches/qec-qiskit/bin/python -I tools/render_circuits.py
```

A rerun with the same cache folder fetches only the two central directories again and gives
byte-identical files.
