---
id: TASK-224
title: Ordos deviator and Ix projector as GAME.EXE has them
status: Done
assignee: []
created_date: '2026-11-29T17:26:00Z'
updated_date: '2026-11-29T17:45:00Z'
labels: []
dependencies: []
ordinal: 420000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Make ORDeviator and IXProjector units of their own, with the mechanics Rules.txt and GAME.EXE give them. Deviator: Deviate_B turns a unit that CanBeDeviated (not infantry, not TLLeech/GUMaker) to the shooter's side for DeviateDuration (the rules' second figure, 500, wins), without hurting it; its real owner's gas sends it home for good; what cannot be deviated takes the shot's damage. ShieldHealth/CanSelfRepairShield: a shield takes hits first, the hit breaking it is soaked whole (ShieldOff), it refills 1 an update and goes up again only full (ShieldOn). Built at the Ordos factory with a starport. Projector (UnitProjector.CPP 0x56f890-0x5706eb, replica 0x570b50-0x5710f9): deploys facing +z; deployed, sent at a unit that is Projectable, not flying and not a replica, it projects a replica of it 4 tiles ahead, owned by the projector's side but drawn in the copied unit's colours (vtable 0x184), with the ReplicaSpawn sound. A replica appears over ReplicaProjectionTime and fades over ReplicaVanishTime, scaled as 0x570f40 has it; lasts the projector's Lifespan (6000), shown as its health; fades when hit, struck by a superweapon, or its projector is gone; fires shots of ReplicaBulletDamage (default 100); cannot be repaired, deviated or projected, and does nothing special. Made at an upgraded Ix research centre.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The deviator is built by Ordos at a factory with a starport, and its gas turns what CanBeDeviated to the shooter's side for 500 updates without hurting it, while infantry and buildings take its damage
- [x] #2 Units with ShieldHealth (deviator, laser tank, Ordos APC) have a shield that takes hits first and comes back as GAME.EXE has it, shown under the health bar, with ShieldOn/ShieldOff
- [x] #3 The projector is made at an upgraded Ix research centre, deploys, and deployed projects replicas as GAME.EXE has them: where, of what, how long, how they look, appear and fade, and what their shots do
- [x] #4 Tests cover the deviator, shields and the projector; docs updated
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
OrDeviator and IxProjector are roles of their own. Deviator: built by Ordos at a factory with a starport (45 s, 950); Deviate_B turns a machine that CanBeDeviated (not soldiers, TLLeech, GUMaker or replicas) to the shooter's side for DeviateDuration 500 updates (the rules' second figure, which GAME.EXE keeps) without hurting it; its real side's gas sends it home for good; the rest takes the shot's damage (hit at 0x488b10). Shields (ShieldHealth: deviator 800, laser tank 300, Ordos APC 500) take every hit, the breaking one whole, and refill at CanSelfRepairShield 1/update, going up only once whole (0x4c2920, 0x4c27d1); a bar under the health bar; ShieldOn/ShieldOff are heard but are in no sound table on the disc. Projector: made at an upgraded IX research centre (41 s, 1500), LMG_B undeployed; turns to +z and deploys; deployed and sent at a ground unit (an enemy by click, anyone's with Control) it projects a replica 4 tiles ahead: the projector's side, the copy's role and house, drawn in the copy's colours, ReplicaSpawn heard. Replicas swell in over 20 updates and shrink away over 5 as 0x570f40 scales them, last 6000 updates shown as health, fade when hit, struck by hawk or lightning, worn out or without their projector, fire shots of ReplicaBulletDamage 100 (GAME.EXE's default), and harvest, deploy, capture, board or tend nothing; a faded one leaves nothing. Tests: 11 new. Docs: units.md, not-implemented.md, game-exe.md.
<!-- SECTION:FINAL_SUMMARY:END -->
