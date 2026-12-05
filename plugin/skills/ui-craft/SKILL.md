---
name: ui-craft
description: Use whenever you build or change a user interface (web page, app screen, component, email, landing page). The basics every screen must get right before anything else - alignment of icons and text, spacing, sizes and distribution - and how to check them.
---

# Alignment and spacing come first

A screen with a nudged icon or uneven gaps looks broken, however good the rest is. Get these right in the shared
styles, once, not per screen.

## Icons beside text
- An icon in front of text sits on the middle of the text's **first line**, also when the text wraps:
  ```css
  .row { display: flex; gap: .5rem; align-items: center; }
  .row > .icon { flex: none; height: 1lh; display: inline-flex; align-items: center; } /* one line tall, centred */
  .row.top { align-items: flex-start; }  /* multi-line rows: the icon stays with the first line */
  ```
  In other stacks the same idea: SwiftUI `Label` or `HStack(alignment: .firstTextBaseline)`, Compose
  `Row(verticalAlignment = Alignment.CenterVertically)` with the icon sized to the text's line height, React Native a row
  with `alignItems: 'center'` and the icon's height = the text's `lineHeight`.
- Never fix a misaligned icon with `padding-top: 1px`, `margin-top: -2px`, `top: 2px` or `vertical-align: -3px`: it breaks
  at the next font size or zoom. Fix the row.
- One icon size per text size (about 1.15 to 1.25 × the font size), from one set, the same stroke width everywhere.

## Spacing and distribution
- One spacing scale (4 or 8 px steps, as variables), and only its values: gaps between siblings come from the parent's
  `gap`, not margins on children.
- Related things closer together than unrelated ones: a label sits nearer its field than the field above it.
- Rows of controls line up on one baseline and one height (buttons, inputs and selects in a row share a height).
- Columns and cards in a grid share edges: use grid (`grid-template-columns`) instead of hand-sized widths, and let the last
  row align left, not stretch.
- Text and its container: equal padding on both sides; a button's label is centred both ways.
- Nothing touches the edge of the screen on a phone: one page padding, the same on every screen.

## Check before saying it's done
1. Look at it: open the page in the Browser tab (`browser` `open`, then `shot`), at phone width (about 390 px) and desktop.
2. Find drift in code: grep the styles for `padding-top: 1px`, `margin-top: -`, `top: 1px`, `vertical-align:` and
   one-off pixel values outside the scale; replace them with the rules above.
3. Zoom to 200% (or the largest text size on phones): icons stay with their text, nothing overlaps or clips.
