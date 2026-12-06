---
id: TASK-279
title: MCV deploys and packs up with the yard's original construction animation
status: Done
assignee: []
created_date: '2026-12-06T04:39:00Z'
updated_date: '2026-12-06T05:11:00Z'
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
- [x] #1 A deploying MCV shows its house's yard _HC Construct animation before the yard stands finished
- [x] #2 A yard packing up shows Deconstruct before the MCV appears
- [x] #3 The yard does nothing (builds nothing) until it has finished deploying
- [x] #4 Tests cover the timing
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
An MCV that has come round to deploy now spends YARD_ASSEMBLES (192 frames at 25 a second, 7.68 s) with its house's yard construction model, AT_Conyard_HC / HK_conyard_HC / OR_ConYard_HC, playing Construct as far as it has got, then stands a working yard. Told to pack up, the yard enters a new Deployment::Packing, plays Deconstruct for as long, and only then becomes the MCV. In both it is under construction, so it builds nothing; the home-made scaffolding is not drawn while the disc's model plays (it stays as the fallback without the disc, with the drill pose timed to the same length). Tests: deploy and pack timing, nothing built meanwhile, and the frames of Construct/Deconstruct.
<!-- SECTION:FINAL_SUMMARY:END -->
