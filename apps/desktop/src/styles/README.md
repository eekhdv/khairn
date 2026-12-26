# `apps/desktop/src/styles`

Global design tokens, warm stone/obsidian theme palettes, typography, and calm motion variables.

- **Responsibility**: Define CSS custom properties (`tokens.css`) and minimal base reset (`global.css`) implementing [`docs/DESIGN_SYSTEM.md`](../../../../docs/DESIGN_SYSTEM.md) — warm alabaster Light & obsidian Dark palettes, `--accent-cairn`, `tabular-nums`, `prefers-reduced-motion`, and WebKitGTK-friendly elevation without heavy blur stacks.
- **Allowed Dependencies**: Pure CSS.
- **Forbidden Dependencies**: No feature-specific layout overrides, no neon/purple AI gradients, no hardcoded styles elsewhere.
- **Files & Naming Convention**: `tokens.css`, `global.css` (`kebab-case.css`).
