# First-run setup — concepts and build brief (2026-11-30)

| File | What it is |
|---|---|
| `tvdash-first-run-setup-agent.md` | Agent build brief: H1 "Scan, then walk" first-run setup + Edge on Windows (8 commits) |
| `tvdash-windows-edge.md` | Decision note: Edge replaces Brave on Windows (never `--kiosk`) |
| `concepts/` | Source of the design canvas boards (`.dc.html`) and its index (`canvas.json`) |

**Live design canvas:** https://claude.ai/artifact/2epE1yPGEAD5Qv8ugXDWT1

The `.dc.html` files are design-canvas sources, kept for reference. They need the canvas runtime to render, so open the link above to view them.

## Concepts

| Boards | Direction | Status |
|---|---|---|
| `Main`, `A-Plex`, `A-Location` | A: Guided path (step rail) | Reference: Location keypad is reused |
| `B-Hub`, `B-Plex`, `B-Ready` | B: Checklist hub | Reference: Plex server sheet is reused |
| `C-Scan`, `C-Review`, `C-Look` | C: Detect first | Reference: dashboard picker is the last step |
| `H1-Scan`, `H1-Plex` | **H1: Scan, then walk** | **Chosen** |
| `H2-List`, `H2-Remote` | H2: Fix-it list | Not chosen |
| `H3-Screens`, `H3-Location` | H3: Pre-filled wizard | Not chosen |

Decisions: streaming sign-ins happen the first time you open each app (not in setup); the last setup step is always Pick your dashboard.
