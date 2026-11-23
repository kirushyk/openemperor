---
id: TASK-143.4
title: Script function F58 ObjectToolTip
status: Done
assignee: []
created_date: '2026-11-23T15:22:00Z'
updated_date: '2026-11-23T22:32:00Z'
labels: []
dependencies: []
parent_task_id: TASK-143
ordinal: 205000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
What the original does (case code at GAME.EXE file offset 0xf3300, 0x2f bytes; +0x400000 in memory): ObjectToolTip(obj, n): calls the object's virtual function +0x1a8 with n, which sets the text the cursor shows over it.  Used 273 times in 30 of the 228 mission scripts. Argument passing, results and co-op handling are in docs/tok-format.md, 'How the interpreter runs a function'.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The game does what the original's ObjectToolTip does, as described here, in whatever form fits our code (it need not be one function)
- [x] #2 A test runs a script that calls ObjectToolTip and checks the effect
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Its second argument is a token of its own, 0x84 with two bytes (only ObjectToolTip is given one), which mission.rs now reads as Token::Tip(n). The numbers seen are 72, 15, 69, 11, 10, 47, 189 and a few more; which text table they index is not known yet, and that is what is left before the tooltip can be shown.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Carried out in 8eaed48. The tip number is the n-th entry of the ObjectTips sections: the three of E_Output_Text_Pickup.txt first, then the one in Text strings.txt (153 is the Duke in Save The Duke, 168 Spice Harvester, 189 Sand Crawler, 72 Assassin). campaign::object_tip reads them, and hovering the thing shows the text in place of its name (Game::tip).
<!-- SECTION:FINAL_SUMMARY:END -->
