# Ticker concepts (2026-12-09)

The design canvas these come from: https://claude.ai/artifact/QxHxP1qWQfFTuRjKpRTpVg

Each concept has a **`.png` picture** (1920 × 1080) and a **`.dc.html` file**, the markup of one 1920 × 1080 artboard. The `.dc.html` files are written for the design canvas, so they don't open as plain web pages: look at the `.png`, and read the markup for layout, sizes and colours: the styles are inline, and the sample data is in the `renderVals()` block at the bottom of each file. **Headlines and scores in them are sample data.**

## The ticker

| File | Concept | Status |
|---|---|---|
| `Float.dc.html` | **D · Floating bar.** A rounded bar over the full picture, 12 px above the bottom edge, inset 64 px. Headlines and scores scroll together, each with a NEWS or league chip; tvdash badge on the left, clock on the right | **Chosen** |
| `Slim.dc.html` | B · Slim mixed crawl. A 72 px strip below a shrunk picture | Not chosen. D borrows its mixed crawl |
| `Main.dc.html` | A · Broadcast two-tier. A still scores row over a scrolling headlines row, below a shrunk picture | Not chosen |
| `Cards.dc.html` | C · Flip cards. A top-story card and three score cards that change every 8 s, no scrolling | Not chosen |

## Settings › Ticker (drawn in Orbit)

| File | Concept | Status |
|---|---|---|
| `SettingsRows.dc.html` | 1 · Grouped rows. One list of pill rows, with a sample bar at the bottom | Not chosen |
| `SettingsPreview.dc.html` | 2 · Live preview + two cards (Live scores, Headlines) | Not chosen |
| `SettingsBubbles.dc.html` | **3 · Source bubbles.** Each source is a ring bubble; options for the focused one below; four capsules for the general settings | **Chosen** |

After the concepts were drawn, Jason decided scores are **every live game, finals for 30 min**, with no other options. The Settings artboards already show that. The build spec is [`../ticker-build-spec.md`](../ticker-build-spec.md).

The `.png` pictures were rendered from the markup outside the canvas. Fonts and layout match; tiny details may differ from the canvas.
