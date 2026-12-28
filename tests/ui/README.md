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
python -B tests/ui/run.py --before d40b466202fb982c8f7a71e4be6776e9211c02d3 --after worktree --shell-css .local/qa/kai.css
```

Either revision can be a trusted local commit, branch, or `worktree`. Revisions
are read with Git without switching branches. The harness itself always comes
from the current checkout. Use `--channel bundled` if Playwright Chromium is
installed instead of Edge. To exercise particular windows, add
`--size 800x600 1280x720 1440x900 2000x1200`.

Screenshots and a JSON report go under `.local/qa/render` by default. Specify
a distinct `--out` directory to keep a previous run. The report records browser
version, stylesheet and source digests, resolved Git refs, rectangles in CSS
pixels and per-viewport findings. A failing candidate exits with code 1.
The optional baseline records its issues without making the candidate fail.

## Scope

Each viewport gets an isolated offline browser context with a fixed local time.
The harness supplies a small static DOM matching the Kai shell, original SVG
artwork, a delayed search route, two titles, a simulated player and a mock
WebView2 transport. It loads all production webmod stylesheets alphabetically,
then the hero state and UI, navigation, playback clock, and download scripts.
The production hero renders both titles. Data fetches and catalog management
are outside this fixture.

- Check visible navigation, click targets, missing synopsis space, title and
  button geometry, room for the first shelf and poster gaps.
- Estimate primary action contrast against a pixel from its rendered fill.
  The 4.5 threshold is a regression guard for that label only.
- Exercise header and poster arrow keys, normal and reduced-motion carousel
  changes, the selected detail link and typing while the search input mounts.
- Verify that the player shows one usable download action alongside the clock,
  one click emits the expected MPV command once and leaving removes it.

Review the screenshots too. These checks cannot certify overall accessibility,
real React rerenders, native WebView2 behavior, rendering speed, streaming,
torrent downloads or subjective visual quality. The clock is fixed and the
GPU is disabled for repeatable snapshots. Run the separate Python downloader
tests for transfer behavior.
