---
id: TASK-363
title: Ship builds for macOS, Windows and Linux
status: To Do
assignee: []
created_date: '2026-12-22T19:47:00Z'
updated_date: '2026-12-22T20:21:00Z'
labels: []
dependencies: []
ordinal: 561000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle FFmpeg's libraries (LGPL, dynamically linked) or decode Bink ourselves; package a signed .app/.dmg, a Windows zip and a Linux AppImage.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each package runs on a machine without Homebrew or FFmpeg installed
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
The first-run screen draws its text with platform::system_mono_letters, which only the macOS shim provides; Linux and Windows need it too (or a built-in bitmap font). The Linux and Windows shims are also much smaller than macOS's: check what they draw before packaging.
<!-- SECTION:NOTES:END -->
