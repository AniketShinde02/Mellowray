# PrismShield — Design System (`Phase D`)

## 1. Art Direction: Precision Display Instrument
PrismShield is a calm, tactile Windows desktop utility — neither a sterile admin grid nor generic neon cyberpunk.

Two fully tokenized themes ship paired via `elegance::Palette` so toggling Dark ↔ Light keeps layouts pixel-identical with zero layout shift:

- **Obsidian Forest (Default Dark):**
  - Canvas (`bg`): `#090F0E` (deep forest-ink obsidian)
  - Card Surface (`card`): `#101A18` (elevated dark spruce)
  - Nested Recessed / Input (`input_bg`): `#0C1412`
  - Hairline Border (`border`): `#1E302C`
  - Text Primary / Muted / Faint: `#EDF2EF` / `#91A39C` / `#5B6E67`
  - Structural Focus & Active Mint (`focus`, `green`): `#29C782` (hover `#20A76C`)
  - Status Warning (`amber`): `#E5A032` | Status Danger (`red`): `#E05252`

- **Botanical Paper (Light):**
  - Canvas (`bg`): `#F3EFE6` (warm organic paper)
  - Card Surface (`card`): `#FCFBF7` (soft sunlit ivory)
  - Nested Recessed / Input (`input_bg`): `#EAE5D9`
  - Hairline Border (`border`): `#D5CFC1`
  - Text Primary / Muted / Faint: `#1B221D` / `#556158` / `#879189`
  - Structural Focus & Active Forest (`focus`, `green`): `#2E6F4E` (hover `#23583D`)
  - Status Warning (`amber`): `#B4690E` | Status Danger (`red`): `#C43B3B`

---

## 2. Typography & Iconography
- **Primary Typeface:** `Geist-Regular.ttf` (SIL OFL 1.1) embedded via `include_bytes!`.
- **Monospace Face:** `Hack-Regular.ttf` (SIL OFL 1.1, via `epaint_default_fonts`) used strictly for hardware paths, hex digests, shortcut bindings, and diagnostic logs.
- **Scale:** Heading `19px`, Card Title `14.5px`, Body `13px`, Label `12px`, Caption `11px`.
- **Tabular Numerals:** Percentages, gamma exponents, resolution/Hz, and active duration strings render with aligned monospace/tabular digits so slider drags never jitter.
- **Iconography:** Coherent **Phosphor Regular & Fill** (`egui-pop-phosphor 0.15`, MIT/Apache-2.0) paired with `elegance::glyphs` (Lucide, MIT) for UI controls — zero raw emoji icons.

---

## 3. Layout, Shell & Responsive Rules
- **Default Window:** `920 × 640` logical points, centered, normal resizable window (never forced maximized). Minimum size `760 × 520`.
- **Navigation Shell:**
  - `width >= 820px`: Left Navigation Rail (`184px`) with geometric PrismShield vector mark, 7 views (`Home`, `Displays`, `Presets`, `Profiles`, `Automation`, `Settings`, `Diagnostics`), and bottom compact status pill + quick pause control.
  - `width < 820px`: Rail automatically collapses to a compact `56px` icon rail with accessible tooltips so the workspace retains generous width without clipping.
- **Responsive Reflow:**
  - Two-column bento rows collapse cleanly to single-column vertical flow below `640px` content width (`width - rail`).
  - Vertical `ScrollArea` keeps controls reachable at `760 × 520` while keeping navigation & primary header status visible.

---

## 4. Component Inventory & States (`src/ui/components.rs` + `elegance`)
- **Cards:** `elegance::Card` (`card_radius: 12`, `card_padding: 14`, `1px` crisp hairline).
- **Buttons:** `elegance::Button` (Primary `Accent::Green`, Outline quiet, Destructive `Accent::Red`, Icon-only with mandatory accessible name + tooltip).
- **Switches & Toggles:** `elegance::Switch` (animated capsule track, keyboard Tab/Space/Enter accessible).
- **Sliders:** `elegance::PercentSlider` (for Filter Strength / Brightness), `elegance::MetricSlider` (for Gamma / Black Lift / R-G-B gains) with inline reset-to-default affordances.
- **Segmented Controls & Selects:** `elegance::SegmentedControl` & `elegance::Select` for LUT plot modes (`RGB Curve` | `Difference` | `Raw Values`), Link Mode, Theme Mode, and Profile picker.
- **Modals, Toasts & Diagnostics:** `elegance::Modal` (confirmation dialogs, JSON import/export), `elegance::Toasts`, `elegance::Callout`, `elegance::StatusPill`, `elegance::Badge`.

---

## 5. Motion & Accessibility
- Restrained, purposeful transitions (`animate_bool_responsive`, 120–240ms cubic/smoothstep); zero elastic bounce, zero idle always-repaint loops.
- `Reduce Motion` setting wires directly into `egui::Context::options_mut(|o| o.reduce_motion = ...)` and suppresses smooth animated curve interpolation in UI.
- Keyboard focus rings via `elegance`'s `FocusVisible` plugin; Escape dismisses modals.
