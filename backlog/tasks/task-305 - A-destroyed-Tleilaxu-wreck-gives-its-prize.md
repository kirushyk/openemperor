---
id: TASK-305
title: A destroyed Tleilaxu wreck gives its prize
status: Done
assignee: []
created_date: '2026-12-07T15:05:00Z'
updated_date: '2026-12-07T15:15:00Z'
labels: []
dependencies: []
ordinal: 501000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: destroying a Tleilaxu wreck now gives nothing, which is wrong.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Destroying a Tleilaxu wreck gives what GAME.EXE gives
- [x] #2 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
TLTransport's ObjectTypeWhenGone is LeechCrate (CrateGiftObject TLLeech); we had no leech crate. Added CrateKind::Leech (model crates\Crate_TL_Transport_H0.xbf, taken by its name: the ArtIni entry was not found), and the Tleilaxu wreck now leaves it.
<!-- SECTION:FINAL_SUMMARY:END -->
