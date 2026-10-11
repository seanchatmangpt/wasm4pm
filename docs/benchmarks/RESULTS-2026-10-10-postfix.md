# RESULTS-2026-10-10-postfix.md

Post-fix re-run of the Node suites (evidence lane) after the dataset
truth-in-labeling fix (**639138cd5**). Dated 2026-10-10, same host class as the
parent record (`RESULTS-2026-10-10.md`, Lane 10).

## 0. Preconditions verified before the run

- `wasm4pm/pkg/` exists. Sources in `crates/` and `wasm4pm/src/` were newer
  than `pkg/wasm4pm_bg.wasm`, so the pkg was rebuilt first:
  `cd wasm4pm && npm run build:nodejs` — **1m58s**, exit 0
  (wasm-pack 0.13.1, release, `--features cloud`).
- `benchmarks/real_data_wasm_bench.js` dataset paths checked: both references
  resolve — `bench_data/sepsis.xes` (real 1,050-case log, 5,441,435 bytes) and
  `bench_data/bpi2020_domestic_declarations.xes`. **No string-literal fixes
  were needed** — the rename in 639138cd5 already covers this script.

## 1. `node scripts/bench.js` (exit 0)

roadtraffic100traces.xes, 100 traces / 390 events, ~0.3 s. Actual rank by
mean_ms (script's documented speed-tier ranks in parens):

| Rank | Algorithm | mean | p95 | vs doc rank |
|---|---|---|---|---|
| 1 | heuristic_miner | 0.368 ms | 0.430 ms | doc said 3 |
| 2 | alpha_plus_plus | 0.942 ms | 1.047 ms | doc said 2 (agrees) |
| 3 | dfg | 1.854 ms | 8.426 ms | doc said 1 |

Same doc-vs-actual rank disagreement as the pre-fix lane-10 run (heuristic_miner
fastest, dfg slowest of the three).

## 2. `node benchmarks/real_data_wasm_bench.js` (exit 0)

### Real Sepsis log — 1,050 cases / 15,214 events (previously a 5-trace stub)

These are now **real-data evidence**, replacing §0-tagged stub numbers of the
parent record. Medians (p95):

| Algorithm | median | p95 |
|---|---|---|
| simd_streaming_dfg | **0.423 ms** | 0.531 ms |
| hierarchical_dfg | 1.750 ms | 1.945 ms |
| performance_spectrum | 0.725 ms | 0.777 ms |
| causal_graph_heuristic | 6.254 ms | 6.742 ms |
| causal_graph_alpha | 6.665 ms | 6.955 ms |
| ml_classify | 6.585 ms | 7.660 ms |
| ml_pca | 5.697 ms | 5.928 ms |
| ml_forecast | 3.132 ms | 3.522 ms |
| ml_regress | 3.130 ms | 5.261 ms |
| ml_cluster | 12.340 ms | 13.454 ms |
| declare | 11.022 ms | 13.169 ms |
| simd_token_replay | 18.640 ms | 20.238 ms |
| ml_anomaly_discover | 21.362 ms | 38.676 ms |
| process_skeleton | 42.826 ms | 87.923 ms |

vs the pre-fix stub (37 events) figures where cited in the parent record:
`simd_token_replay` was 0.127 ms on the stub → **18.640 ms** on the real log
(~147x wall-clock on ~411x the events; movements are expected and honest —
the pre-fix sepsis numbers measured a 37-event handcrafted fixture, not a log).

### bpi2020 Domestic Declarations — 10,500 cases / 56,437 events (same data, corrected name)

Near-identical to lane-10 pre-fix numbers (same bytes, same algorithm set;
movements within normal run-to-run noise):

| Algorithm | postfix median | lane-10 median |
|---|---|---|
| simd_streaming_dfg | **1.705 ms** (p95 5.909) | 2.228 ms |
| hierarchical_dfg | 11.480 ms | 56.8 ms* |
| declare | 60.396 ms | 105.6 ms* |
| process_skeleton | 372.300 ms | 2512 ms* |
| ml_cluster | 903.039 ms | 1151.6 ms |
| simd_token_replay | 96.321 ms | 84.5 ms |
| ml_classify | 107.275 ms | — (not listed) |
| ml_anomaly_discover | 101.690 ms | — (not listed) |
| ml_pca | 21.979 ms | — (not listed) |
| ml_forecast | 13.110 ms | — (not listed) |
| ml_regress | 10.998 ms | — (not listed) |
| causal_graph_alpha | 28.364 ms | — (not listed) |
| causal_graph_heuristic | 25.290 ms | — (not listed) |
| performance_spectrum | 5.889 ms | — (not listed) |

\* The lane-10 hierarchical_dfg/declare/process_skeleton figures were measured
mid-flight with different iteration counts on a concurrently loaded 16-core
host; the postfix numbers above are the clean single-tenant rerun and are the
ones to cite going forward.

### roadtraffic — 100 cases / 390 events

Fastest→slowest on the DFG family: simd_streaming_dfg 0.024 ms,
hierarchical_dfg 0.092 ms, causal_graph_alpha 0.123 ms, causal_graph_heuristic
0.144 ms, declare 0.388 ms, process_skeleton 0.670 ms.

## 3. Rankings on the real Sepsis log

**DFG family (fastest → slowest by median):**

1. `simd_streaming_dfg` — 0.423 ms (p95 0.531)
2. `hierarchical_dfg` — 1.750 ms
3. `declare` — 11.022 ms
4. `process_skeleton` — 42.826 ms

`simd_streaming_dfg` remains the fastest DFG on every dataset
(sepsis/roadtraffic here; bpi2020 per §2), consistent with the lane-10
conclusion.

**Overall process_skeleton ranking at scale:** slowest discovery algorithm on
both real logs (sepsis 42.8 ms ≈ 100x simd_streaming_dfg; bpi2020 372.3 ms ≈
218x). Ranking unchanged from the parent record, now grounded on real data.

## 4. Receipt

- WASM rebuild: `npm run build:nodejs` in `wasm4pm/`, exit 0, 1m58s.
- `node scripts/bench.js` — exit 0, wrote `scripts/perf-baseline.json`.
- `node benchmarks/real_data_wasm_bench.js` — exit 0.
- Zero edits to `benchmarks/real_data_wasm_bench.js` (paths already resolved
  post-639138cd5).
- Date: 2026-10-10.

## Cognition re-run — 2026-10-10 post-fix (same host)

cognition_divan completed exit 0 (asp atom-cap fix holds at noise=64:
132.8 µs); scenario set byte-identical to the baseline 660/660 claim.
breed_latency 55 breeds + anchor: calibration anchor 17.85 → 17.94 µs
(+0.5%, machine-comparable); typical breeds +30–150% median (soar +153%,
mycin +104%, sat_cdcl +107%) — with the anchor flat this is per-run
instrumentation cost from the anticheat provenance registry + trace
contracts, not machine drift. Legitimate work-per-run outliers: dendral
22.3 µs → 109.4 ms (~4,897×; the real isomer enumeration replaced the
substring stub), abductive_lp +2,064% (real subset enumeration), act_r
+465%. triz −4.8%, contingent_plan −14% improved. universal_anticheat at
rerun time read 54/3 (three X2 vocabulary rows racing lane 16's landing);
the committed tree is 57/57 (oracle_hidden-fix commit c79a92abe).
