# Adaskive Design Specification

Complete implementation guide for the Adaskive macOS app (`WKWebView` page in a native dark `NSWindow` + floating `NSPanel` built from `CALayer`s). Every colour, size, path, word, state, and message comes from the Figma machine exports and `wiring.md`.

---

## 1. Rules

- **One look only:** **Plum**, always dark (`NSAppearanceNameDarkAqua`). No light mode, no theme picker.
- **Very light:** no raster pictures, no `filter: blur(...)` or `LAYER_BLUR` at runtime, no JS/CSS libraries, no continuous background animations (only the 3 voice-level bars move with live mic input, plus discrete transition fades).
- **Colours only through tokens:** use CSS custom properties (`--window`, `--sidebar`, etc.) in the page and matching constants in Rust for the panel. The only non-token colours allowed are listed in Section 2 under *Fixed non-token colours*.
- **Font:** `DM Sans` bundled as `app/ui/DMSans.ttf` (variable weight 400–700, shared by page and panel). Fallback: system font. No other font, no network request.
- **Plain text only:** render user words, titles, answers, and memory items strictly as plain text (`textContent` / `CATextLayer`). Never use `innerHTML` or similar sinks.
- **No invented data:** never fabricate percentages, reset times, step counts, answers, or limits.

---

## 2. Colour Table

### Plum Tokens

| Token | Hex | Used for |
| --- | --- | --- |
| `window` | `#1e1a23` | Main window background, Usage limits sheet background, setup canvas |
| `sidebar` | `#191219` | Left sidebar background, floating panel background, Usage meter reset pill background |
| `surface` | `#29242e` | Cards, inputs, composer, notices, dialog, user speech bubble, moved-files list |
| `raised` | `#333038` | Selectors, secondary/action buttons, switches (off track), chips, meter track, inactive setup dot, Stop button, panel choice rows |
| `selected` | `#443851` | Active sidebar row background, app-icon monogram badge background |
| `hairline` | `#332d39` | 1 px borders, row dividers, column separator, window border |
| `text` | `#e2e1e5` | Primary text, active headings, active sidebar title, logo bars, meter current-pace tick |
| `muted` | `#9a97a0` | Secondary/hint text, inactive sidebar labels, placeholders, default icon stroke, off switch knob, stopped sign |
| `accent` | `#7e4fc4` | Primary action buttons, active switch track, mic circle, active panel edge (computer-use states), pointer/question signs |
| `onAccent` | `#ffffff` | Text and icons on `accent` fill, active switch knob |
| `link` | `#4aa49e` | Links (`Get a free key ↗`, `+ Add`, `+ Add another`, `Notes`, `Open in Adaskive`), active setup dot, key detector stroke, logo dot, sidebar usage mini-meter fill, example card phrases |
| `working` | `#7da0e0` | Working status dot, spinner icon, `Working` label, searching ring filled segments |
| `ok` | `#4fb58a` | Ready/allowed/done dots, check icon, check sign, listening bars sign, success text |
| `warn` | `#d9a45b` | Warning/pending dots, risk triangle sign, risk/money panel edge (`1.5 px`), warning line bar and text |
| `bad` | `#e5736b` | Error/blocked dots, destructive button outline and text (`Clear history`), problem sign |
| `neb1` | `#765384` | Night sky header nebula and cloud radial gradients |
| `neb2` | `#542a69` | Night sky header deep violet radial gradient |
| `night` | `#1b1438` | Night sky header base background; dialog dim backdrop at 65% opacity |
| `edge` | `#5a5461` | Default 1 px border of the floating panel; unfilled search ring segments |

### Fixed Non-Token Colours

| Value | Where used |
| --- | --- |
| `#4f6280` | Usage limits sheet: Gemini meter bar fill (screen 13) |
| `#5a5173` | Usage limits sheet: Antigravity meter bar fill (screen 13) |
| `#000000` @ `0.35` | Usage limits sheet backdrop dim (`rgba(0, 0, 0, 0.35)`) |
| `night` (`#1b1438`) @ `0.65` | Clear history dialog backdrop dim (`rgba(27, 20, 56, 0.65)`) |
| `#ffffff` @ `0.22` | Night sky header core glow |
| `#ffffff` @ `0.35`–`0.95` | Night sky header stars and sparkle crosses (exact opacities in Section 9) |
| `#000000` @ `0.22` | Floating panel drop shadow |
| `#000000` @ `0.35` | Dialog drop shadow |
| `#000000` @ `0.50` | Usage limits sheet drop shadow |

---

## 3. Type Table

Font family: `"DM Sans", -apple-system, BlinkMacSystemFont, system-ui, sans-serif`.

| Size (px) | Weight | Line height | Letter spacing | Where used |
| --- | --- | --- | --- | --- |
| `32` | `700` (Bold) | `42px` (`1.31`) | `0` | Usage limits percentage figure (`72%`, `75%`, `52%`) |
| `24` | `700` (Bold) | `1.25` (`30px`) | `0` | Setup screen titles (`What should I call you?`, `Paste your Gemini key`, `Connect agy`, `Your usual apps`, `Hold right Option and talk`) |
| `22` | `700` (Bold) | `1.25` (`28px`) | `0` | Window page headings (`What should we do…`, `What it can do`, `Memory`, `Settings`) |
| `20` | `600` (SemiBold) | `26px` (`1.30`) | `0` | Panel money total (`₹1,839`, `₹980`) |
| `17` | `700` (Bold) | `1.55` (`26px`) | `-0.02em` (`ls-2`) | Sidebar brand wordmark `Adaskive` |
| `17` | `700` (Bold) | `26px` (`1.53`) | `0` | Thread verdict/result heading (`Verdict: wait, don’t buy yet`, `12 files moved to Screenshots`) |
| `17` | `600` (SemiBold) | `22px` (`1.29`) | `0` | Dialog title (`Clear all history?`) |
| `15` | `600` (SemiBold) | `20px` (`1.33`) | `0` | Usage limits provider headings (`Gemini key`, `Antigravity`) |
| `15` | `500` (Medium) | `20px` (`1.33`) | `0` | Usage limits top bar title (`Usage`, `All providers`) |
| `15` | `400` (Regular) | `20px` (`1.33`) | `0` | Usage limits top bar slash (`/`) |
| `14` | `600` (SemiBold) | `18px` (`1.29`) | `0` | Wide panel card titles (`Which Rahul?`, `You are not signed in on Nila Store`, `Delete Weekly Digest?`, `Before I order this`, `Before I book this`) |
| `14` | `400` (Regular) | `1.55` (`22px`) | `0` | Setup text inputs (name, Gemini key) |
| `13.5` | `600` (SemiBold) | `1.55` (`21px`) | `0` | Header breadcrumb current page, `What it can do` card titles |
| `13.5` | `500` (Medium) | `1.55` (`21px`) | `0` | Header breadcrumb `Adaskive`, permission row titles, example row text, `Notes` link in thread, Usage row label, `Limits` pill |
| `13.5` | `400` (Regular) | `1.55` (`21px`) | `0` | Setup subtitles, user speech bubble, thread body text, composer placeholder |
| `13.5` | `700` (Bold) | `1.55` (`21px`) | `0` | Thread inline labels (`Why:`, `Risk:`) |
| `13` | `600` (SemiBold) | `1.55` (`20px`) / `18px` on panel | `0` | Buttons (window & dialog), privacy card title, step titles, panel 2-row titles, panel choice titles, panel `Total` label |
| `13` | `500` (Medium) | `1.55` (`20px`) / `18px` on panel | `0` | Active sidebar item, selected/memory/settings row titles, panel 1-row titles, money row values, notice text, own-phrase field text |
| `13` | `400` (Regular) | `1.55` (`20px`) / `19px` on panel | `0` | Inactive sidebar items, selector values, page subtitles, dialog body, panel long answer body |
| `12.5` | `600` (SemiBold) | `16px` (`1.28`) | `0` | Panel buttons, panel warning lines, panel `Open in Adaskive`, notice buttons, sidebar `Status` title (`Ready`) |
| `12.5` | `500` (Medium) | `1.55` (`19px`) | `0` | Status text (`Allowed`, `Key works…`), `Get a free key ↗`, starter prompt pills, `Steps` tab title, example card quote links |
| `12.5` | `400` (Regular) | `16px` (`1.28`) | `0` | Moved files list items |
| `12` | `600` (SemiBold) | `16px` (`1.33`) | `0` | Memory `+ Add` link |
| `12` | `500` (Medium) | `16px` (`1.33`) / `19px` in window | `0` | Settings row buttons, `Clear all`, composer `Ready`, Usage reset pill text |
| `12` | `400` (Regular) | `1.55` (`19px`) / `16px` on panel | `0` | Helper captions, subtitles, row right-side values, step descriptions, timestamps, `Working` label, `Done · 41 s`, panel card subtitle, money row labels, `Own phrases` field labels |
| `11.5` | `600` (SemiBold) | `1.55` (`18px`) | `0` | Sidebar section headers (`Set up`, `Today`, `Yesterday`, `Older`), settings/memory group headers |
| `11.5` | `500` (Medium) | `1.55` (`18px`) / `15px` | `0` | Chips (`Calculator`, `agy`, `Notes`), `right Option` keycap, step undo tags (`Can be undone`, `Only looked, nothing to undo`) |
| `11.5` | `400` (Regular) | `1.55` (`18px`) / `16px` on panel | `0` | Sidebar footnote, history item ages (`2m`, `1h`, `4h`, `1d`), `48`, step durations (`1 s`, `2 s`), sidebar status hint, panel 2nd-row subtitle, panel choice subtitle, panel footer notes |
| `11.5` | `700` (Bold) | `15px` | `0` | Selector app-icon monogram letter (`S`, `M`, `C`, `W`, `N`) |

---

## 4. Space, Radii, Lines, Shadows

### Spacing Scale (px)

`0`, `1`, `2`, `3`, `4`, `5`, `6`, `7`, `8`, `9`, `10`, `12`, `14`, `16`, `18`, `20`, `22`, `24`, `26`, `32`, `96`, `140`, `160`, `220`.

### Border Radius Scale (px)

