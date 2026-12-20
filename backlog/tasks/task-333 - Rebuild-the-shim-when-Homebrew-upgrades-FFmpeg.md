---
id: TASK-333
title: Rebuild the shim when Homebrew upgrades FFmpeg
status: Done
assignee: []
created_date: '2026-12-20T20:17:00Z'
updated_date: '2026-12-20T20:17:00Z'
labels: []
dependencies: []
ordinal: 531000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
build.rs keeps pkg-config's versioned Cellar paths; after a Homebrew upgrade removes them, linking fails with 'library avformat not found' until build.rs is touched.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Cargo reruns build.rs when FFmpeg's include or lib folder changes or disappears
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
build.rs asks Cargo to rerun it when the include and lib folders pkg-config names change or go, or PKG_CONFIG_PATH changes, so an FFmpeg upgrade no longer leaves a stale link path.
<!-- SECTION:FINAL_SUMMARY:END -->
