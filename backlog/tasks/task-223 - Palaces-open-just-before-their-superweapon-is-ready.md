---
id: TASK-223
title: Palaces open just before their superweapon is ready
status: Done
assignee: []
created_date: '2026-11-29T11:51:00Z'
updated_date: '2026-11-29T11:59:00Z'
labels: []
dependencies: []
ordinal: 419000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The palace model's Move Start plays so that it ends as the charge completes, holds open until the launch, then the palace closes.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A palace plays its Move Start ending as its superweapon's charge completes
- [x] #2 It stays open until launched, then returns to standing
- [x] #3 Tests pass
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Palaces get charge_left from charge_superweapons; palace_frame plays Move Start ending as the charge completes, loops Move while ready, Move Stop after firing (HK, whose Move Stop is its open frame, stands at once). The HK warhead part hides while the palace stands. The Death Hand flies a curve that leaves the tube straight up and comes straight down; Hawk_B and Beserk_B (Continuous) land at once. Tests added; suite passes but for the pre-existing faction_screen_and_message_box_fit.
<!-- SECTION:FINAL_SUMMARY:END -->
