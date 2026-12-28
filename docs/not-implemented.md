# Not implemented yet

What the original game has that we don't do yet, or do only partly. Which units and buildings
we are missing is in [units.md](units.md). This list is about everything else. Where each of
these is in the original's executable is in [game-exe.md](game-exe.md).

## Fire and damage

Shots, explosions, craters, trails and damage go by the rules and the discs' models as GAME.EXE has
them (see [game-exe.md](game-exe.md#how-a-bullet-flies-and-whom-it-hurts)). Still our own:

- **An anti-aircraft mine**: which way its rockets set off, and how near it is set off, for which
  we take its bullet's `MinRange`.
- **When the campaign's computer sides are seen** though stealthy: GAME.EXE has a condition of
  theirs (`0x55f076`) that we have not read.
- **The `MissileTrail` of units** (the trike, the drone and the mine, the laser tank and the
  Ordos APC): we have not found what GAME.EXE does with it, and draw none.
- **Particles of a second gun's firing run** are not given off, only its bullets and flash.

## Models and their effects

- **Effect helpers in the models**: the parts whose names start with `?` or `#` are not
  drawn, except for lights and for faces with see-through `@` pictures (the tornado, the
  buildings' ground skirts). These include:
  - on the units' own models, muzzle flashes (`?bigflash…`) and tracer bullets
    (`?mgbullet…`): the flashes are drawn instead from the disc's `Explosion` models each
    gun's `TurretMuzzleFlash` names, whose glowing faces all show;
  - the windtraps' wind (`?leftwind`, `?rightwind`);
  - the palace's and the lightning gate's lightning (`?lightning…`);
  - Ordos shields (`?{SHIELD}`);
  - the sandworm's mouth (`?sandymouth`, `?worm02`).

  Many of these have picture slides in the model that would play once they are drawn.
- **The effects block of a model**: we read its animation runs, its picture slides (kind 7),
  its sounds (kind 9), its new pictures for parts (kind 6) and its particle systems with the
  frames its animation starts (kind 3) and stops (kind 4) them at. The models' particle
  systems run as GAME.EXE runs them (see [game-exe.md](game-exe.md#how-the-models-particle-systems-run)):
  the flame infantry's, flame tank's and chemical trooper's fire and gas, the carryalls' engine
  smoke and downwash, the flash and smoke as infantry die, the buildings' smoke, lights and
  flashes, the beacon's flare. Not done yet:
  - its other event kinds: 1, 2 (hiding and showing a part), 5, 8, 10–12;
  - a particle system's first number, its alpha and how its alpha changes, which GAME.EXE
    reads but its particles never use;
  - giving off no particles where the player cannot see, as the original does: ours are given
    off and not drawn there;
  - thinning them out when the game runs slowly, as the original does below 25 frames a
    second;
  - its lights casting light.

  Ours differ on purpose in one way: a building's particle whose picture is marked `%`, light
  of its own, and `@`, and keeps no alpha, is added to what is behind it as much as the alpha
  GAME.EXE makes it shows, where GAME.EXE lays it over by that alpha: as faint, never
  darkening. These are the `@!%Engine` flares on the Ordos buildings, the smelters and the
  Ordos hangar.
- **The menu scenes' pictures without `@`**: GAME.EXE adds these whole (see
  [game-exe.md](game-exe.md#how-pictures-are-blended)); ours, the `%` ones and the cursors' `!`
  ones among them, are added only as much as their alpha shows, so they are fainter.
- **How the effects block is laid out**: the particle systems and the table of what the
  animation sets off at each frame are read as GAME.EXE reads them. The sounds, new pictures
  and slides are still found by a guess at the table that puts each one frame later than the
  table has it (TASK-262).
- **Animation runs played**: besides standing, moving, firing, deploying, harvesting and
  dying, what is destroyed plays "Explode" where its model has it, and only goes up in its
  blast where it has none; a machine turning on the spot plays "Turn Left" or "Turn Right"; a soldier standing
  still plays "Idle 0" and "Idle 1" in turn, every 8 seconds (our own timing); on infantry
  rock he plays "Crouch" and "CrouchFire"; what lands plays "Land" and "Takeoff" as far as it
  has come down or gone up; a harvester unloads through "Harv Unload Start", "Hold" and
  "End". Firing on the move, only the parts its "Fire 0" moves and its "Move" does not play
  firing: the rest goes on moving, as a buzzsaw's wheel.
- **Animation runs not played**:
  - starting and stopping ("Move Start", "Move Stop");
  - "Leeched", on 17 machines;
  - soldiers getting down and up again ("StandToLayDown", "LayDownToStand"), a frame each;
  - aircraft between flying and hovering ("FlyToHover", "HoverToFly");
  - the carryall's pick-up ("StartPickup", "Pickup", "EndPickup");
  - sinking into and coming up out of the sand ("Sink", "SinkHold", "Surface") and "Move
    Special", on the trike, the buzzsaw and the dust scout;
  - the Kobra's "Fire 2", the contaminator's "Born".
- **What a wound comes from**: the last weapon that hurt the soldier; mines, the superweapon
  and the saw count as shots.
- **The Mentat's mission lines** (`ScriptDialog.txt`, a house disc's `DIALOG.BAG`), which
  need the mission scripts to run.

## The campaign

Confirming a house plays its opening movie off its own disc (`A00_F00E` for the Atreides,
`O00_F00E` for the Ordos, `H01_F00E` for the Harkonnen, as `MOVIES.TXT` names them), or goes
straight on without the disc, then starts its first battle on the original's map for it
(`#u1`, `#u2`, `#u3`) with the 10 000 credits its script gives. Not done yet:

- **The first battle's script** (`ATStart.tok`, see `tok-format.md`) runs: both bases as it
  builds them, its reinforcements and attack waves when it brings them, the Mentat's lines,
  and its victory once the palace, outpost and hangar are destroyed. Its barrels blow up
  when shot (the original's `BarrelBomb`). Not yet: what its unknown functions do (the camera
  pointing at a wave, the attack orders of the waves, the veterancy it gives units), and how
  long an update is (taken as 0.1 s).
- **A script's sides** are sides of their own, each standing one way towards the others as
  the script says. Not yet: what a side a script makes starts with but money (none here),
  the point a headless chicken keeps to (the computer's `Holding Point`, taken as where the
  side's units stand round when told), how often its units run off again (taken as once a
  second), and a side's threats beyond whether it has any: the original's computer swaps a
  defender of its base of 30 or less for one of more out of its reserve (0x45e104), and it
  keeps no defence or reserve here.
- **What a map has standing on it**, listed in part `0xa0000007` of its `test.xbf` (name,
  square, facing), is put down for a scripted battle: walls, buildings and units of the
  sides by house, money crates, and of the rest the barrels, wrecks, spotlights, green smoke,
  a hanged figure and the Harkonnen factory frigate of the first battle. The rest of the
  campaign maps' kinds (towns, trees, the Fremen camps' tents, other crates such as the
  Sardaukar's, which hold a unit) are left out, and battles without a script get none. The
  two bytes after a square's column say whose a thing is, as GAME.EXE reads them (0x4e65c1):
  0 the player's, 1 the first computer player's, 2 and 3 nobody's (its sides 15 and 14).
  Barrels, wrecks and the like stay nobody's whatever the map says, though the Heighliner's
  barrels are the computer's there. A building stands with
  its front row on its point and its squares running to one side, a construction yard to
  both; worked out from the first battle's yard and frigate and their walls.
- **Mission scripts** of later battles are not run either: each is fought on the
  original's map for it as a skirmish is, against the house it is against.

Between battles there is the strategic battle map: Arrakis's 33 territories with the
shapes, neighbours and first owners of the original's `campaign.xbf` and campaign data, its
homeworlds, the phases and tech levels of `PhaseRules.txt`, the Heighliner, homeworld
defence (or the Harkonnen's Copec or Gunseng side), homeworld attack and last missions they
jump to, the other houses' attacks with the question to defend or give up, the Mentat's
briefing and the new units screen of `NEWUNITS.INI`. Not like the original yet:

- **The map is drawn flat** in the houses' colours, not as the original's 3D scene with its
  planet, zoom, rings and Heighliners, and without its music.
- **The other houses' turns** are by chance: each attacks half the time, and between
  themselves wins half the time. The original works it out of the armies' reserves
  (`Difficulty.txt`, reserves and reinforcements), which are not kept.
- **Reserves**, moving them and retreated units, are not there.
- **Which script and briefing text** goes with a territory is not known: the briefing shows
  the battle, the enemy and the map, not the Mentat's words.
- **Which side's mission is which** for the Harkonnen (`#v1` for Copec, `#c1` for Gunseng)
  is a guess, as are the enemies of the missions off Arrakis (the house holding most).
- **The tech level** does not yet limit what can be built in battle.
- **Saving the campaign**: leaving it for the main menu ends it.
- **The end mission** with the Emperor Worm (task 34).

## Sandworms

Surface worms, worms from below and their wormsigns follow the original's worm manager
(`units::Worms`). Not done yet:

- **Shooting a worm**: a surface worm has a body among the units (`Role::SurfaceWorm`), as
  the original's worm is a unit, nobody's: everyone fires on it by themselves and can be sent
  at it, and what hurts the body hurts the worm, which goes below once under the rules'
  `SurfaceWormDisappearHealth` (25%). Its armour is our guess, `None`, the rules giving it
  none; whether the original's units fire on it unprompted, as ours do, was not traced
  (GAME.EXE's side relations, 0x53b480). Worms from below, `CanDie = FALSE`, cannot be hurt.
- **What a worm eats leaves no wreck or body** in the original; ours die as if shot.
- **The surface worm's wormsign trail**: its timings beyond the one-in-30 chance each update
  are a guess.
- **Where a surface worm surfaces**: the original places it near its random square if that
  square is not sand (0x5953e0); ours then waits for another roll.

## The other discs

The game looks for its four discs as `/Volumes/EMPEROR1` to `4`. The one that installs it has
what every house shares; a house's own (the second is the Atreides') has that house's music,
movies and briefings. Battle music plays the long tracks of every music bag found, one bag
after another, round and round. Not done yet:

- **A house disc's menu, map and score music** (`AT_Menu1`, `AT_Map1`, `AT_Score1a`) is not
  used: the menus play the first disc's `IN_Menu`.
- **Which music a mission asks for**: every long track plays in turn, whatever the house.
- **A house disc's dialogue bag** (`DIALOG.BAG`, 1163 lines on the Atreides') is not read.
- **Discs mounted under other names**, or copied to a folder, are not found.

## Starport

A starport (1500, needing a hangar; the palace needs it) opens the Starport menu: what the
original marks `Starportable` among what we have, each at a price that moves every 60
seconds by up to 40% either way, with a stock that has a 90% chance of one more every 40
seconds. Up to six go on an order, paid at once, and the frigate brings them 100 seconds
later, as the original's `[General]` rules say. Not as the original, or not known:

- **The frigate** is not seen: what it brings appears by the starport as from a factory. The
  original's flies in (`Frigate`), lands and can be shot at; `FrigateTimeout` is unused.
- **Stock**: how much the merchants start with and the most they hold are ours (up to 3, and
  6). Units the house could not build yet are sold all the same, as we believe the original
  does.
- **Purchase and Cancel** are the menu's last two cells; the original has buttons of its own.
- **Opponents** never order from a starport, nor build one.
- **The sonic tank, the Imperial and Guild units** on the original's list: we have none.

## Sidebar buttons

The five small buttons are the original's, each with its symbol from the sidebar's model:
Repair, Sell, Waypoint, Retreat and Guard. The two wide ones open the Upgrades and Starport
menus, as its tabs of those names do. Not as the original, or not known:

- **Repair** mends a building at the rules' `RepairRate`, 12 every 10 updates, and a whole
  repair costs half its price, GAME.EXE's own `RepairCostPercent` of 50 (0x485880). The
  original pays and mends in steps every 10 updates and waits while a step's price is short;
  ours goes on smoothly, a credit at a time.
- **Retreat** asks with a line of chat and gives the battle up on a second click within five
  seconds. The original asks in a pop-up (`RetreatPopUp`), and takes the units off the map in
  a campaign.
- **Guard mode** sends a unit after enemies within the original's `GuardTileRange` of 12
  tiles of where it was put on guard, and back. What else the original's does is not known.
- **Waypoints** show as flags. The original has its own markers (`Waypoints\WP_*.xbf`) and
  can close a route into a loop.
- **The buttons' look**: flat symbols on our buttons; the original's glow and spin
  (`AnimMesh`), with flares.
- **Deploy** has no button any more: the D key, or a click on the unit, as before.

## Menus

The main menu and the single player menu show the original's own scene off the disc,
`frontend\main.xbf`: its ring frame, title, Arrakis turning, glows, nebulas, horizons and the
tunnel of glyphs, drawn flat from where its camera stands, with our buttons where its own
are. Not done yet:

- **The storm clouds over Arrakis** (the scene's `cloud`) are left out: with what we read of
  them they come out as blocks.
- **The buttons** are ours, with our font. The original's are text in its own font
  (`FONT\STANDARD.MAP`) with a box and a highlight (`@button_64.tga`), and sounds
  (`NavButtonClick`, `NavButtonRollOver`).
- **Every other screen** has its own scene we do not show yet: `Options.xbf`,
  `HouseSelect.XBF`, `Wol_SetupSkirmish.XBF` (the skirmish setup), `campaign.xbf`,
  `Credits.xbf`, `ingameoptions.xbf`, `popup.xbf` and the score screens. The load and save
  screen has its parts where `loadsave.xbf` puts them once open, drawn as flat boxes of
  ours, not the scene itself.
- **The stars** (`#star…`) and whatever else its marked objects stand for.
- **How it moves between menus**: the original's buttons slide (their meshes are animated).
- **Pictures** are cut to 128-pixel tiles, at most four a side: the 512-pixel title and
  rings are whole, anything larger would be shrunk.
- **Wide screens**: the original's view is 4:3; ours fills the height and shows what the
  scene has beyond its sides.

## Saved games

A battle, a skirmish's or a campaign's, is saved from the battlefield's menu and the
campaign from its map between battles, and loaded from the single player menu or the
battlefield's. The campaign saves itself as a chapter opens, under the original's names for
them (`ATREIDES Chapter 1`). Each save is an `.igs` file laid out as the original's: its
header, its table of tags, its zlib block and its closing tag. Saves live in the folder each
system keeps a user's data in, not in the game's own `SAVED_GAMES`. Not done yet:

- **The original's saved games** are listed but cannot be loaded: their tags hold the
  original's objects as they lay in its memory (`CWorld::Save` at 0x596ff0 writes them so),
  which only the original's own classes could make sense of. Nor can the original read ours.
- **What the original's header holds** that we do not know the meaning of, the number of its
  build at +0x0c and the kind of game at +0x10, we write as 0.
- **A saved game of an older version of ours**: what is in our tags changes as the game does,
  and one saved before is not read.
- **Dragging the list's scroll bar**: its arrows and the mouse wheel scroll it.
- **"Game saved"** is written in the chat, not said (`GameSaved` in `UISPOKEN.TXT`).
- **The co-op campaign's autosave** (`CoopCampaignAutoSave.igc`), as there is no co-op.

## Other platforms

- **Windows and Linux**: their backends (`shim/windows_d3d11.c`, `shim/linux_vulkan.c`) draw
  only the flat picture. They have no lit 3D world, so no model pictures, map wash, decals,
  glows or spice on the ground. Their picture, wash and sound calls do nothing, the
  battlefield's sounds too.
