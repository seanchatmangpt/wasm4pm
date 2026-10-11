# wasm4pm vs pm4py Parity Notes — sepsis.xes (verification lane)

Date: 2026-10-10. Repo: `/Users/sac/wasm4pm` (main, uncommitted working tree).
Oracle reference: `scripts/pm4py-parity/sepsis-inductive.json` (pm4py 2.7.22.1).

## Comparison route used

Like-for-like on the SAME model: pm4py's inductively discovered net was exported to
PNML (pm4py `write_pnml`; 39 places, 50 transitions, 34 invisible transitions marked
`toolspecific activity="$invisible$"`, initial marking on place `source`, final
marking on `sink`) and fed to wasm4pm's PNML importer (`wasm4pm/src/pnml_io.rs`,
which does parse `$invisible$` and both marking styles) via the CLI:

```bash
# model export (pm4py 2.7.22.1, same inductive discovery as the oracle run)
python3 - <<'PY'   # cwd /Users/sac/wasm4pm
import pm4py
log = pm4py.read_xes("bench_data/sepsis.xes", return_legacy_log_object=True)
net, im, fm = pm4py.discover_petri_net_inductive(log, activity_key="concept:name")
pm4py.write_pnml(net, im, fm, "/tmp/sepsis-inductive.pnml")
PY

# wasm4pm side (binary built with CARGO_TARGET_DIR=/Users/sac/wasm4pm/_t-parity)
_t-parity/debug/wpm mining conformance bench_data/sepsis.xes /tmp/sepsis-inductive.pnml
```

Both commands exit 0. PNML file kept at `/tmp/sepsis-inductive.pnml` (not committed;
only this notes file was written into `scripts/pm4py-parity/`).

## Numbers — same log, same PNML model

| Metric (token-based) | pm4py 2.7.22.1 | wasm4pm CLI | delta |
|---|---|---|---|
| average trace fitness | 1.0 | 0.0045 | -0.9955 |
| log fitness (Σ-based) | 1.0 | n/a (CLI reports average) | — |
| % fitting traces | 100.0 | 0 / 1050 conforming | — |
| ETConformance precision | 0.25762075419340746 | 0.1538 | -0.1038 |
| generalization (wasm4pm dim.) | — | 0.9132 | — |

wasm4pm per-trace diagnostics (`-v`) show missing+remaining tokens on essentially
every trace of a model that replays perfectly in pm4py — e.g. case 0: 16 missing /
9 remaining.

## Additional wasm4pm-only observations (gaps, no Rust modified)

1. **Token replay breaks on a trivial net.** A hand-written 2-transition net
   (`source → A → B → sink`, 1 initial token, correct final marking) against a
   2-trace XES of exactly `A,B`: pm4py TBR = fitness 1.0, precision 1.0; wasm4pm CLI
   = average fitness 0.25, "conforming cases 0 / 2", with `-v` reporting
   `event #0 activity=A type=missing_tokens` — i.e. the replay reports a missing
   token on the very first event despite the initial marking containing it.
   pm4py cross-check of the identical PNML returned fitness 1.0 / precision 1.0.
2. **Self round-trip is not self-consistent.** `wpm mining discover --algo
   ilp-petri-net` on the same 2-trace log, then conformance against its own emitted
   PNML: average fitness 0.75, conforming 2 / 2 (expected 1.0 average for perfectly
   fitting traces). On sepsis, ILP self-fitness is 0.18 with 0 / 1050 conforming.
3. **`--algo inductive` degenerates on real data.** `wpm mining discover
   bench_data/sepsis.xes --algo inductive` returns a process tree with a single
   `Operator { operator: Silent, children: [] }` root and no children — an empty
   model — so wasm4pm's own inductive miner cannot currently serve as the wasm-side
   model source for sepsis. (`discover -o` is also only honored by `heuristic` and
   `ilp-petri-net`, so the inductive tree cannot be exported at all.)

## Verdict

**Divergence-needs-investigation.** Because the identical PNML (which pm4py replays
at fitness 1.0) yields fitness 0.0045 in wasm4pm, this is NOT model-difference; it
is an implementation divergence on the wasm4pm side. Minimal reproducer: the
2-transition `A→B` net + 2-trace `A,B` XES above, where wasm4pm reports
`missing_tokens` on the first event with a token visibly present in the initial
marking parsed by `pnml_io.rs`. Prime suspects: (a) initial/final marking not
actually threaded from `PetriNet.initial_marking` into `token_replay_pure`'s
replay loop (the CLI comment at `crates/wasm4pm-cli/src/commands/mining.rs:275-281`
notably passes an *empty placeholder* final marking to `compute_precision`), and
(b) silent-transition (`$invisible$`) firing during replay. The ETC precision gap
(0.1538 vs 0.2576) is downstream of the same replay defect. A
parity/implementation-fix lane should start from the trivial reproducer, not from
sepsis.
