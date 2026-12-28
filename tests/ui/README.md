# Kai UI contract checks

From a repository checkout with Python 3.10+, Git, Microsoft Edge and Playwright
for Python (tested with 1.59.0), run the following command.

```powershell
python -B tests/ui/run.py
```

The bundled shell is a small approximation of the native layout. For a closer
comparison, pass a local copy of the [Kai 6f6b0558 shell stylesheet](https://stremio.zarg.me/6f6b0558dbb064bca18a8dcc22cb1f3f4c455b22/styles/main.css).
The version used for development had SHA-256
`a58100bf45caff9861252ad4828aad4a8242a81e01b5bd1ff6b16fc02bd6c187`.
Cache it separately if needed. Tests never download it.

```powershell
python -B tests/ui/run.py --before d40b466202fb982c8f7a71e4be6776e9211c02d3 --after worktree --shell-css .local/qa/kai.css --css-order both
```

Either revision can be a trusted local commit, branch, or `worktree`. Revisions
are read with Git without switching branches. The harness itself always comes
from the current checkout. Use `--channel bundled` if Playwright Chromium is
installed instead of Edge. The default windows are 1280×720, 1440×900,
2000×1200, 800×600 and 390×844. To select a subset, add `--size 800x600 1280x720`.

The native stylesheet loads first. Use `--css-order normal` (default) for
alphabetical webmod injection, `--css-order reverse` to reverse it, or
`--css-order both` for a separate pass and screenshot directory per order.
Script ordering stays the same.

Screenshots and a JSON report go under `.local/qa/render` by default. Specify
a distinct `--out` directory to keep a previous run. The report records browser
version, stylesheet and source digests, resolved Git refs, rectangles in CSS
pixels and per-viewport findings. A failing candidate exits with code 1.
The optional baseline records its issues without making the candidate fail.

## Scope

Each viewport gets an isolated offline browser context with a fixed local time.
The harness supplies a small static DOM matching the Kai shell, original SVG
artwork, a delayed search route, two titles, a simulated player and a mock
WebView2 transport. It loads all production webmod stylesheets in the chosen order,
then the hero state and UI, navigation, playback clock, and download scripts.
The production hero renders both titles. Data fetches and catalog management
are outside this fixture.

- Check visible navigation, click targets, missing synopsis space, title and
  button geometry, room for the first shelf and poster gaps.
- Estimate primary action contrast against a pixel from its rendered fill.
  The 4.5 threshold is a regression guard for that label only.
- Exercise header and poster arrow keys, including two Down presses from Home
  through the hero to the first Continue Watching poster. Change the featured
  title with and without reduced motion and check its detail link.
- Type `kz`, Backspace and `ai` before mounting the search input, then expect
  focus and the value `kai`. Commit routes after hash changes while retaining
  older headers. Check that exactly one offline action is usable on the active
  header and again on returning home.
- Verify that the player shows one usable download action alongside the clock.
  Send both JSON and object property events through the simulated bridge.
  Check progress, pause, resume, saved, idle and busy states. Opening saved
  videos must emit the browse command exactly once, and an active download
  belonging to another title must be protected from interruption.

Review the screenshots too. These checks cannot certify overall accessibility,
real React rerenders, native WebView2 behavior, rendering speed, streaming,
torrent downloads or subjective visual quality. The clock is fixed and the
GPU is disabled for repeatable snapshots. Run the separate Python downloader
tests for transfer behavior.
