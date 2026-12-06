---
id: TASK-285
title: >-
  Play the load and save scene's own run for each screen, its lines held at
  Load, Save and Delete
status: Done
assignee: []
created_date: '2026-12-06T08:09:00Z'
updated_date: '2026-12-06T08:09:00Z'
labels: []
dependencies: []
ordinal: 481000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The load and save screen's scene looped both its runs, so the lines joining the buttons to the window came and went, and over a game the Save button had no line; the original's in-game screen has Load, Save and Delete.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Over a game the scene plays its first run (Load, Save and Delete lines) once and holds it; from the menu its second (Load and Delete)
- [x] #2 Over a game the screen offers Load as well as Save and Delete, each on its line
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
frontend::Scene::draw_run plays a run of a scene's frames once and holds its last; MENU_SCENES gives LOADSAVE.XBF's two 21-frame runs to MenuScene::LoadSave (SaveGame) and MenuScene::Load (LoadGame). The save screen's buttons are Load, Save, Delete at the scene's own button frames. Checked by rasterising frames at 16:10 at 0.5–8 s.
<!-- SECTION:FINAL_SUMMARY:END -->