| Radius | Used for |
| --- | --- |
| `1.5` | Meter tick (`3x36`), panel warning bar (`3x16`) |
| `2` | Sidebar usage mini-meter (`36x4`) |
| `4` | Selector app-icon monogram box (`18x18`) |
| `5` | Step chips (`Calculator`, `agy`, `Notes`) |
| `6` | Sidebar nav items, search box, `right Option` keycap, panel warning box, Usage reset pill |
| `7` | `Steps` panel header label frame |
| `8` | Standard buttons, setup step row, selector, own-phrase field, Usage meter bar |
| `10` | Sidebar status box, starter prompt pills |
| `12` | Window outer frame, setup inputs, moved-files list, memory/settings group cards, notices, panel choice rows |
| `14` | `What it can do` cards, Usage metric cards, Clear history dialog, Stop button (`26x26` → circle `13px`), panel `Copy` & `Stop here` |
| `15` | Compact panel action pills (`Undo, 10 s`, `Change key`, `Set it up`, `Turn it on`) |
| `16` | User speech bubble, composer mic circle (`33x33` → circle `16.5px`) |
| `17` | Panel wide-card buttons (`height 34px`: `Keep it`, `Delete`, `I have signed in`, `Go on without an account`) |
| `18` | Setup main cards, composer, Usage limits sheet, panel money buttons (`height 36px`: `Don’t order`, `Order for …`) |
| `22` | Floating panel shell (all 28 states) |

### Line / Stroke Widths

- `1px`: `hairline` borders, dividers, column separators, default panel `edge`, key detector `link`.
- `1.2px`: `icon/undone`.
- `1.4px`: `icon/power`, `icon/undo`.
- `1.5px`: Risk/money panel border (`warn`), destructive button border (`bad`), Order/Book confirm button border (`warn`).
- `1.8px`: Standard icons (`panelL`, `search`, `down`, `spin`, `grid`, `book`, `gear`, `panel`, `copy`, `again`, `mic`, `x`, `check`), `question` sign ring, search magnifying glass.
- `2px`: `accent` panel border (`Using an app`, `Waiting for page`), `icon/wave`, signs `risk`, `undo`, `lines`, `lock` shackle, `problem`, `Stop button` X.
- `2.4px`: `bars` sign.
- `2.5px`: `search-0`..`search-3` ring segments.
- `2.6px`: `check` sign.

### Shadows

| Element | CSS / Core Animation value |
| --- | --- |
| Floating panel | `0 2px 8px rgba(0, 0, 0, 0.22)` |
| Confirmation dialog (screen 17) | `0 8px 24px rgba(0, 0, 0, 0.35)` |
| Usage limits sheet (screen 13) | `0 24px 60px rgba(0, 0, 0, 0.50)` |

---

## 5. Icons and Signs

Each path uses `<path transform="translate(x y)" d="…"/>` inside a `viewBox="0 0 W H"`. All coordinates are rounded to 2 decimals.

### UI Icons (17 named icons)

| Name | Box (WxH) | Stroke / Fill | Paths (`translate(x y)` + `d`) |
| --- | --- | --- | --- |
| `icon/panelL` | `16x16` | `stroke: text / 1.8` | `(2 2)` `M 2 0 L 10 0 C 11.10 0 12 0.89 12 2 L 12 10 C 12 11.10 11.10 12 10 12 L 2 12 C 0.89 12 0 11.10 0 10 L 0 2 C 0 0.89 0.89 0 2 0 Z`<br>`(6 2)` `M 0 0 L 0 12` |
| `icon/search` | `15x15` | `stroke: muted / 1.8` | `(2.5 2.5)` `M 8.75 4.37 C 8.75 6.79 6.79 8.75 4.37 8.75 C 1.95 8.75 0 6.79 0 4.37 C 0 1.95 1.95 0 4.37 0 C 6.79 0 8.75 1.95 8.75 4.37 Z`<br>`(10 10)` `M 2.5 2.5 L 0 0` |
| `icon/down` | `13x13` (also `14`, `15`) | `stroke: muted / 1.8` | `(3.3 4.9)` `M 0 0 L 3.25 3.25 L 6.5 0` |
| `icon/spin` | `13x13` | `stroke: working / 1.8` | `(1.6 1.6)` `M 9.74 4.88 C 9.74 5.91 9.41 6.92 8.80 7.75 C 8.19 8.59 7.33 9.21 6.34 9.52 C 5.35 9.83 4.29 9.82 3.31 9.49 C 2.33 9.16 1.48 8.53 0.89 7.68 C 0.29 6.84 -0.01 5.82 0.00 4.79 C 0.01 3.75 0.36 2.75 0.98 1.93 C 1.61 1.10 2.48 0.50 3.47 0.20 C 4.46 -0.09 5.52 -0.06 6.49 0.27` |
| `icon/grid` | `15x15` | `stroke: muted / 1.8` | `(2.5 2.5)` `M 0.62 0 L 3.12 0 C 3.47 0 3.75 0.27 3.75 0.62 L 3.75 3.12 C 3.75 3.47 3.47 3.75 3.12 3.75 L 0.62 3.75 C 0.27 3.75 0 3.47 0 3.12 L 0 0.62 C 0 0.27 0.27 0 0.62 0 Z`<br>`(8.8 2.5)` same path<br>`(2.5 8.8)` same path<br>`(8.8 8.8)` same path |
| `icon/book` | `15x15` | `stroke: muted / 1.8` | `(3.1 2.5)` `M 0 8.75 C 0 9.08 0.13 9.39 0.36 9.63 C 0.60 9.86 0.91 10 1.25 10 L 8.75 10 L 8.75 1.25 C 8.75 0.91 8.61 0.60 8.38 0.36 C 8.14 0.13 7.83 0 7.5 0 L 0 0 L 0 8.75 Z M 0 8.75 C 0 8.41 0.13 8.10 0.36 7.86 C 0.60 7.63 0.91 7.49 1.25 7.5 L 8.75 7.5` |
| `icon/gear` | `15x15` | `stroke: muted / 1.8` | `(5.6 5.6)` `M 3.75 1.87 C 3.75 2.91 2.91 3.75 1.87 3.75 C 0.83 3.75 0 2.91 0 1.87 C 0 0.83 0.83 0 1.87 0 C 2.91 0 3.75 0.83 3.75 1.87 Z`<br>`(1.3 1.3)` `M 6.25 0 L 6.25 1.87 M 6.25 10.62 L 6.25 12.5 M 0 6.25 L 1.87 6.25 M 10.62 6.25 L 12.5 6.25 M 1.87 1.87 L 3.12 3.12 M 9.37 9.37 L 10.62 10.62 M 10.62 1.87 L 9.37 3.12 M 3.12 9.37 L 1.87 10.62` |
| `icon/power` | `15x15` | `stroke: muted / 1.4` | `(2.5 2)` `M 5 0 L 5 5 M 2.09 2 C 0.79 2.89 0 4.29 0 6 C 0 8.79 2.20 11 5 11 C 7.79 11 10 8.79 10 6 C 10 4.29 9.19 2.89 7.89 2` |
| `icon/panel` | `16x16` | `stroke: muted / 1.8` | `(2 2)` `M 2 0 L 10 0 C 11.10 0 12 0.89 12 2 L 12 10 C 12 11.10 11.10 12 10 12 L 2 12 C 0.89 12 0 11.10 0 10 L 0 2 C 0 0.89 0.89 0 2 0 Z`<br>`(10 2)` `M 0 0 L 0 12` |
| `icon/copy` | `16x16` | `stroke: muted / 1.8` | `(6 6)` `M 1.33 0 L 6.00 0 C 6.73 0 7.33 0.59 7.33 1.33 L 7.33 6.00 C 7.33 6.73 6.73 7.33 6.00 7.33 L 1.33 7.33 C 0.59 7.33 0 6.73 0 6.00 L 0 1.33 C 0 0.59 0.59 0 1.33 0 Z`<br>`(3.3 2.7)` `M 0 7.33 L 0 0.66 C 0 0.48 0.07 0.32 0.19 0.19 C 0.32 0.07 0.48 0 0.66 0 L 6.66 0` |
| `icon/again` | `16x16` | `stroke: muted / 1.8` | `(2.7 2.7)` `M 0 5.33 C -0.03 6.54 0.34 7.73 1.07 8.71 C 1.80 9.68 2.84 10.37 4.02 10.66 C 5.20 10.96 6.45 10.85 7.55 10.34 C 8.66 9.84 9.55 8.97 10.10 7.88 C 10.64 6.79 10.80 5.55 10.54 4.36 C 10.28 3.18 9.63 2.11 8.68 1.35 C 7.74 0.58 6.56 0.16 5.34 0.16 C 4.13 0.16 2.95 0.57 2.00 1.33 M 0 0 L 0 2.66 L 2.66 2.66` |
| `icon/mic` | `17x17` | `stroke: onAccent / 1.8` | `(6.4 2.1)` `M 2.12 0 C 3.29 0 4.25 0.95 4.25 2.12 L 4.25 5.66 C 4.25 6.84 3.29 7.79 2.12 7.79 C 0.95 7.79 0 6.84 0 5.66 L 0 2.12 C 0 0.95 0.95 0 2.12 0 Z`<br>`(3.5 7.8)` `M 0 0 C 0 1.31 0.52 2.57 1.45 3.50 C 2.38 4.43 3.64 4.95 4.95 4.95 M 4.95 4.95 C 6.27 4.95 7.53 4.43 8.46 3.50 C 9.39 2.57 9.91 1.31 9.91 0 M 4.95 4.95 L 4.95 7.08` |
| `icon/x` | `15x15` (also `14`, `16`) | `stroke: muted / 1.8` (`text` on Usage sheet) | `(3.8 3.8)` `M 0 0 L 7.5 7.5 M 7.5 0 L 0 7.5` |
| `icon/check` | `14x14` | `stroke: ok / 1.8` | `(2.9 4.1)` `M 0 2.91 L 2.91 5.83 L 8.16 0` |
| `icon/wave` | `18x18` | `stroke: link / 2` | `(3 3)` `M 0 4.5 L 0 7.5 M 3 1.5 L 3 10.5 M 6 3.75 L 6 8.25 M 9 0 L 9 12 M 12 4.5 L 12 7.5` |
| `icon/undone` | `13x13` | `stroke: muted / 1.2` | `(2.2 2.6)` `M 2.16 0 L 0 2.16 M 0 2.16 L 2.16 4.33 M 0 2.16 L 5.63 2.16 C 7.36 2.16 8.66 3.46 8.66 5.02 C 8.66 6.58 7.36 7.80 5.63 7.80 L 3.03 7.80` |
| `icon/undo` | `15x15` | `stroke: text / 1.4` | `(2.5 3)` `M 2.5 0 L 0 2.5 M 0 2.5 L 2.5 5 M 0 2.5 L 6.5 2.5 C 8.5 2.5 10 4.00 10 5.80 C 10 7.60 8.5 9 6.5 9 L 3.5 9` |

