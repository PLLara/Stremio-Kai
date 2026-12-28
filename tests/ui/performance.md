# Kai home catalog benchmark

This checks whether commit `2a59f2cb454b1d55f10592873197e5b1d0c95997` (B)
reaches a usable movie in at most 1/30 of the median time taken by
`d40b466202fb982c8f7a71e4be6776e9211c02d3` (A).

## Reproduce on Windows

Use a local clone containing both commits, Python with Playwright and an installed
Edge browser. From the repository root, run the two commands separately.

```powershell
python -B tests/ui/performance.py --diagnostics
python -B tests/ui/performance.py
```

The default asset directory is `.local`. Pass `--assets PATH` to select another
local archive. It must contain the following files, which this test never downloads
or adds to the repository.

- The archived Kai web page `kai.html`, its `qa/kai.js`, `kai.css`, `worker.js`,
  `core.wasm`, `PlusJakartaSans.ttf` and `dexie.js`. The original archive points
  to shell build `6f6b0558dbb064bca18a8dcc22cb1f3f4c455b22`.
- The matching 50-movie Cinemeta response `movies.json` with a `metas` array.
- Original cached responses in `art/` named `poster-tt<digits>`,
  `background-tt<digits>` or `logo-tt<digits>`, without file extensions.

Each command writes its own JSON under `.local/performance/`. Use `--out PATH`
to preserve an earlier run. Compare the SHA-256 asset manifest before comparing
results across machines. A nonzero exit indicates a failed check or unequal
counts. Inspect each run's `issues` and the report's `parity` flags. Unequal
background traffic can fail parity even when every navigation succeeds.

## What is timed

Both revisions are read through `git archive` into memory. The page receives
all webmod scripts and styles in case-insensitive path order, using the same
injection timing for both. The anonymous session skips onboarding, dismisses
the visible Later prompt and stubs the native bridge. Playwright serves only
the archive in an offline context, blocks service workers and aborts other
requests. The report includes response, rejection and page error counts.

The clock starts at navigation in a new 1440 × 900, pt-BR context of an
already running headless Edge process with GPU acceleration disabled.
The primary endpoint is the first animation frame with the expected native
movie link, matching title and ID, decoded poster fully inside the viewport,
and the poster's center hit-testing inside that link. A later mouse click
at the center must open that movie's detail route. The hero action has a
separate timestamp when its label and hit target are available. Both have a
five-second deadline. The click, route change and browser launch are untimed.

Each side gets one warm-up. The seven timed pairs follow AB BA AB BA AB BA AB.
One fresh browser context isolates each sample. The browser process and OS caches
can remain warm. The separate diagnostic command attaches the Chromium profiler
only until the primary endpoint or timeout. Renderer timestamps use the navigation
clock. Dispatch counts near the endpoint use the host wall clock and are approximate.
The CPU load fields cover the full observation window. No account, live catalog,
native WebView, playback engine or torrent participates in the test.

## Interpret the output

First check that all 14 timed runs and both warm-ups completed. Verify the
two commit hashes, module counts, hit targets, response counts and correct
detail routes. Inspect the `served` and `beforeMovie` maps separately. A
different number of repeated requests can indicate different scheduling even
when the two sides load the same unique assets. Resource Timing inside the page
omits worker fetches, so inspect `dispatchMs` for worker activity.

For comparable complete samples, divide the baseline median `movie` by 30
to get the required candidate latency. Compare that target with the candidate
range and the time already spent loading the shell. Treat overlapping ranges,
differences in work, saturation or ambiguous bottlenecks as inconclusive for
attributing a gain or regression to the UI. A missing timestamp is a timeout,
never a zero. A diagnostic run supplies a profile and never contributes to
the timed medians.
