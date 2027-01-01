# Local SDK performance sample

> These measurements were taken on the presentlib 0.11.0 development build, before the 0.12.0 release, and are kept as recorded. The harness times the low-level `presentlib_rs` routes, not the `presentlib` SDK described in [Authoring from Python](python.md).

Run [the harness](../../examples/sdk/benchmark.py) with the final installed wheel. The reference is the legacy Python source entry on the same host. The static project submits the same markup and file map through the versioned Rust session. The document case repeats the first [authored results slide](../../examples/sdk/results.json) with distinct IDs. The slides have editable text, styled flow, speaker notes and a transition. No external libraries were timed.

Each row starts a separate Python process. The import column measures module initialization. First export follows preparation of the input. There is one initial call followed by five timed calls. Values include the binding, JSON parsing when applicable, session setup, layout and export. First use is cold within the process. The OS file and font caches can already be populated. Peak memory is the process high-water mark, including the interpreter and fixture. Warm max is the largest of the five observations.

**Environment.** Windows 11 x64 10.0.26300. Intel64 family 6 model 186 stepping 2. CPython 3.14.7, presentlib 0.11.0, Maturin wheel compiled using pip wheel. Authored and virtual routes use the bundled catalog including Liberation Sans, Serif, Mono, Carlito and Caladea. The legacy native route retains platform font loading. The packaged PPTX names the requested font where a fallback was used. Pin identical fonts and profiles before making performance or output guarantees.

| Slides | Operation | Bytes | First ms | Median ms | Max warm ms | Peak bytes | Import ms |
|---:|---|---:|---:|---:|---:|---:|---:|
| 1 | legacy-pptx | 7720 | 2634.94 | 51.36 | 55.04 | 26636288 | 1.35 |
| 1 | project-pptx | 7720 | 4.93 | 2.83 | 2.88 | 24129536 | 1.22 |
| 1 | legacy-svg | 792 | 95.28 | 92.03 | 93.61 | 25550848 | 1.22 |
| 1 | project-svg | 792 | 1.97 | 0.5 | 0.58 | 23351296 | 1.22 |
| 1 | document-pptx | 7720 | 4.42 | 2.88 | 3.1 | 24047616 | 1.37 |
| 10 | legacy-pptx | 29313 | 55.91 | 53.02 | 55.71 | 26959872 | 1.27 |
| 10 | project-pptx | 29313 | 12.32 | 10.25 | 10.6 | 24543232 | 1.39 |
| 10 | legacy-svg | 7920 | 97.72 | 87.57 | 90.32 | 26873856 | 1.29 |
| 10 | project-svg | 7920 | 5.84 | 3.8 | 4.6 | 23855104 | 1.26 |
| 10 | document-pptx | 29313 | 14.44 | 11.14 | 13.76 | 24367104 | 1.17 |
| 50 | legacy-pptx | 125589 | 73.02 | 61.4 | 66.25 | 30932992 | 1.65 |
| 50 | project-pptx | 125589 | 23.51 | 21.04 | 22.01 | 26656768 | 1.2 |
| 50 | legacy-svg | 39600 | 106.89 | 114.32 | 116.59 | 29704192 | 1.12 |
| 50 | project-svg | 39600 | 17.16 | 15.22 | 19.7 | 25591808 | 1.59 |
| 50 | document-pptx | 125589 | 22.57 | 19.82 | 21.97 | 26664960 | 1.51 |

## macOS follow-up

The installed-wheel harness also completed on Apple M1 Pro / macOS 27.2.1, CPython 3.12.13, using the wheel built with macOS SDK 26.5. Values below are first/warm-median milliseconds from one run (five warm calls per row). The same bundled catalog and legacy host-font distinction apply. Other verification was running concurrently; treat these values as a smoke sample, not a platform or performance comparison.

| Slides | Legacy PPTX | Project PPTX | Authored PPTX | Legacy SVG | Project SVG |
|---:|---:|---:|---:|---:|---:|
| 1 | 113.03 / 63.14 | 6.24 / 2.01 | 1.64 / 1.15 | 232.35 / 143.93 | 1.02 / 0.57 |
| 10 | 72.99 / 112.39 | 15.19 / 8.61 | 4.52 / 4.31 | 132.51 / 132.64 | 21.30 / 4.61 |
| 50 | 71.05 / 57.76 | 31.44 / 20.47 | 20.16 / 18.91 | 114.69 / 132.54 | 14.49 / 12.73 |

At 50 slides the PPTX was 125,589 bytes and the SVG payload 39,600 bytes. The process high-water marks were 34,439,168 bytes for legacy PPTX, 30,949,376 bytes for project PPTX and 31,358,976 bytes for authored PPTX. These include the Python interpreter and input data.

The first legacy PPTX export above took 2.6 s. The first process was an outlier relative to the subsequent calls and to the other legacy decks. An earlier pass with the debug Python extension returned 143, 134 and 283 ms for the same authoring sizes. That instrumented pass used a different build profile and cannot serve as a release baseline. Both runs include font discovery. The final first-use call also followed a fresh extension installation. Process, file-cache, antivirus and concurrent activity were not instrumented independently, so the spike cannot be attributed to a specific cause. Warm comparisons are more informative for this particular build.

The virtual request initializes a fresh, bundled session. The benchmark includes one path with platform access, one with a virtual project and one with expanded authored input. Compiler revision and the slides' structure are shared. The bundled profile reduces repeated font discovery on this machine. Export time in the application can vary with template complexity, native charts, scripts, fallback, font subsetting and host security. This sample is a regression seed. It cannot establish a platform-independent speed ranking.

The exact columns above are emitted by python -I examples/sdk/benchmark.py. Size for preview means the sum of the UTF-8 payload lengths. Time is a local wall-clock observation.