More icons (all `stroke / 1.8`, round ends):

| Name | Box | Stroke | Paths |
| --- | --- | --- | --- |
| `icon/usage` (sidebar row) | `15x15` | `muted` | `(3.13 3.13)` `M 0 9.38 L 0 4.38 M 4.38 9.38 L 4.38 0 M 8.75 9.38 L 8.75 5.63` |
| `icon/key` (Gemini key on the usage sheet) | `20x20` | `link` | `(2.5 2.5)` `M 7.5 0 C 8.33 4.17 10.83 6.67 15 7.5 C 10.83 8.33 8.33 10.83 7.5 15 C 6.67 10.83 4.17 8.33 0 7.5 C 4.17 6.67 6.67 4.17 7.5 0 Z` |
| `icon/agy` (Antigravity on the usage sheet) | `20x20` | `working` | `(3.33 3.33)` `M 0 13.33 L 6.67 0 L 13.33 13.33 M 3.33 8.33 C 5 6.67 8.33 6.67 10 8.33` |
| `icon/reset` (reset pill) | `12x12` | `text` | `(2 2)` `M 0 4 C 0 6 1.6 7.8 3.02 8 C 5.2 8.4 7.98 6.6 8 4 C 8 1.9 6.1 0.12 4.01 0.12 C 3.1 0.12 2.21 0.43 1.5 1 M 0 0 L 0 2 L 2 2` |

All icons and strokes have round ends and round corners.

### Panel Signs (15 Sign variants in `## Signs`)

All signs are `28x28`.

| Name | Stroke / Fill | Paths (`translate(x y)` + `d`) |
| --- | --- | --- |
| `bars` | `stroke: ok / 2.4` | `(7 8)` `M 0 3.5 L 0 8.5 M 4.67 0 L 4.67 12 M 9.32 2 L 9.32 10 M 14 4 L 14 8` *(see Section 11 for 3-vs-4 bar note)* |
| `dots` | `fill: muted` | `(5.3 11.8)` `M 4.39 2.19 C 4.39 3.41 3.41 4.40 2.19 4.40 C 0.98 4.40 0 3.41 0 2.19 C 0 0.98 0.98 0 2.19 0 C 3.41 0 4.39 0.98 4.39 2.19 Z`<br>`(11.8 11.8)` `M 4.40 2.19 C 4.40 3.41 3.41 4.40 2.19 4.40 C 0.98 4.40 0 3.41 0 2.19 C 0 0.98 0.98 0 2.19 0 C 3.41 0 4.40 0.98 4.40 2.19 Z`<br>`(18.3 11.8)` `M 4.40 2.19 C 4.40 3.41 3.41 4.40 2.20 4.40 C 0.98 4.40 0 3.41 0 2.19 C 0 0.98 0.98 0 2.20 0 C 3.41 0 4.40 0.98 4.40 2.19 Z` |
| `search-0` | `edge/2.5` (3 arcs) + `text/1.8` (glass) | `(15.9 3.2)` `stroke:edge/2.5` `M 0 0 C 1.58 0.27 3.08 0.90 4.39 1.82 C 5.71 2.74 6.81 3.93 7.61 5.32 C 8.41 6.72 8.90 8.27 9.04 9.86 C 9.18 11.46 8.97 13.08 8.43 14.59`<br>`(5.6 21.1)` `stroke:edge/2.5` `M 16.86 0 C 15.82 1.23 14.53 2.22 13.08 2.90 C 11.62 3.58 10.03 3.93 8.43 3.93 C 6.82 3.93 5.23 3.58 3.77 2.90 C 2.32 2.22 1.03 1.23 0 0`<br>`(3 3.2)` `stroke:edge/2.5` `M 0.66 14.59 C 0.11 13.08 -0.09 11.46 0.04 9.86 C 0.18 8.27 0.67 6.72 1.47 5.32 C 2.27 3.93 3.37 2.74 4.69 1.82 C 6.00 0.90 7.50 0.27 9.09 0`<br>`(9.5 9.5)` `stroke:text/1.8` `M 6.10 6.10 L 9.00 9 M 3.50 0 C 4.43 0 5.32 0.37 5.97 1.02 C 6.63 1.68 7.00 2.57 6.99 3.50 C 6.99 4.43 6.63 5.31 5.97 5.97 C 5.31 6.63 4.42 6.99 3.50 6.99 C 2.57 6.99 1.68 6.63 1.02 5.97 C 0.36 5.31 0 4.43 0 3.50 C 0 2.57 0.36 1.68 1.02 1.02 C 1.67 0.37 2.56 0 3.49 0 L 3.50 0 Z` |
| `search-1` | Same geometry as `search-0` | First arc `(15.9 3.2)` uses `stroke: working / 2.5`; other 2 arcs `edge/2.5`; glass `text/1.8` |
| `search-2` | Same geometry as `search-0` | First 2 arcs `(15.9 3.2)` and `(5.6 21.1)` use `stroke: working / 2.5`; 3rd arc `edge/2.5`; glass `text/1.8` |
| `search-3` | Same geometry as `search-0` | All 3 arcs use `stroke: working / 2.5`; glass `text/1.8` |
| `pointer` | `fill: accent` | `(9 6)` `M 0 0 L 12 9.50 L 6.60 10.20 L 9.39 15.60 L 6.60 17 L 3.89 11.60 L 0 15 L 0 0 Z` |
| `question` | `stroke: accent / 1.8` + `fill: accent` | `(4.5 4.5)` `M 6.70 6.89 C 6.70 3.09 12.30 3.10 12.30 6.80 C 12.30 9.10 9.50 9.20 9.50 11.50 M 9.50 0 C 12.02 0 14.43 1.00 16.22 2.78 C 18.00 4.56 19.00 6.98 18.99 9.50 C 18.99 12.02 17.99 14.43 16.21 16.21 C 14.43 17.99 12.01 18.99 9.50 18.99 C 6.98 18.99 4.56 17.99 2.78 16.21 C 1.00 14.43 0 12.02 0 9.50 C 0 6.98 0.99 4.56 2.77 2.78 C 4.56 1.00 6.97 0 9.49 0 L 9.50 0 Z`<br>`(12.7 18)` `fill:accent` `M 2.60 1.29 C 2.60 2.01 2.01 2.60 1.30 2.60 C 0.58 2.60 0 2.01 0 1.29 C 0 0.58 0.58 0 1.30 0 C 2.01 0 2.60 0.58 2.60 1.29 Z` |
| `risk` | `stroke: warn / 2` + `fill: warn` | `(4 5.5)` `M 10 6 L 10 11 M 10 0 L 20 17 L 0 17 L 10 0 Z`<br>`(12.8 18.4)` `fill:warn` `M 2.39 1.20 C 2.39 1.86 1.86 2.39 1.19 2.39 C 0.53 2.39 0 1.86 0 1.20 C 0 0.53 0.53 0 1.19 0 C 1.86 0 2.39 0.53 2.39 1.20 Z` |
| `check` | `stroke: ok / 2.6` | `(7 9)` `M 0 5.50 L 5 10.50 L 14.50 0` |
| `undo` | `stroke: text / 2` | `(7 7)` `M 4 0 L 0 4 M 0 4 L 4 8 M 0 4 L 10 4 C 11.39 4 12.72 4.55 13.71 5.53 C 14.69 6.52 15.24 7.85 15.25 9.25 C 15.24 10.64 14.69 11.97 13.71 12.96 C 12.72 13.94 11.39 14.49 10 14.50 L 5 14.50` |
| `lines` | `stroke: muted / 2` | `(7 9)` `M 0 0 L 14 0 M 0 5 L 14 5 M 0 10 L 9 10` |
| `stopped` | `fill: muted` | `(8.5 8.5)` `M 2.50 0 L 8.50 0 C 9.88 0 11 1.11 11 2.50 L 11 8.50 C 11 9.88 9.88 11 8.50 11 L 2.50 11 C 1.11 11 0 9.88 0 8.50 L 0 2.50 C 0 1.11 1.11 0 2.50 0 Z` |
| `lock` | `stroke: text / 2` + `fill: text` | `(10 6.5)` `stroke:text/2` `M 0 6.50 L 0 4 C 0 2.93 0.42 1.92 1.17 1.17 C 1.92 0.42 2.93 0 4 0 C 5.06 0 6.07 0.42 6.82 1.17 C 7.57 1.92 8.00 2.93 8 4 L 8 6.50`<br>`(7.5 12.5)` `fill:text` `M 2.50 0 L 10.50 0 C 11.88 0 13 1.11 13 2.50 L 13 7.50 C 13 8.88 11.88 10 10.50 10 L 2.50 10 C 1.11 10 0 8.88 0 7.50 L 0 2.50 C 0 1.11 1.11 0 2.50 0 Z` |
| `problem` | `stroke: bad / 2` + `fill: bad` | `(4.5 4.5)` `M 9.50 5 L 9.50 10.50 M 9.50 0 C 12.02 0 14.43 1.00 16.22 2.78 C 18.00 4.56 19.00 6.98 18.99 9.50 C 18.99 12.02 17.99 14.43 16.21 16.21 C 14.43 17.99 12.01 18.99 9.50 18.99 C 6.98 18.99 4.56 17.99 2.78 16.21 C 1.00 14.43 0 12.02 0 9.50 C 0 6.98 0.99 4.56 2.77 2.78 C 4.56 1.00 6.97 0 9.49 0 L 9.50 0 Z`<br>`(12.6 17.4)` `fill:bad` `M 2.79 1.39 C 2.79 2.17 2.17 2.80 1.39 2.80 C 0.62 2.80 0 2.17 0 1.39 C 0 0.62 0.62 0 1.39 0 C 2.17 0 2.79 0.62 2.79 1.39 Z` |

