---
id: TASK-369
title: The health circle lies on top of the unit, and no health line is shown
status: In Progress
assignee: []
created_date: '2026-12-24T11:53:00Z'
updated_date: '2026-12-24T12:50:00Z'
labels: []
dependencies: []
ordinal: 567000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: units still have a health line indicator, the circle should be enough; and the circle should be on top of the unit, up on it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 No health or shield line is drawn over any unit or building
- [ ] #2 The selection halo lies at the top of the unit's model, not under it, and the unit does not hide it
- [x] #3 A test covers the halo's height
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
The bar and its shield line are gone. The user found the halo at the disc's own height (its #^^0 part) still low and often hidden, so it now floats at least half a cell (16) over the top of its model's first frame, or at the disc's height where that is higher, and is drawn on the screen over the scene, as the chevrons are, so nothing in the world hides it. This departs from GAME.EXE on purpose. Checked for every model on the disc by every_models_halo_floats_clear_of_its_top. Awaiting the user's look for #2.
<!-- SECTION:NOTES:END -->
