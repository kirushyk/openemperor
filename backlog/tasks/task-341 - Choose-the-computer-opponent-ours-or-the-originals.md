---
id: TASK-341
title: 'Choose the computer opponent: ours or the original''s'
status: Done
assignee: []
created_date: '2026-12-21T08:40:00Z'
updated_date: '2026-12-21T11:32:00Z'
labels: []
dependencies: []
ordinal: 539000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: add the original computer opponent (GAME.EXE's AI, driven by the disc's AI0001 archive), and keep ours selectable. First stage: the switch, reading the AI archive, and the original's construction, unit making and tactics (defence and the strategy scripts). Later stages follow TASK-158/159/160.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Options offer the original's computer opponent or ours; a battle keeps the choice it began with, saves included
- [x] #2 ai.ini (with house and territory overrides), ai_difficulty.ini, objectsets.txt and the strategy scripts are read off the disc
- [x] #3 The original's computer builds its base by StartScript and the building ratios, within NumBuildings, BuildingDelay and its turret limits
- [x] #4 It makes units by the unit ratios and what its script teams need, within MaxAiUnits and UnitDelay
- [x] #5 It keeps a defence of PercentageOfUnitsForDefence and runs strategy scripts: teams, targets, staging, SEND/WAIT/GOTO steps, losses
- [x] #6 It fights without a base too
- [x] #7 Tests cover each; headless battles still won with either opponent
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
src/original_ai.rs reads AI0001 off Game1.cab (238 files: ai.ini, ai_difficulty.ini, ai_<house>.ini, ai_<house>_<tag>.ini by the map folder's #tag as GAME.EXE takes it at 0x4310bf, objectsets.txt, 217 strategy scripts). Categories are the rules' AiCore/AiDefence/AiManufacturing/AiResource/AiFoot/AiTank/AiAir/AiSpecial. Options' Game tab has 'Original Computer' (Toggle::OriginalOpponent), and --original-ai starts with it; a battle copies it into Game::original_ais at its start (saved). Not read yet: GAME.EXE's own map of the battlefield (AiMap: cliffs, valleys, routes by threat), so routes are the plain way and cliff/valley stagings stand at the bases; staging distances are guesses; reactive scripts and TEXT steps are not run. Skirmish probe: all three computer sides build, form teams of the scripts' object sets and attack each other.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The original computer opponent is selectable: Options → Game → 'Original Computer' (or --original-ai). src/original_ai.rs reads AI0001 off the disc and plays each computer side by GAME.EXE's settings and strategy scripts: construction by StartScript and the building ratios, units by the unit ratios and its teams' needs, a defence team, and scripted tactics (teams, targets, staging, SEND/WAIT/GOTO, losses), with or without a base. A battle keeps the choice it began with, saves included. All Atreides, Harkonnen and Ordos missions are won headless with either opponent; tests cover reading, settings overrides, building, teams, defence and saves. Not yet: GAME.EXE's AiMap routes, cliff and valley stagings, reactive scripts.
<!-- SECTION:FINAL_SUMMARY:END -->
