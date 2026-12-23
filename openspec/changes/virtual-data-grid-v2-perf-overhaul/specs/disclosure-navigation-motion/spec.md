# Delta: disclosure-navigation-motion

## MODIFIED Requirements

### Requirement: Pure-scroll friendly Anchor two-way scroll-spy
`Anchor::bind_viewport` MUST observe viewport geometry without attaching `.drawn_rect_into(...)` so enclosing scroll containers retain Rune's `pure_scroll_stamp` fast path. Passive scroll-driven active-link updates inside `Anchor::bind_target` and `Anchor::bind_target_tx` SHALL emit `tx.instant()` so fast scrolling never triggers redundant `matched` ink-bar animations mid-scroll, while explicit link clicks MUST retain `tx.animated()` smooth glide and ink-bar flight.

#### Scenario: Scrolling across Anchor-bound sections preserves instant active sync without blocking pure-scroll
- **WHEN** a user scrolls continuously across multiple sections bound via `Anchor::bind_viewport` and `Anchor::bind_target_tx`
- **THEN** viewport bounds update without setting `drawn_rect_wrote`, active link updates accurately on threshold crossings using `tx.instant()`, and clicking any Anchor link still smoothly glides the viewport and ink bar
