# Nova playtests

The GitHub Pages workflow deploys the tested files from out/pages. The [gallery](https://zseven-w.github.io/op-nova/) serves four game pairs. [Lotus Koi](https://zseven-w.github.io/op-nova/koi/) runs directly with keyboard, pointer and touch controls.

Run the following commands from the repository root. The smoke test requires Chrome and playwright-core. Set CHROME_BIN to override the browser location.

    python3 scripts/build-pages.py
    node scripts/check-pages.cjs

The versioned archives in site/exports are Web exports of approved game projects. Use Nova’s Web build to replace one. Keep the existing name. The build reads an explicit list of game files and never publishes the ZIP archives, project folders or local settings. It adds the standalone touch controls to the Koi page.

The screenshots, timings and frame samples are a snapshot of the same eight starters. Replace them together when the workload changes. The live WebGL previews and Metal desktop measurements are separate. The previous same-art comparison is kept under history/.
