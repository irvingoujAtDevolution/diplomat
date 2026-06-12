# IronVNC web render profiler

End-to-end render benchmark for the `ironvnc-web` client. Replays a recorded `.vnc` capture through
the **real** decode → extract → convert → present pipeline in headless Chromium and reports
a per-stage time breakdown plus an FPS distribution, so you can see where a rendered frame actually
spends its time.

The entry point is `run_web_bench_stream` in `crates/ironvnc-web/src/bench.rs` (feature `bench`). It
streams the capture from a JS `ReadableStream` chunk-by-chunk — so a multi-GB capture replays past
the wasm32 4 GB address-space cap — and times each substep with `performance.now()` in a single
production-path pass.

## Build

```pwsh
cargo xtask web build --features bench
```

(`xtask web build` sets the required `RUSTFLAGS` — SIMD, the `getrandom` wasm backend, and the
release codegen flags — and runs `wasm-pack build --target web --release` for you.)

## Run (headless)

A recording directory must be reachable from the served repo root and should contain the three files
written by the viewer's `--record-dir` path:

```text
bench-corpus/<case>/<base>.vnc
bench-corpus/<case>/<base>.json
bench-corpus/<case>/<base>.checksum.json
```

The static server adds COOP/COEP headers so the page is `crossOriginIsolated`, which unlocks the
5 µs `performance.now()` resolution (vs 100 µs) needed for the small stages.

```pwsh
cd crates/ironvnc-web/bench-harness/runner
npm install                      # installs playwright-core (no bundled browsers)

# Terminal A: serve the repo root with COOP/COEP
node serve.mjs <repo-root> 8088

# Terminal B: drive headless Chrome and scrape the JSON result.
# Set IRONVNC_BENCH_CHROME to a Chrome/Chromium binary, else the system "chrome" channel is used.
$env:IRONVNC_BENCH_CHROME = '<path-to-chrome.exe>'
node run.mjs <repo-root>\bench-corpus\<case> --root <repo-root> --username <username> --pw <password> --maxFrames 0
```

In folder mode, the runner finds the single `.vnc` file in the directory, requires the matching
`.json` manifest, and requires the matching `.checksum.json` unless `--allow-unanchored` is passed.
It then opens the page with `capture`, `manifest`, and `checksum` query params derived from those
sidecars.

Direct URL mode is still available for manual runs:

```pwsh
node run.mjs "http://127.0.0.1:8088/crates/ironvnc-web/bench-harness/index.html?capture=/bench-corpus/<case>/<base>.vnc&manifest=/bench-corpus/<case>/<base>.json&checksum=/bench-corpus/<case>/<base>.checksum.json&manifestRequired=1&checksumRequired=1&username=<username>&pw=<password>&maxFrames=0"
```

Query params: `capture`, `manifest`, `checksum`, `manifestRequired`, `checksumRequired`, `username`,
`pw`, `maxFrames` (`0` = whole capture), and `allowUnanchored`. The result JSON is printed as
`RESULT_JSON <json>` and also written to `#result` on the page.

## Output

`stages` (ms) for: `read` (framing), `decode` (RAW/ZLIB), `extract` (sub-image copy), `convert`
(RGB8→RGBA pack into the scratch buffer), `present` (`ImageData` + `put_image_data` blit). `fps`
reports `sustainedRender`, per-frame
`p50/p90/p99/max` ms, and an `fpsHistogram`. `correctness.canonicalChecksum` is the final
framebuffer CRC32 over canonical RGB8 bytes; when a checksum sidecar is present and `maxFrames=0`,
`correctness.matchesBaseline` must be true. `environment` records `crossOriginIsolated` and the timer
resolution; trust the numbers only when it is `true`.