### Stop Button (16th component in panel sign set)

| Name | Box | Background / Radius | Inner icon (`translate(x y)` + `d`) |
| --- | --- | --- | --- |
| `Stop button` | `26x26` | `fill: raised`, `r14` (circle `13px`), `pad 7` | `icon/x` (`12x12` box at `7,7`), vector `(3 3)` `stroke: text / 2` `M 0 0 L 6 6 M 6 0 L 0 6` |

### Logo Mark

| Name | Box | Paths (`translate(x y)` + `d`) |
| --- | --- | --- |
| `Logo mark` | `24x24` (rendered `20x20` in sidebar, `16x16` in header) | `(2 9)` `fill: text` `M 2 0 C 3.10 0 4 0.89 4 2 L 4 6 C 4 7.10 3.10 8 2 8 C 0.89 8 0 7.10 0 6 L 0 2 C 0 0.89 0.89 0 2 0 Z`<br>`(8 4)` `fill: text` `M 2 0 C 3.10 0 4 0.89 4 2 L 4 14 C 4 15.10 3.10 16 2 16 C 0.89 16 0 15.10 0 14 L 0 2 C 0 0.89 0.89 0 2 0 Z`<br>`(14 8)` `fill: text` `M 2 0 C 3.10 0 4 0.89 4 2 L 4 8 C 4 9.10 3.10 10 2 10 C 0.89 10 0 9.10 0 8 L 0 2 C 0 0.89 0.89 0 2 0 Z`<br>`(18 3)` `fill: link` `M 5 2.50 C 5 3.88 3.88 5 2.50 5 C 1.11 5 0 3.88 0 2.50 C 0 1.11 1.11 0 2.50 0 C 3.88 0 5 1.11 5 2.50 Z` |

---

## 6. Window and Components

### Native Window Frame

- **Design size:** `1200x760`.
- **Minimum size:** `860x600`.
- **Appearance:** always dark (`NSAppearanceNameDarkAqua`).
- **Title bar:** transparent, full-size content view (`NSWindowStyleMaskFullSizeContentView`), no title text shown in the native bar.
- **Traffic lights:** red/yellow/green buttons sit in the free space above the logo (top `28 px` of the sidebar). Nothing clickable sits in the top `28 px` except the window drag/title area.
- **Layout:**
  - `Sidebar`: fixed `240 px` wide, full height, `fill: sidebar`.
  - `Main`: stretches to fill remaining width (`960 px` at `1200x760` with Steps closed, `600 px` with Steps open).
  - `Steps panel`: fixed `360 px` wide, full height, `1 px` `hairline` left border. Under `1040 px` window width, the Steps column hides behind the header `icon/panel` toggle button.
- **Outer window chrome:** `fill: window`, `stroke: hairline / 1`, `r12`.

### Component Specs

States marked **(added)** were not explicitly exported and are derived from Plum tokens.

| Component | Dimensions & layout | Visual style | States |
| --- | --- | --- | --- |
| **Sidebar** | `240 x full`, `V`, `gap 0` | `fill: sidebar`. Contains `Night sky header` (`240x132`), `Brand header` (`240x76`, `pad 26/16/18/22`, `gap 9`, `Logo mark 20x20`, `"Adaskive"` `17 Bold ls-2`, `icon/panelL 16x16`), and `Steps`/`Nav` (`pad 8/12/16/12`, `gap 4` setup / `gap 2` main). | Toggle collapses sidebar **(added)**. |
| **Sidebar search** | `216x32`, `H`, `gap 8`, `pad 0/10` | `r6`, transparent bg, `icon/search 15x15`, text `13 Regular muted`. | Hover: `fill: surface` **(added)**. Focus: `stroke: link/1`, `fill: surface` **(added)**. Pressed/active: `fill: selected` **(added)**. |
| **Sidebar section header** | `216x28`, `H`, `gap 6`, `pad 0/10` | `11.5 SemiBold muted`, right `icon/down 13x13`. Optional count (`48`) in `11.5 Regular muted`. | Hover: text `text` **(added)**. Collapsed rotates chevron `-90deg` **(added)**. |
| **Sidebar setup step row** | `216x36`, `H`, `gap 12`, `pad 0/10`, `r8` | `7x7` dot (`link` current, `ok` done, `raised` pending) + `13` text (`Medium text` current, `Regular muted` other). | Hover: `fill: surface` **(added)**. Current: `fill: selected`. Focus: `2px` `link` outline **(added)**. |
| **Sidebar history row** | `216x32`, `H`, `gap 8`, `pad 0/10`, `r6` | `7x7` status dot (`ok`, `working`, `warn`, `bad`) + single-line truncated title (`13`) + age (`11.5 muted`) or `icon/spin 13x13` + `"Working"` (`12 working`). Undone items show `icon/undone 13x13` (`muted`). | Normal: transparent, `muted` text. Selected: `fill: selected`, `Medium text`. Hover: `fill: surface` **(added)**. Focus: `2px` `link` outline **(added)**. |
| **Sidebar status box** | `216x61`, `V`, `gap 4`, `pad 12`, `r10` | `stroke: hairline/1`. Top row: `7x7` dot (`ok` Ready, `bad` Cannot work yet) + `12.5 SemiBold text`. Bottom: `11.5 Regular muted` (`"Hold right Option to talk"`). | Non-interactive readout. |
| **Sidebar footer nav row** | `216x32`, `H`, `gap 8`, `pad 0/10`, `r6` | `15x15` icon + `13 Regular muted` label. `Usage limits` adds right `36x4` `r2` track (`fill: raised`) + fill (`fill: link`, `10px` shown). | Hover: `fill: surface`, text `text` **(added)**. Selected: `fill: selected`, `Medium text` **(added)**. Focus: `2px` `link` outline **(added)**. |
| **Header (breadcrumb)** | `full x 52`, `H`, `gap 8`, `pad 0/20` | `Logo mark 16x16` + `"Adaskive"` (`13.5 Medium muted`) + `"/"` (`13.5 Regular muted`) + current page (`13.5 SemiBold text`). Optional right `icon/panel 16x16`. | Toggle icon hover: `fill: raised`, `r6` **(added)**. |
| **Composer** | `wrap pad 0/24/20/24`; box `full x 94`, `V`, `gap 14`, `pad 14/14/10/18`, `r18` | `fill: surface`, `stroke: hairline/1`. Top text: placeholder `13.5 Regular muted`. Bottom row `H gap 12`: `right Option` keycap (`82x22`, `fill: raised`, `r6`, `pad 2/8`, `11.5 Medium muted`) + `"hold to talk"` (`12 muted`) + spacer + `7x7` `ok` dot + `"Ready"` (`12 Medium muted`) + `33x33` mic circle (`fill: accent`, `r16`, `icon/mic 17x17`). | Keycap and mic circle are **signs, not buttons** (Section 10). |
| **Primary button** | `h 34` (dialog `33`, notice `28`), `pad 7/16` (notice `6/14`), `r8` | `fill: accent`, text `13 SemiBold onAccent` (notice `12.5`). | Normal: `100%`. Hover: brightness `+8%` **(added)**. Pressed: brightness `-8%` **(added)**. Focus: `2px` `link` outline offset `2px` **(added)**. Disabled: `opacity: 0.4`. |
| **Secondary / raised button** | `h 27` (settings) / `28` (notice) / `31` (Undo), `pad 4/10` / `6/14` / `7/16/7/14`, `r8` | `fill: raised`, text `12 Medium text` / `12.5 SemiBold text` / `13 SemiBold text`. `Clear all` uses `fill: surface`, `stroke: hairline/1`, `h 33`, `pad 6/12`. | Hover: brightness `+10%` **(added)**. Pressed: brightness `-6%` **(added)**. Focus: `2px` `link` outline **(added)**. Disabled: `opacity: 0.4` **(added)**. |
| **Plain / ghost button** | `h 34`, `pad 7/16`, `r8` | Transparent bg, text `13 SemiBold muted` (`Back`, `Skip for now`). | Hover: `fill: surface`, text `text` **(added)**. Pressed: `fill: raised` **(added)**. Focus: `2px` `link` outline **(added)**. |
| **Destructive outline button** | `h 29` (settings) / `35` (dialog), `pad 4/10` / `8/16`, `r8` | Transparent bg, `stroke: bad/1`, text `12`/`13 Medium`/`SemiBold bad`. | Hover: `fill: rgba(229,115,107,0.12)` **(added)**. Pressed: `fill: rgba(229,115,107,0.20)` **(added)**. Focus: `2px` `bad` outline **(added)**. |
| **Setup text input** | `520x44`, `pad 10/14`, `r12` | `fill: surface`, `stroke: hairline/1`, text `14 Regular text`. | Focus: `stroke: link/1` **(added)**. Error: `stroke: bad/1` **(added)**. Disabled: `opacity: 0.5` **(added)**. |
| **Own-phrase field** | `180x31` (left) / `420x31` (right), `pad 6/12`, `r8` | `fill: window`, `stroke: hairline/1`, text `13 Medium text`. | Focus: `stroke: link/1` **(added)**. |
| **Selector (dropdown)** | `296x30`, `H`, `gap 8`, `pad 6/10`, `r8` | `fill: raised`. Optional `18x18` `r4` `fill: selected` monogram (`11.5 Bold text`) + value (`13 Regular text`, or `muted` for `"Choose…"`) + `icon/down 14x14`. | Hover: brightness `+8%` **(added)**. Focus: `stroke: link/1` **(added)**. Open: `stroke: accent/1` **(added)**. |
| **Switch** | `34x20`, `r10`, `pad 2` | Off: `fill: raised`, `16x16` knob `fill: muted` at `x=2`. On: `fill: accent`, `16x16` knob `fill: onAccent` at `x=16`. | Focus: `2px` `link` outline **(added)**. Disabled: `opacity: 0.4` **(added)**. |
| **Card (setup)** | `520` (or `640`) wide, `r18` | `fill: surface`, `stroke: hairline/1`. Dividers `1px` `hairline`. | Static container. |
| **Card (feature grid)** | `334x105`, `V`, `gap 6`, `pad 16`, `r14` | `fill: surface`, `stroke: hairline/1`. Title `13.5 SemiBold text`, desc `12 muted`, quote `12.5 Medium link`. | Hover: `stroke: edge/1` **(added)**. |
| **Card (grouped list / settings)** | `680` wide, `r12` | `fill: surface`, `stroke: hairline/1`. Rows `h 40` (single line) or `60` (title + subtitle), `pad 10/16`, `gap 14`, separated by `1px` `hairline`. | Row hover: subtle `fill: rgba(255,255,255,0.02)` **(added)**. |
| **Chip** | `h 20`, `pad 1/6`, `r5` | `fill: raised`, text `11.5 Medium text`. | Non-interactive. |
| **Notice banner** | `640x46` (max width in header area), `H`, `gap 10`, `pad 8/8/8/16`, `r12` | `fill: surface`, `stroke: hairline/1`. `8x8` dot (`bad` key/access, `warn` limit/helper) + text `13 Medium text` + optional right button (`h 28`). | One notice at a time (see Section 12 priority order). |
| **Confirmation dialog** | `380x163`, `V`, `gap 8`, `pad 22/22/20/22`, `r14` | Backdrop `fill: night@0.65`. Card `fill: surface`, `stroke: hairline/1`, shadow `0 8px 24px rgba(0,0,0,0.35)`. Title `17 SemiBold text`, body `13 Regular muted`, buttons row `padTop 12`, `gap 10`, right-aligned (`Keep it` accent + `Clear history` bad outline). | `Esc` cancels **(added)**. |

