---
id: TASK-279
title: MCV deploys and packs up with the yard's original construction animation
status: To Do
assignee: []
created_date: '2026-12-06T04:39:00Z'
labels: []
dependencies: []
ordinal: 475000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE loads each building's construction model as its Xaf with _HC (the model name format %s%s_%c%c.xbf at 0x602f40, letters C0123 at 0x5c82e0). The construction yards' _HC models hold Construct (frames 0-191), Deconstruct (192-383) and Sell (384-575). An MCV deploying becomes a yard that assembles itself by Construct; packing up plays Deconstruct before the MCV drives off. The _HD and _HS models on the disc are never loaded. Ours swaps the MCV for a finished yard at once.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A deploying MCV shows its house's yard _HC Construct animation before the yard stands finished
- [ ] #2 A yard packing up shows Deconstruct before the MCV appears
- [ ] #3 The yard does nothing (builds nothing) until it has finished deploying
- [ ] #4 Tests cover the timing
<!-- AC:END -->
