---
id: TASK-376
title: >-
  A sonic wave hurts what it passes on every update, its own side too, as
  GAME.EXE's
status: Done
assignee: []
created_date: '2026-12-24T15:25:00Z'
updated_date: '2026-12-24T15:28:00Z'
labels: []
dependencies: []
ordinal: 574000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE's Continuous bullet (0x489240) deals its damage on every update it is within reach of someone, and once more at the point it was aimed at when its range is out; ours hit everyone once. So a sonic tank does far less friendly fire than the original's. Also check that the Devastator's rockets (DevRocket_B, Homing) chase their target.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A sonic wave hurts everyone within its reach on each update of its flight, and at its aim when it ends, as GAME.EXE does
- [x] #2 Its shooter's own side takes FriendlyDamageAmount of that, its allies all of it, and the shooter none
- [x] #3 The Devastator's rockets turn after a target that moves; its plasma flies straight
- [x] #4 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A sonic wave (pass_through, strike_with_sound) now strikes on every update of its flight and once more at its aim, as GAME.EXE's Continuous bullet: a tank driven straight through takes 4 or 5 strikes of 720, one of its own side's half that each, an ally's all of it, its sender none. It rides over the ground, and strikes a building while over its squares. The Devastator's rockets were flying with its plasma guns' DevPlasma_B, straight, at 20 an update and with plasma's damage: launch_walker_rockets now fires DevRocket_B, homing at 0.3 an update, at 28, for 600. Offsets are in docs/game-exe.md. Tests: a_sonic_wave_hurts_everyone_it_passes_on_every_update_and_its_own_side_by_half, a_sonic_wave_spares_its_own_side_by_half_but_not_its_allies, a_sonic_wave_strikes_as_often_however_the_time_is_cut, a_huge_walkers_rockets_chase_a_target_that_moves_aside.
<!-- SECTION:FINAL_SUMMARY:END -->