---

## 7. Screens

All screens are `1200x760` except `16 Settings` (`1200x1034` full scroll height) and `20 Problems` (`1200x308` variant sheet). Sample name `Asha` / `Adarsh` is illustrative only: use `state.settings.name`, and when empty omit the name (`"What should we do?"`).

### First Start (5 setup steps; `state.setup === false`)

Sidebar (`240x760`): `Night sky header`, `Brand header`, label `"Set up"` + `"{n} of 5"`, 5 step rows (`You`, `Gemini key`, `Helper (agy)`, `Usual apps`, `Try it`), bottom note `"Keys and settings stay on this Mac."`.

#### 01 Name and permissions
- **Main:** centered `520` column (`pad 0/220/32/220`, `gap 18`).
- **Heading:** `"What should I call you?"` (`24 Bold`) / `"Then allow two things. Your Mac asks before any app may do them."` (`13.5 muted`).
- **Input:** `520x44` name field → sends `{do: "set", v: {name}}`.
- **Permissions card (`520x133`, `r18`):**
  - `Microphone` (`65px`): dot (`ok` if `mic==="yes"`, else `warn`), `"Hears you only while you hold the key"`. Right: `icon/check` + `"Allowed"` (`ok`) or `Allow` button (`accent`) → `{do: "mic"}`.
  - Divider `1px hairline`.
  - `Accessibility` (`65px`): dot (`ok` if `ax`, else `warn`), `"Reads the front window, clicks and types"`. Right: `Allow` button (`accent`) → `{do: "ax"}` (or `Allowed` when on).
- **Hint:** `"Allow opens System Settings. Switch on Adaskive and this page updates by itself."` (`12 muted`).
- **Footer:** right-aligned `Continue` (`90x34`, `accent`, `opacity: 0.4` until `ax && mic==="yes"`).

#### 02 Gemini key
- **Main:** centered `520` column (`gap 18`).
- **Heading:** `"Paste your Gemini key"` / `"It lets Adaskive use Google’s AI. The free key is enough to start."`.
- **Input:** `520x44` password field (masked + last 4 chars when saved) → `{do: "key", v}`.
- **Status row (`H gap 6`):** `icon/check` + `"Key works. Saved in your Keychain."` (`ok`) when `key===true` (or error reason in `bad`); right link `"Get a free key ↗"` (`link`) → `{do: "keypage"}`.
- **Privacy card (`520x87`, `r18`, `pad 12/16`, `gap 3`):** `"What goes to Google"` (`13 SemiBold`) / `"Your voice and the text of the front window, only while you use it. On the free tier Google may use it to improve its products."` (`12 muted`).
- **Footer:** `Back` (plain) left, `Continue` (`accent`, enabled when `key===true`) right.

#### 03 Connect agy
- **Main:** centered `520` column (`gap 18`).
- **Heading:** `"Connect agy"` / `"For big jobs it searches several things at once and thinks them through, with your Google account."`.
- **Checklist card (`520x199`, `r18`, three `65px` rows):**
  - `Installed`: dot (`ok` unless `agyState==="missing"`), `"agy is on this Mac"`.
  - `Sign in with Google`: dot (`ok` if `agyState==="ok"`, `warn` otherwise), `"A small window opens. Follow it, then come back."`, button `Sign in` (`accent`) → `{do: "agylogin"}` (or opens `agypage` if missing).
  - `Check`: dot (`raised` / `working` / `ok`), `"One short test, then it says Connected"` → `{do: "agy"}`.
- **Footnote:** `"Without it, big jobs are searched one by one in your browser."` (`12 muted`).
- **Footer:** `Back` left; `Skip for now` (plain) + `Continue` (`accent`) right.

#### 04 Usual apps and own phrases
- **Main:** centered `640` column (`pad 0/160`, `gap 14`).
- **Heading:** `"Your usual apps"` / `"Optional. So “open my mail” opens the right one."`.
- **Apps card (`640x262`, `r18`, `pad 14/16`, `gap 10`):** 4 rows × 2 columns (`gap 16`), each selector `296x30`: `Browser`, `Mail`, `Calendar`, `Messages`, `Notes`, `Music`, `Documents`, `Main work app` (from `state.rows` & `state.defaults`, empty shows `"Choose…"`) → `{do: "set", v: {...}}`.
- **Your own phrases card (`640x167`, `r18`, `pad 14/16`, `gap 8`):** headers `"When I say"` (`180w`) / `"Do this"` (`420w`), editable field pairs `h 31`, `"+ Add another"` (`12 link`) → `{do: "set", v: {phrases}}`.
- **Hint:** `"Apps found on this Mac are filled in. Change them later in Settings."` (`12 muted`).
- **Footer (`h 31`):** `Back` left; `Skip for now` + `Continue` right.

#### 05 Try it
- **Main:** centered `520` column (`gap 18`).
- **Heading:** `"Hold right Option and talk"` / `"Try one now. Let go when you’re done. Any other key or click stops it."`.
- **Examples card (`520x185`, `r18`, four `45px` rows):**
  1. `“Open YouTube”` — right `"Done"` (`ok`) when tried
  2. `“Reply to Priya that I’ll come at five”` — right `"Asks first"` (`muted`)
  3. `“Put last week’s invoices in one folder”`
  4. `“Should I buy the Air or the Pro?”` — right `"~40 s"` (`muted`)
- **Key detector (`520x42`, `r12`, `stroke: link/1`, `pad 10/14`):** `icon/wave 18x18` + live `now.words` (e.g. `Listening… “open youtube”`).
- **Footer:** `Back` left; `Open Adaskive` (`126x34`, `accent`) right → `{do: "set", v: {setup: "done"}}` then opens main window.

### Main Window Screens (`state.setup === true`)

Shared sidebar (`240x760`): `Night sky header`, `Brand header`, `Search`, history groups (`Today`, `Yesterday`, `Older` with count + `"Show 25 more"`), `Status` box (`Ready` / `Cannot work yet` + `"Hold right Option to talk"`), footer nav (`What it can do`, `Memory`, `Settings`, `Usage limits` with mini-meter, `Quit` → `{do: "quit"}`).

#### 10 First day (empty home)
- **Header:** `Adaskive / New`.
- **Empty area (`594px` high, centered, `gap 12`):** `"What should we do, {name}?"` (or `"What should we do?"` when no name, `22 Bold`), `"Everything you ask shows up on the left, with the steps it took."` (`13 muted`), 3 starter prompt pills (`r10`, `surface`, `stroke: hairline/1`, `pad 8/14`): `“Open YouTube”`, `“Make a note: buy milk”`, `“What’s on my calendar tomorrow?”`.
- **Sidebar:** `Today` → `"   Nothing yet"`.
- **Notice variant (from `design_screens.md` / `flow.png`):** shows the single active notice banner at the top of `Main`, and sidebar status dot turns `bad` with `"Cannot work yet"`.
- **Composer:** `"Hold right Option and say what you want"`.

#### 06 History (answered job + Steps panel)
- **Header (`600x52`):** `Adaskive / {title}`, right `icon/panel`.
- **Thread (`pad 16/32`, `gap 18`):** right-aligned user bubble (`r16`, `surface`, `pad 10/16`), verdict heading (`17 Bold`), body (`13.5 Regular`), bullet lines (`•` `Why:` / `Risk:`), saved-note line (`"Full answer saved in"` + `Notes` link + `"and checked."`), meta row (`icon/copy` → `{do: "copy", v}`, `icon/again`, timestamp + duration e.g. `"7:42 pm · 41 s"`).
- **Composer:** `"Hold right Option to ask a follow-up"`.
- **Steps panel (`360x760`):** header (`"Steps"`, `"Done · {secs} s"`, `icon/x`), list (`pad 8/18`, `gap 18`) of steps with `icon/check`, title (`13 SemiBold`), duration (`11.5 muted`), description (`12 muted`), optional chip (`Calculator`, `agy`, `Notes`).

