---
id: TASK-309
title: Alazor Steppe's enemy base stands built at the start
status: To Do
assignee: []
created_date: '2026-12-07T15:05:00Z'
updated_date: '2026-12-21T08:21:00Z'
labels: []
dependencies: []
ordinal: 505000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: in Attack Alazor Steppe the enemy base is not prebuilt.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The enemy base stands as GAME.EXE puts it at the start
- [ ] #2 A test covers it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
ATP1M6FR's script builds only the Hrafford camp (walls, lightning gate, hall, turrets, windtraps) at GetUnusedBasePoint for its own sides; the enemy side's base is not in the script. GAME.EXE's start (0x47e9e0) gives a human side an MCV (0x5e8050) and a computer side none: it calls the side's AI with its start point (0x4284d0 -> 0x44aa40/0x44ab40 -> 0x44e2b0), so the base must come from the AI's own setup or construction manager (TASK-158). We give the computer only kept buildings (campaign.kept) and units. Next: find what 0x44e2b0 / CAiConstructionManager do at start (prebuilt base?).

Traced further: 0x44e2b0 only hands the start point to the construction manager (0x42e9b0); it builds nothing. StoreSideBuildings (0x47fa20) runs only from the end-of-battle pass (0x47f316), for each side that kept its buildings. CalculateAiOnlyGameResults (0x49390c) only scores. So in GAME.EXE a computer side starts a territory's first battle with no base, only units; a base stands only where it was kept from an earlier battle there. This is the same finding as TASK-291. Our behaviour matches; a prebuilt base would go against GAME.EXE, so this needs the user's decision.
<!-- SECTION:NOTES:END -->
