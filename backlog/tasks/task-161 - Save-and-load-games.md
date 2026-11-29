---
id: TASK-161
title: Save and load games
status: Done
assignee: []
created_date: '2026-11-23T14:33:00Z'
updated_date: '2026-11-29T23:25:00Z'
labels: []
dependencies: []
ordinal: 161000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The original saves to .igs files (%s.igs at file 0x1f1efc, used at 0x8f584) in SAVED_GAMES (0x1ef9bc): the world (CWorld::Save/Load, 0x2264c8 and 0x2264d8, used at 0x19700e and 0x19722d), the AI's sides, the campaign (CAMPAIGN_DATA 0x1f1d30, MISSION_DATA 0x1f1d20) and autosaves named for the chapter (AutosaveChap1 ... AutosaveEndGame, 0x1f1e30-0x1f1f1c). The load/save screen is LoadSave (LoadSaveSave 0x1fd380, used at 0xe35b2). Our Load Game and Save Game buttons do nothing. Offsets are into GAME.EXE as Game1.cab holds it (2 449 408 bytes); add 0x400000 for the address in memory. The map is docs/game-exe.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A battle can be saved and loaded back as it was
- [x] #2 A campaign can be saved, autosaves at each chapter, and can be resumed
- [x] #3 The load/save screen lists, saves, loads and deletes saves
- [x] #4 A skirmish battle can be saved and loaded back as it was
- [x] #5 Saves are .igs files in the original's container: its DUN3 header, tag table, zlib block and terminating tag; a save from the original is told apart and refused with a message
- [x] #6 The campaign can be saved on its map between missions, as GAME.EXE allows, and autosaves as each chapter opens
- [x] #7 Load Game and Save Game screens laid out as the original's loadsave.xbf: file list with scroll, editable name, Load or Save, Delete, Back; overwrite and delete are confirmed
- [x] #8 Saves live in the OS's per-user data folder: Application Support on macOS, XDG data home on Linux, %APPDATA% on Windows
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Battles (skirmish, campaign, tutorial) are saved from the Esc menu and the campaign from its map between battles; both load from the single player menu or the Esc menu. src/save.rs writes the original's .igs container exactly (32-byte DUN3 32.0 header, tag table last-added first, u32 raw size + zlib block, CSTeminateTag), read off GAME.EXE 0x543c10/0x543ef0/0x59d640; src/deflate.rs packs the zlib (fixed Huffman, LZ77). The original's tags are raw memory of its C++ objects (CWorld::Save 0x596ff0), so its saves are listed and refused with a notice; ours go under tags OpenEmperor, Battle and Campaign. Every type of the battle is Saved through the saved! macro, and Game's fields are split into saved and not by battle_state!, both exhaustive so a field added later fails the build until placed. The campaign autosaves as it enters a phase, named as 0x48f430 names it (ATREIDES Chapter 1 ...). The Load Game and Save Game screens are loadsave.xbf's layout read off its last frame (Load/Save, Delete, Back, name box, 10-row list with arrows and wheel), with the original's overwrite/delete questions. Saves live in ~/Library/Application Support/OpenEmperor/Saved Games, %APPDATA%\OpenEmperor\Saved Games, or $XDG_DATA_HOME (~/.local/share)/openemperor/saves (platform::saves_folder). Tests: round trips, byte-identical reload and identical play after it, overwrite, delete, originals refused, autosave, layout, scrolling.
<!-- SECTION:FINAL_SUMMARY:END -->