#### 14 History with Undo
- Same layout as `06`. Adds:
  - **Moved files card (`536x124`, `r12`, `surface`, `pad 6/14`):** up to 3 filenames (`12.5 Regular text`, `h 28` rows) + `"and N more"` (`muted`).
  - **Undo button (`84x31`, `raised`, `r8`, `gap 6`):** `icon/undo 15x15` + `"Undo"` beside timestamp; **only shown when item `u === state.undo && state.undo !== 0`** → `{do: "undo"}`.
  - **Steps undo tags (`11.5 Medium muted`):** `"Only looked, nothing to undo"` or `"Can be undone"`.
  - *(Screen `15 History, cannot be undone`, in `design_screens.md`/`flow.png` only: omits the button and shows muted line `"A sent mail cannot be undone."`)*

#### 07 What it can do
- **Header:** `Adaskive / What it can do`.
- **Body (`pad 20/140`, `gap 18`, `680` col):** heading `"What it can do"` / `"Say it like you would to a person."`. 3×2 grid of `334x105` `r14` cards (`gap 12`):
  1. `Apps and windows` — `"Open, switch and use menus."` — `“Open TextEdit and type buy milk”`
  2. `Files` — `"Find, move, rename. Delete goes to the Bin."` — `“Put last week’s invoices in one folder”`
  3. `Mail and messages` — `"Read and write. Asks before sending."` — `“Reply to Priya that I’ll come at five”`
  4. `Web and videos` — `"Search, read pages, fill in forms."` — `“Find the cheapest flight to Pune”`
  5. `Big questions` — `"Several searches at once, then a verdict."` — `“Compare these two laptops”`
  6. `Your shortcuts` — `"One phrase for a whole routine."` — `“Start my morning”`
- **Footer line:** `"It always asks before paying, entering a password, giving access, or anything that can’t be undone."` (`12 muted`).

#### 08 Memory
- **Header:** `Adaskive / Memory`.
- **Body (`pad 20/140`, `gap 24`, `680` col):** heading `"Memory"` / `"Only short text is kept, no audio. Remove anything, any time."`; right button `Clear all` (`72x33`, `surface`, `stroke: hairline/1`) → `{do: "forgetall"}`.
- **Three `r12` cards (rows `h 40`, `pad 10/16`, `icon/x 14x14` right):**
  1. `Your phrases` (with right `"+ Add"` `12 SemiBold link`) → edit via `{do: "set", v: {phrases}}`.
  2. `Usual apps` → clear via `{do: "set", v: {key: ""}}`.
  3. `Learned from older jobs` (`state.learned`) → delete row via `{do: "forget", t, i}`.

#### 13 Usage limits (modal sheet)
- Opens over the window with `#000000@0.35` dim (no blur filter at runtime).
- **Sheet (`1040x660`, centered `80,50`, `fill: window`, `stroke: hairline/1`, `r18`, shadow `0 24px 60px rgba(0,0,0,0.50)`).**
- **Top bar (`h 56`, `pad 0/24`, `gap 12`):** `"Usage"` / `"/"` / `"All providers"` + chevron; right `"Limits"` pill (`67x30`, `surface`, `r8`), expand icon (`16x16`), close `icon/x` (`16x16`).
- **Providers area (`pad 24/96`, `gap 10`, `846` col):**
  - `Gemini key`: bar card `This minute` (`846x96`, `r14`, `pad 16/22`, bar `560x42`, `r8`, track `raised`, fill `#4f6280`, pace tick `3x36` `text`, reset pill `sidebar` `r6`). **No `Today` bar** (no daily limit known; see Section 10).
  - `Antigravity`: rows from `usage.rows` (fetched on open via `{do: "usage"}`), each `846x114` `r14` card (`name`, `{left}% left`, reset pill from `reset` Unix seconds, bar fill `#5a5173`).

#### 16 Settings, new items
- **Header:** `Adaskive / Settings`.
- **Body (`pad 20/140`, `gap 18`, `680` col; scrolls inside `Main`):** `"Settings"` / `"Changes are saved as you make them."`.
- **General (`r12`):**
  - `Your name` (`"Used to greet you and sign drafts"`) — raised pill button
  - `Talk key` (`"Hold it while you speak"`) — **read-only text badge** `"right Option"` (not a button)
  - `Start when the Mac starts` — switch → `{do: "login", on}`
  - `Pause music while I talk` — switch → `{do: "set", v: {quiet: "off"|""}}`
  - `Listen with my earbuds` (`"Off: uses the Mac’s microphone, starts faster and music stays clear"`) — switch → `{do: "set", v: {mic: "earbuds"|""}}`
  - `Usual apps and phrases` (`"Which apps to open, and your own short phrases"`) — `Change` button (opens screen `04` view)
- **Connections (`r12`):**
  - `Gemini key` (`"Saved in your Keychain"`) — `Replace`
  - `agy` (`"Signed in with Google"`) — `Sign out` → `{do: "agylogout"}`
- **Access (`r12`):**
  - `Microphone and Accessibility` (`"Both allowed"`) — `Open System Settings` → `{do: "ax"}` / `{do: "mic"}`
- **This app (`r12`):**
  - `Clear history` (`"Removes all jobs and answers from this Mac"`) — `Clear history` (`bad` outline) → opens dialog `17`
  - `Quit Adaskive` (`"The talk key stops working until you open it again"`) — `Quit` (`raised`) → `{do: "quit"}`

#### 20 Problems, notice variants
Shown one at a time at the top of `Main` (priority: `access` → `key` → `limit` → `helper`):
- **Gemini key (`bad` dot):** `"The Gemini key does not work"` — button `Change key` (`accent`).
- **Free limit (`warn` dot):** `"Free limit reached. Say it again in {secs} s."` — no button; the seconds count down in the page, then the notice goes.
- **Helper (`warn` dot):** `"The helper agy is not set up. Small jobs work without it."` — button `Set up` (`raised`).
- **Accessibility (`bad` dot):** `"Adaskive cannot work yet. Turn on Accessibility."` — button `Open System Settings` (`accent`).

#### 17 Clear history dialog
- Backdrop `night@0.65`, centered `380x163` `r14` dialog.
- Title: `"Clear all history?"`
- Body: `"{count} jobs and their answers go away for good. Files are not touched."`
- Buttons: `Keep it` (`76x33`, `accent`, closes dialog) and `Clear history` (`115x35`, `bad` outline, sends `{do: "clear"}`).

---

## 8. Floating Panel

- **Position:** top centre of the main screen, directly under the menu bar, **8 px gap**.
- **Shell rules:** `fill: sidebar`, `r22`, shadow `0 2px 8px rgba(0, 0, 0, 0.22)`.
  - **Small width:** `280 px` (hugs shorter states: `98`, `141`, `153`, `180`, `232`, `233`).
  - **Wide width:** `360 px` (questions, sign in, delete, order, booking, warning lines, long answer, last answer, problem banners with button).
  - **Heights:** single-row pill `44 px`, two-row pill `56 px`, wide cards hug content.
  - **Padding:** `pad 0/9/0/9` (`padRight 18` when there is no Stop button); wide cards `pad 10/9/14/9` (answer cards `pad 10/9/10/9`).
  - **Slots:** `28x28` sign on the left, `26x26` `Stop button` on the right (`Cmd::Stop`, or `Cmd::Hide` when nothing is running).
- **Edge rules:** `edge / 1` default; `accent / 2` for `Using an app` and `Waiting for page`; `warn / 1.5` for `Delete`, `Order`, `Booking`, `Order with differences`.
- **Movement:** old text fades out `0–0.09 s`, panel frame morphs `0–0.28 s`, new text fades in `0.11–0.29 s`. With **Reduce motion** enabled: single `0.15 s` cross-fade only.
- **Voice level bars:** the three bars in `Listening` / `Speak now` scale vertically from `Ui::Level(v)` (real mic RMS). *(See Section 11 regarding 3 vs 4 bars in `Kind=bars`.)*

### All 28 States

