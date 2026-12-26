---
id: TASK-347
title: The Devastator fires only its rockets at aircraft
status: Done
assignee: []
created_date: '2026-12-22T11:10:00Z'
updated_date: '2026-12-22T11:11:00Z'
labels: []
dependencies: []
ordinal: 545000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Its plasma (DevPlasma_B) is ground-only; only its rockets (DevRocket_B) are AntiAircraft. Its plasma still chose aircraft as targets, so it turned to them and held fire.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Its plasma never chooses an airborne target, told or not; its rockets do
- [x] #2 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Target choice now takes the weapon it chooses for (weapons::choose_target / nearest_enemy, via reaches): a Devastator's plasma passes over aircraft even when told to attack one, and picks the nearest ground enemy, while its launcher chooses with DevRocket_B's reach, aircraft included. Test: a_huge_walker_keeps_its_plasma_on_the_ground_with_an_aircraft_nearer.
<!-- SECTION:FINAL_SUMMARY:END -->
