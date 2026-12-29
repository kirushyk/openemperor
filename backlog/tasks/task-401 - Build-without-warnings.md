---
id: TASK-401
title: Build without warnings
status: Done
assignee: []
created_date: '2026-12-29T11:07:00Z'
updated_date: '2026-12-29T11:24:00Z'
labels: []
dependencies: []
ordinal: 599000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The build warns that UnitKind::altitude and Level::score are never used: only tests call them.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 cargo build --release and cargo check --all-targets give no warnings
- [x] #2 The game behaves as before
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
UnitKind::altitude and Level::score are called only by tests, so they are built only for tests. The release build and cargo check --all-targets give no warnings; all tests pass.
<!-- SECTION:FINAL_SUMMARY:END -->
