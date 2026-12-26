---
id: TASK-348
title: A saved game with the original computer opponent loads without a crash
status: Done
assignee: []
created_date: '2026-12-22T15:43:00Z'
updated_date: '2026-12-22T15:43:00Z'
labels: []
dependencies: []
ordinal: 546000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Loading the save 'game' panicked at original_ai.rs:1157 (index out of bounds): the archive's names came out of a HashMap, so the scripts' order, by which a tactic names its script, changed each run.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The scripts are read in the same order every run
- [x] #2 A saved tactic that fits no script of the data is let go, not a crash
- [x] #3 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
archive::names_in now sorts the names, so the original AI's scripts keep one order every run. Tactic::script looks up a tactic's script only if it is there with as many teams as the tactic has; one that fits none (a save from data read in another order) is let go. The user's save 'game' loads and plays on (checked with a temporary probe, since removed). Test: a_saved_tactic_that_fits_no_script_of_the_data_is_let_go.
<!-- SECTION:FINAL_SUMMARY:END -->