| # | State | Size (WxH) | Edge | Sign | Text(s) | Buttons | Stays | `Ui` / `Cmd` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `Starting` | `280x44` | `edge/1` | `dots` | `"Okay, starting"` | Stop | Until ready | `Ui::Starting` / `Cmd::Stop` |
| 2 | `Speak now` | `280x44` | `edge/1` | `bars` | `"Speak now"` | Stop | While key held | `Ui::Listening` / `Cmd::Stop` |
| 3 | `Tell yes or no` | `280x44` | `edge/1` | `bars` | `"…tell me yes or no"` | Stop | While key held | `Ui::Words(s)` / `Cmd::Stop` |
| 4 | `Understood` | `280x56` | `edge/1` | `dots` | `"Understood"` / `{words}` | Stop | Until working | `Ui::Working("Understood")` / `Cmd::Stop` |
| 5 | `Heard nothing` | `280x56` | `edge/1` | `problem` | `"I heard nothing"` / `"Hold right Option and say it again"` | Stop | `4 s` | `Ui::Hint(s)` / `Cmd::Hide` |
| 6 | `Using an app` | `280x56` | `accent/2` | `pointer` | `"Opening {app}"` / `“{words}”` | Stop | While acting | `Ui::Working(s)` / `Cmd::Stop` |
| 7 | `Waiting for page` | `280x44` | `accent/2` | `dots` | `"Waiting for the page to load"` | Stop | While loading | `Ui::Working(s)` / `Cmd::Stop` |
| 8 | `Searching` | `280x56` | `edge/1` | `search-1` (`0..2`) | `"Searching, {n} of {m} done"` / `"You can go on using your Mac"` | Stop | While searching | `Ui::Working(s)` / `Cmd::Stop` |
| 9 | `Deciding` | `280x56` | `edge/1` | `search-3` | `"Making up my mind"` / `"You can go on using your Mac"` | Stop | While deciding | `Ui::Working(s)` / `Cmd::Stop` |
| 10 | `Stopped` | `153x56` (hug) | `edge/1` | `stopped` | `"Stopped"` / `"You have control"` | None | `2 s` | `Ui::Stopped` |
| 11 | `Which one` | `360x194` | `edge/1` | `question` | `q` + foot `"Click one, or hold the key and say it"` | 2 choice rows (`raised`) + Stop | Until answered | `Ui::Ask(q, choices, false)` / `Cmd::Answer(i)` |
| 12 | `Sign in` | `360x202` | `edge/1` | `lock` | `"You are not signed in on {site}"` / `"Please sign in there yourself.\nI never type passwords."` | `"I have signed in"` (`accent`), `"Go on without an account"` (`raised`), `"Stop here"` (plain), Stop | Until answered | `Ui::Ask(q, choices, false)` / `Cmd::Answer(i)` |
| 13 | `Delete` | `360x113` | `warn/1.5` | `risk` | `"Delete {name}?"` / `"This cannot be undone."` | `"Keep it"` (`accent`), `"Delete"` (`bad/1.5` outline), Stop | Until answered | `Ui::Ask(q, choices, true)` / `Cmd::Answer(0\|1)` |
| 14 | `Order` | `360x283` | `warn/1.5` | `risk` | `"Before I order this"`, rows, `Total`, foot `"Return and Escape never order."` | `"Don’t order"` (`accent`), `"Order for {total}"` (`warn/1.5` outline), Stop | Until answered | `Ui::Ask(q, ["Don’t", "Go ahead"], true)` / `Cmd::Answer(0\|1)` |
| 15 | `Booking` | `360x276` | `warn/1.5` | `risk` | `"Before I book this"`, rows, `Total`, foot `"Return and Escape never book."` | `"Don’t book"` (`accent`), `"Book for {total}"` (`warn/1.5` outline), Stop | Until answered | `Ui::Ask(q, ["Don’t", "Go ahead"], true)` / `Cmd::Answer(0\|1)` |
| 16 | `Order with differences` | `360x333` | `warn/1.5` | `risk` | Same as `Order` + amber `Careful:` warning boxes above `Total` | `"Don’t order"` (`accent`), `"Order for {total}"` (`warn/1.5` outline), Stop | Until answered | `Ui::Ask(q, ["Don’t", "Go ahead"], true)` / `Cmd::Answer(0\|1)` |
| 17 | `Done` | `98x44` (hug) | `edge/1` | `check` | `"Done"` | None | `2.5 s` | `Ui::Done("", false)` |
| 18 | `Done with Undo` | `280x56` | `edge/1` | `check` | `"{what}"` / `"{detail}"` | `"Undo, 10 s"` (`85x30`, `raised`, `r15`), Stop | `10 s` | `Ui::Done(what, true)` / `Cmd::Undo` |
| 19 | `Undoing` | `141x44` (hug) | `edge/1` | `dots` | `"Undoing"` | Stop | Until done | `Ui::Working("Undoing")` / `Cmd::Stop` |
| 20 | `Undone` | `180x44` (hug) | `edge/1` | `undo` | `"{s}"` (e.g. `"All 12 files are back"`) | None | `2.5 s` | `Ui::Undone(s)` |
| 21 | `Cannot undo` | `232x56` (hug) | `edge/1` | `problem` | `"This cannot be undone"` / `"{reason}"` | Stop (`Hide`) | `4 s` | `Ui::Problem(s)` / `Cmd::Hide` |
| 22 | `Short answer` | `233x44` (hug) | `edge/1` | `lines` | One-line answer | Stop (`Hide`) | `5 s` min | `Ui::Answer(s)` / `Cmd::Hide` |
| 23 | `Long answer` | `360x138` | `edge/1` | `lines` | 4–5 lines (`13/19`, `272w`) | `"Open in Adaskive"` (`link`), `"Copy"` (`56x28`, `raised`, `r14`), Stop (`Hide`) | `5–25 s` (175 wpm), pauses on hover | `Ui::Answer(s)` / `Cmd::Open`, `Cmd::Copy`, `Cmd::Hide` |
| 24 | `Last answer again` | `360x158` | `edge/1` | `lines` | `"Your last answer, {ago}"` (`11.5 muted`) + answer | `"Open in Adaskive"`, `"Copy"`, Stop (`Hide`) | `5–25 s`, pauses on hover | `Ui::Again(s, ago)` / `Cmd::Open`, `Cmd::Copy`, `Cmd::Hide` |
| 25 | `Key does not work` | `360x56` | `edge/1` | `problem` | `"Wrong Gemini key"` / `"Paste a new one to go on"` | `"Change key"` (`95x30`, `accent`, `r15`), Stop (`Hide`) | `6 s` | `Ui::Problem(s)` / `Cmd::Fix`, `Cmd::Hide` |
| 26 | `Free limit` | `280x56` | `edge/1` | `dots` | `"Free limit reached"` / `"Say it again in {n} s"` (counts down; the job is over, so the app does not go on by itself) | x | Until 0 | `Ui::Problem(s, Fix::Wait(n))` / hide |
| 27 | `Helper missing` | `360x56` | `edge/1` | `problem` | `"The helper is missing"` / `"Big questions take longer without it"` | `"Set it up"` (`75x30`, `accent`, `r15`), Stop (`Hide`) | `6 s` | `Ui::Problem(s)` / `Cmd::Fix`, `Cmd::Hide` |
| 28 | `Accessibility off` | `360x56` | `edge/1` | `problem` | `"Adaskive cannot work yet"` / `"Accessibility is off"` | `"Turn it on"` (`81x30`, `accent`, `r15`), Stop (`Hide`) | `6 s` | `Ui::Problem(s)` / `Cmd::Fix`, `Cmd::Hide` |

### Wide Card Layout Measures (`width: 360px`)

All wide cards: `Header` (`340` wide, `H gap 7`: `28x28` sign, `272` text column, `26x26` Stop button), `Body` (`340` wide, `pad 0/7`, `326` inner width).

- **Question (`Which one`):** choice rows `326x51`, `fill: raised`, `r12`, `pad 8/12`, `gap 1` (`13 SemiBold text` + `11.5 Regular muted`). Footer text `11.5 muted` (`gap 6`).
- **Sign in:** stacked full-width buttons `326w`, `gap 6`: primary `h 34` `r17` `accent`, secondary `h 34` `r17` `raised`, tertiary `h 28` `r14` plain `muted`.
- **Delete:** side-by-side buttons `gap 8`, `h 34`, `r17`: safe left (`157w`, `accent`), destructive right (`160w`, `stroke: bad/1.5`).
- **Order / Booking:** key-value rows `gap 8` between rows, `H gap 12`: label `62w` (`12 Regular muted`), value `251w` (`13 Medium text`, optional second line `11.5 Regular muted`). `1px` `hairline` divider. `Total` row: left `"Total"` (`13 SemiBold`), right amount (`20 SemiBold`) + optional `"with ₹40 delivery"` (`11.5 muted`). Buttons `padTop 4`, `gap 8`, `h 36`, `r18`: safe left (`157w`, `accent`), confirm right (`160w`, `stroke: warn/1.5`). Foot `11.5 muted`.
- **Warning lines (`Careful:`):** full-width `325x30` box, `fill: raised`, `r6`, `pad 7/10`, `H gap 8`, left bar `3x16` `fill: warn` `r1.5`, text `12.5 SemiBold warn`. Never hide any unknown line from `q`: render it as its own row.
- **Long answer / Last answer again:** body `13/19` (`272w`). Footer `340x28`, `padLeft 35`: `"Open in Adaskive"` (`12 SemiBold link`) left, `"Copy"` (`56x28`, `raised`, `r14`) right.

---

## 9. Night Sky Header

Static `240x132` header behind `Brand header` (`0,0`). Uses **only static CSS radial/linear gradients and small positioned dots** (no `filter: blur`).

```css
.night-sky {
  position: absolute;
  top: 0;
  left: 0;
  width: 240px;
  height: 132px;
  overflow: hidden;
  background:
    radial-gradient(ellipse 19px 14px at 182px 10px, rgba(255, 255, 255, 0.22), transparent 70%),
    radial-gradient(ellipse 50px 33px at 180px 11px, rgba(118, 83, 132, 0.72), transparent 70%),
    radial-gradient(ellipse 105px 75px at 195px 25px, rgba(84, 42, 105, 0.85), transparent 72%),
    radial-gradient(ellipse 37px 21px at 49px 87px, rgba(118, 83, 132, 0.55), transparent 72%),
    radial-gradient(ellipse 40px 20px at 16px 100px, rgba(118, 83, 132, 0.35), transparent 72%),
    radial-gradient(ellipse 42px 18px at 112px 104px, rgba(118, 83, 132, 0.28), transparent 72%),
    linear-gradient(to bottom, transparent 78px, var(--sidebar) 132px),
    var(--night);
  pointer-events: none;
}
```

### Stars (14 dots, `border-radius: 50%`, `#ffffff`)

| x, y | Size (px) | Opacity |
| --- | --- | --- |
| `11, 13` | `1.6` | `0.95` |
| `30, 23` | `1` | `0.50` |
| `57, 9` | `1` | `0.60` |
| `83, 12` | `1.4` | `0.80` |
| `118, 8` | `1` | `0.55` |
| `137, 23` | `1.2` | `0.75` |
| `152, 40` | `1` | `0.45` |
| `191, 11` | `1` | `0.60` |
| `207, 23` | `1.4` | `0.70` |
| `222, 31` | `1` | `0.50` |
| `99, 33` | `1` | `0.35` |
| `171, 61` | `1` | `0.40` |
| `46, 45` | `0.9` | `0.35` |
| `214, 66` | `1` | `0.35` |

### Sparkles (4 crosses, `0.7 px` thick `#ffffff` at `0.80` opacity)

- Center `(130.5, 45.5)`, span `5x5`
- Center `(199.5, 33.5)`, span `5x5`
- Center `(234, 11)`, span `4x4`
- Center `(109.5, 52.5)`, span `3x3`

---

## 10. Real Data Rules

