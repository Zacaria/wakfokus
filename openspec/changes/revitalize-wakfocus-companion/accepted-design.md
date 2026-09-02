# Kikimeter design checkpoint

Status: **Approved for runtime implementation**
Approved: 2026-09-02
Reference: `direction-d/kikimeter.html` in OpenDesign project `174e91a7-e1bd-482b-8268-a5d481efbee5`

## Accepted contract

- Compact transparent overlay; no persistent encounter title, timer, status strip, or footer.
- Four left-aligned metric switches: damage dealt, damage received, healing, and shields.
- One class face and one rounded gauge per combatant; name and total stay inside the fill.
- Metric colors: crimson, red, aqua, and green respectively.
- Centered six-dot drag handle matching the right-side three-dot options button: 30 × 30 px, zero padding, 6 px radius, muted transparent treatment, and matching hover/focus states.
- Opacity defaults to 42%.
- Whole-overlay scale defaults to 100%, ranges from 60% to 140%, and changes in 5% steps.
- Arrow keys move the overlay by 8 px; Shift + Arrow moves it by 24 px.
- Click-through uses native window input passthrough and keeps a separate reachable handle/recovery window.
- Position, metric, opacity, scale, and click-through state persist locally.

Approval covers the Kikimeter overlay only. Other Direction D surfaces and product identity remain pending.