- **Long titles:** single line, `text-overflow: ellipsis` (`…` at the end).
- **Empty user name:** greet `"What should we do?"` (no trailing comma).
- **Missing answer:** omit the answer block cleanly; show only user prompt and status/timestamp.
- **No steps:** show `"No steps recorded."` (muted) or keep the Steps panel closed until steps exist.
- **500 history items:** render only the visible window (default first `25` in `Older`, expanded by `"Show 25 more"`). Never dump 500 DOM rows at once.
- **Talk key:** always **right Option**. Show it as static text/keycap, never as a clickable button.
- **Composer mic circle:** status sign only, **not a button**.
- **Usage limits:**
  - Gemini `This minute`: bar showing `now.tokens` out of `65000` (`now.limit`).
  - Gemini **has NO known daily limit**: do **not** show a `"Today"` bar.
  - Antigravity (`agy`): rows come strictly from `usage.rows` (`name`, `left` percent, `reset` Unix seconds). If `usage` has `error` or empty rows, show the error/empty message—never invent numbers.
- **Undo button:** visible only on the history item where `item.u === state.undo && state.undo !== 0`.
- **Notices:** show at most one at a time, first match: `access` → `key` → `limit` → `helper`.

---

## 11. Contradictions Found in Exports

1. **Small panel width:** `design_panel.md` says `small = 300 max`; `export3.txt` draws fixed `280` (hugging shorter states down to `98`). **Chosen:** `280 px` default width (hug when shorter, max `300 px`).
2. **Listening bars count:** `export3.txt` `Kind=bars` defines **4** vertical bars (matching current `overlay.rs`), while the spec/prompt describe **3** bars moving with voice level. **Chosen:** keep the exact 4-bar SVG path in Section 5, and animate the **3** active bars with real voice level on the live panel.
3. **Sample user name:** `export1.txt` uses `"Adarsh"`, `export2.txt` screen `16` and `export3.txt` use `"Asha"` / `"Asha Rao"`. **Chosen:** always display `settings.name`, or `"What should we do?"` when empty.
4. **Button heights & line heights:** `export1.txt` screens `01–03, 05` use `155%` line height (`h 34`); `export1.txt` screen `04` and `export2.txt` screens `14, 17` use `auto` (`h 31`, `33`, `35`). **Chosen:** `1.55` line height; `h 34` primary/footer/dialog, `h 28` notice, `h 27` settings (`29` bordered), `h 30/34/36` panel.
5. **Card border & radius:** `export1.txt` screen `04` omits `stroke:hairline/1` on `r18` cards; `export2.txt` mixes `r14` (`07`), `r12` (`08`, `16`), and unstroked `r12` (`14` moved files). **Chosen:** always `stroke: hairline/1`; `r18` setup/composer, `r14` feature/usage, `r12` list/settings/moved-files.
6. **Settings frame height:** `export2.txt` screen `16` is `1200x1034`. **Chosen:** window remains `1200x760`; Settings `Body` scrolls vertically.
7. **Screen 13 blur & `Today` bar:** `export2.txt` screen `13` has `fx:LAYER_BLUR 14` and a Gemini `Today` (`64% left`) bar. **Chosen:** no blur filter; omit `Today` bar (no known daily limit).
8. **Problem wording across Notice vs Panel:** Notice uses longer sentences (`"The Gemini key does not work"`, `"The helper agy is not set up. Small jobs work without it."`); Panel uses compact text (`"Wrong Gemini key"`, `"The helper is missing"`). **Chosen:** keep each surface's exported wording.
9. **`Done with Undo` button label:** `design_panel.md` says `"Undo"`; `export3.txt` says `"Undo, 10 s"`. **Chosen:** `"Undo, {n} s"` countdown.
10. **Money button labels vs `wiring.md`:** `wiring.md` passes `["Don’t", "Go ahead"]`; `export3.txt` shows `"Don’t order"` / `"Order for ₹1,839"` and `"Don’t book"` / `"Book for ₹980"`. **Chosen:** render `choices[0]` (safe) and `choices[1]` (confirm); format order/booking labels when provided.
11. **`Stop button` & `icon/x` sizes:** `Stop button` is `26x26` `r14` with `12x12` `icon/x` stroke `2`; standalone `icon/x` is `15x15` (`14` on Memory, `16` on Usage) stroke `1.8`. **Chosen:** `border-radius: 50%` on `26x26`, exact exported icon size per context.
12. **Dim backdrop colours:** screen `13` uses `#000000@0.35`; screen `17` uses `night@0.65`. **Chosen:** keep each as exported.
13. **Setup step count:** existing `app.html` has 6 steps; `export1.txt` has 5 steps (`"1 of 5"`). **Chosen:** 5 steps as exported.
14. **`accent/2` edge scope:** `design_panel.md` says only mouse/keyboard use gets `accent/2`; `export3.txt` puts `accent/2` on both `Using an app` and `Waiting for page`. **Chosen:** keep `accent/2` on both states.
15. **Unnamed vector icons:** `export1.txt`/`export2.txt` contain 5 small icons (`Usage limits` sidebar gauge, Usage expand, Gemini key, Antigravity, reset clock) without exported `path:` strings in `export3.txt`. **Chosen:** documented as boxes only; do not invent Figma paths.
16. **Current `window.rs` appearance & size:** `window.rs` currently uses `780x600` light (`NSAppearanceNameAqua`). **Chosen:** `1200x760` (min `860x600`), always dark (`NSAppearanceNameDarkAqua`), transparent title bar.
17. **Current `app.html` message names:** `app.html` sends `{do: "apps"}` and `{do: "state"}` without `h`. **Chosen:** follow `wiring.md` (`{do: "set", v}`, `{do: "state", h}`).
18. **Night sky blurred ellipses:** `export3.txt` uses `fx:LAYER_BLUR`. **Chosen:** static CSS radial/linear gradients (zero blur filter).

---

## 12. Wiring (copied word for word from `wiring.md`)

## Wiring: how the window, the panel and the app talk

One rule: the page and the panel only show and ask. Everything they show comes from the app; they never invent a number, a state or a success.

### Page → app
`webkit.messageHandlers.app.postMessage(JSON.stringify({do: ...}))`

| do | more fields | what happens |
|---|---|---|
| `state` | `h`: the history version the page has (0 at first) | app answers with `state`; `history` is in it only when it is newer than `h` |
| `key` | `v`: the pasted key | app tests it with Google, answers `key` |
| `keypage`, `agypage` | | opens Google's key page / the agy page in the browser |
| `agy` | | checks the helper (up to 30 s), answers `agy` |
| `agylogin`, `agylogout` | | sign in opens a small window; sign out answers `note` and `state`. The page asks first: "This signs agy out on this whole Mac, also for other programs." |
| `ax`, `mic` | | asks for the permission or opens the right page of System Settings |
| `set` | `v`: object of changed settings, strings only: `name`, `phrases`, `browser`, `mail`, `calendar`, `chat`, `notes`, `music`, `files`, `main`, `mic` ("earbuds" or ""), `quiet` ("off" or ""), `setup` ("done") | saved at once, answers `saved` and `state` |
| `login` | `on`: true/false | start with the Mac |
| `undo` | | takes back the last job (only while `state.undo` is not 0), answers `undone` with one plain sentence |
| `forget` | `t`, `i` | removes one learned line: job time `t`, line `i` |
| `forgetall` | | removes everything learned and the phrases and usual apps. The page asks first, with the same dialog as Clear history |
| `usage` | | asks agy for its limits (about 8 s), answers `usage` |
| `copy` | `v`: text | puts the text on the clipboard |
| `clear` | | clears the history (after the page's own question) |
| `close`, `quit` | | closes the window / quits the app |

### App → page
The app calls `show(m)`; `m` has one or more of these keys.

- `state`: `{ key: bool, agy: bool, agyState: "ok"|"missing"|"signin"|"checking"|"", ax: bool, mic: "yes"|"ask"|"no", login: bool, setup: bool (first start is finished), settings: {…strings as above}, rows: [[key, label, hint]…8], apps: [names of installed apps], defaults: {browser, mail}, h: number, history?: […], undo: number, learned: [{t, i, text}], now: {…}, problem: null | {kind: "key"|"limit"|"helper"|"access", secs?: number} }`
- `history` items, oldest first: `{ t: end time in Unix seconds, text: the user's words, title?: short goal, how: "done"|"stopped…"|a problem in words, answer?: text, secs?: whole job, steps?: [{ what: text, secs: number, app?: name }], u?: number }`. Older items have only `t`, `text`, `how` and maybe `answer`. The Undo button shows only on the item whose `u` equals `state.undo` (and is not 0).
- `now` (also sent alone, whenever it changes): `{ state: "idle"|"listening"|"working"|"asking", text: what the panel shows now, words: the words understood so far, tokens: used in the last 60 s, limit: 65000 }`
- `key`: "ok" or the reason; `agy`: "ok"|"missing"|"signin"; `saved`: bool; `note`: a sentence to show; `undone`: a sentence.
- `usage`: `{ rows: [{name, left: percent, reset: ISO time text or ""}], error?: sentence }`
- `go`: where to go now: "answer" (the newest item of the list), "key", "helper", "access". It can come together with `state`.
- `changed`: true: the list may be newer, ask for `state` with the `h` you have.

### What decides the notice (one at a time, first match)
`access` (Accessibility or microphone off) → `key` (Google refused it) → `limit` (with seconds) → `helper`.

### Rust side for the panel
`Ui` in `main.rs` is the only way to show something on the panel; `Cmd` is the only way back.
- `Ui::Starting, Ready, Listening, Hint(s), Working(s), Ask(q, choices, risky), Answer(s), Again(s, ago) /* last answer once more */, Done(what, undo) /* what may be empty or have a second line; undo: show the button */, Undone(s), Stopped, Problem(s, fix) /* s may have a second line */, Level(v), Words(s), Ring(rect)`; `Fix::{No, Key, Wait(seconds), Helper, Access}`
- `Cmd::Stop, Cmd::Answer(i), Cmd::Undo`. The other buttons need no job and are done by the panel itself on the main thread: Copy = `window::copy(text)`, Open in Adaskive = `window::show_at("answer")`, the bright button of a problem = `window::show_at("key" | "helper" | "access")`, x with nothing to stop = hide.
- A money question arrives as `Ui::Ask(q, ["Don’t", "Go ahead"], true)` where `q` has lines `Item: …`, `Date: …`, `Total: …`, `Account: …`, `Careful: …`. The panel only lays these lines out; a line it does not know is shown as it is, never dropped. Choice 0 is always the safe one.
