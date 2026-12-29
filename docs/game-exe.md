# GAME.EXE

A map of the original's executable: what is in it, where, and how much of it we have. It was
made from the file alone, from its tables, messages and switch statements; nothing in it was
run. Each piece we lack has a backlog task, named in the last column.

## The file

`GAME.EXE` is in `INSTALL/Game1.cab` on the first disc (`cabextract -F GAME.EXE Game1.cab`).
It is 2 449 408 bytes, built with Visual C++ 6 and linked on 11 May 2001 at 16:03:20. It has
no symbols, no relocations and no names of its C++ classes, but its messages name many of them
(`CAiConstructionManager`, `CWorldAttrib`, `CBlackBox`…), and 45 of its source files
(`local-notes.md` lists them).

| Section | File offset | Size in the file | In memory | Size in memory | What |
| --- | --- | --- | --- | --- | --- |
| `.text` | `0x1000` | `0x1c3000` | `0x401000` | `0x1c2679` | Code, about 14 000 functions |
| `.rdata` | `0x1c4000` | `0x1e000` | `0x5c4000` | `0x1ddda` | Imports, library messages, float constants |
| `.data` | `0x1e2000` | `0x72000` | `0x5e2000` | `0x590065` | The game's tables and messages; past `0x254000` only in memory |
| `.rsrc` | `0x254000` | `0x2000` | `0xb73000` | `0x1ff0` | Icon and version |

The file is laid out as it is loaded, so **an offset into the file is the address in memory
less `0x400000`**. Every offset below is into the file.

Linked in: zlib 1.1.3 (`deflate` at `0x1cf438`, `inflate` at `0x1cff68`), DirectDraw and
Direct3D 7 with D3DX (their error names from `0x1d0204`), DirectInput, DirectSound, Bink
(`binkw32.dll`), Winsock, IMM, Westwood's chat library for Westwood Online, and SNMP for
finding the local address.

## How the map was made

- Strings: every run of four or more printable bytes ending in a zero, in `.rdata` and `.data`.
- References: every four bytes in `.text` that equal a string's address in memory. Most
  messages are used once, so the code that uses one is the code of that subsystem.
- Functions: the targets of every `call` in `.text`, with every pointer into `.text` from the
  data (virtual tables and jump tables). These are a little too many, as a switch's cases
  count as starts, so a function's size here is the distance to the next start.
- Switches: `jmp [4*reg+table]` (`ff 24 85`/`ff 24 8d`) with the table's run of addresses
  into `.text`; the largest are listed under [Switches](#switches).
- Function names: messages that name their own function, as `CWorldAttrib::GetBF, Invalid line
  %d` or `CheckForWinCondition : …`, give 252 names. The game's own (110) each have a task where
  we lack what they do; the networking ones are listed in TASK-177.

## Tables

| Table | Offset | Size, to the end of its last name | Records | Ours |
| --- | --- | --- | --- | --- |
| Script functions and keywords | `0x1fe0b0` | `0x410c` | 181 × `0x5c`: the name first; its place is its token | All named in [tok-format.md](tok-format.md); 56 of the 162 functions carried out, 128 being used by the scripts (TASK-140 to TASK-149) |
| Script interpreter's switch | `0xf0011` (`cmp ecx,0xb1`), table `0xf4a00` | `0x2c8` | 178 addresses, one a function | Each case's offset and size are in [tok-format.md](tok-format.md) |
| Script file header fields | `0x1fdc30` | `0x43f` | `0x28` each: `[HEADER]`, `SubHouse`, `Lifespan`, `Phase`, `PlayerHouse`, `AIHouse`, … `AllyGU` | Not read (TASK-171) |
| Rules.txt keywords | `0x20e79c` | `0x10428` | 333 × `0xc8`: sections `General` … `TurretJointTypes`, then the keys | Read off the disc by `src/rules.rs`; unused keys in TASK-150 to TASK-154 |
| ai.ini keys and sections | `0x1e588c` | `0x74b` | Packed names, `MinPercentDevastatorExplodesHealth` … `BuildingConstructionRatios` | Not read (TASK-158) |
| AI script chunks and keywords | `0x1e8778`, `0x1e8b08` | `0x322`, `0x12b` | Packed names: `everything` … `frequency`; `DEFINES` … `ENDDESCRIPTION` | Not read (TASK-159) |
| Animation names | `0x1edb58` | `0x807` | `0x1e` each: `Stationary`, `Idle 0` … `Refinery Pad 2` | Read from the models; the unplayed ones are in [not-implemented.md](not-implemented.md) |
| Cursor names | `0x1f4898` | `0x2d4` | Packed: `PLACEBUILDING` … `POINTER`; models `cursors\CU_%s_H0.XBF` at `0x1f4b6c` | 16 used (`src/render/original.rs`) |
| Battlefield's spoken events | `0x1f5214` | `0x28f` | Packed: `NOSTRING`, `LoseGame` … `HarvAttack` | Most (TASK-170) |
| Key commands | `0x1f9978` | `0x4a9` | Packed: `HarvRetreat` … `ScrollUp`; key names from `0x1fa004` | Some (TASK-162) |
| Options | `0x1f813c` | `0xb70` | `0x6c` each: `// Game Options \\`, `PlayedIntro` … `NetworkCard` | Not kept (TASK-163) |
| Sound table attributes | `0x1ee820`, `0x220434` | | Flags `DECAY` … `LOWEST`; attributes `RANGE` … `SOUNDS` | `Volume` and `Limit` (TASK-169) |
| Camera settings | `0x21fb78` | `0xc6` | `CAMERA.INI`, `StartZoom` … `Scrolling` | Read (`src/game.rs`) |
| Territory files | `0x1f257c` | `0xc0e` | `0xc8` each: `arrakis territories.txt` … `hk civil war2 connections.txt` | Arrakis's (`src/campaign.rs`) |

## Switches

| Jump | Table | Cases | What it switches on | Mapped |
| --- | --- | --- | --- | --- |
| `0xf0025` | `0xf4a00` | 178 | Mission-script function number | Each case, in [tok-format.md](tok-format.md) and TASK-140 to TASK-149's subtasks |
| `0x127040` | `0x128ea4` | 265 (keys 47–311) | Rules.txt keyword, in `CWorldAttrib::GameObjectAttributes`: its key number less 47 (numbered from `0x20f73c`, see below); the bullet and warhead keys go to the default, being read by `BulletAttributes` | Case per key, not yet what each stores |
| `0x129387` | `0x129bb4` | 89 | Rules.txt keyword, in `CWorldAttrib::GeneralAttributes` | No |
| `0x1277ff` | `0x1292c8`, by the bytes at `0x1292e0` | 6 | A letter of an `Occupy` row, `B` to `s`, either case (read from `0x1277b4` to `0x1279bf`) | Yes: see below |
| `0xc55f1` | `0xc6cc4` | 51 | An order in the order queue (`ProcessOrder, Invalid Order: %d`): every command a player or the AI gives, superweapons among them | No |
| `0xbdddd` | `0xbfc20` | 52 | A key command (the names at `0x1f9978`) | No |
| `0xbd0e3` | `0xbd2b4` | 50 | Battlefield clicks: primary building, waypoints, tooltips | No |
| `0xbbe68` | `0xbd018` | 30 | Placing a building or wall (`BuildingThud`, `WallThud`, `CannotDeployHere`) | No |
| `0x5c4a6`, `0x5c976` | `0x5c8f4`, `0x5cea8` | 22, 22 | The AI's unit classes (`Identified … unit %s`) | By their messages, TASK-159.3 |
| `0x9c0e0` | `0x9c62c` | 42 | Interface script tokens (check boxes, labels) | No |
| `0x192850` | `0x192f50` | 28 | Kinds of object saved and loaded (`CGObjectList::Load`) | No |
| `0x40ee9d` (branches) | | 3 | How a model's picture is blended, by its flags at `+0x14`: neither `0x80` nor `0x200`, alpha over what is behind; `0x200`, added whole (D3D `ONE`/`ONE`, `0x40eee7`); `0x80`, multiplied (`ZERO`/`SRCCOLOR`) | Yes: an effect's set-off part with a picture not marked `@` is added whole (`Shows::Added`) |
| `0x7cb00`, `0x7cef7`, `0x9e4e8`, `0x12380f`, `0x1897b7` | | 20–50 | Network and co-op messages, Westwood Online events | Our own in `src/net.rs` ([network-protocol.md](network-protocol.md)) |
| `0x1a3f98`, `0x1a4193`, `0x1a4587` | | 35–85 | DirectDraw error names | Not wanted |

## Data files it reads

| File | Its name at | Read at | Ours |
| --- | --- | --- | --- |
| `RULES.TXT` | `0x21ec8c` | `0x12bb2e` (`CWorldAttrib::LoadRulesTextFile`) | Read |
| `artini.txt` | `0x1f6948` | `0x6f863` (`CArtIni`) | Read |
| `sfx.txt`, `music.txt`, `dialog.txt` | `0x1ef370`, `0x1ef364`, `0x1ef358` | `0x7721e` | Sounds and dialogue tables read, in part |
| `Movies.txt` | `0x1f5aec` | `0xa88fd` | Movie names by hand |
| `CAMERA.INI` | `0x21fb78` | `0x131c7d` | Read |
| `MAPINFO.INI` | `0x1f9124` | `0xd7455` | Read, for which maps are on Arrakis |
| `ai.ini`, `ai_%s.ini`, `ai_difficulty.ini` | `0x1e6020`, `0x1e6014`, `0x1e63a8` | `0x3101b`, `0x31aaf` | Not read (TASK-158, TASK-154) |
| `objectsets.txt`, `AI_scripts.txt` | `0x1e759c`, `0x1c4e58` | `0x3c59c` | Not read (TASK-159) |
| `Difficulty.txt` | `0x1f1b18` | | Not read (TASK-172) |
| `PhaseRules.txt` | `0x1f33d4` | | Read |
| `Forced Missions.txt`, mission files `AT*.txt`… | `0x2029b0`, `0x202d30` | `0xf6e3f`, `0xf7ab6` | Not read (TASK-171) |
| `newunits.ini` | `0x222aa0` | `0x16ce6a` | Read |
| `health\script.txt` | `0x202ff0` | `0xf8ac9` | Not read (TASK-165) |
| `BoundBox\Script.txt` | `0x1f119c` | `0x83b75` | Not read: the selection boxes' look |
| `Radar\%s.ini` | `0x20de44` | `0x119e38` | Not read (TASK-167) |
| `Tooltips\%s.ini` | `0x1f692c` | `0xb7614` | Not read (TASK-168) |
| `KEYS.MAP` | `0x1f9f28` | `0xd9003` | Not read (TASK-162) |
| `spice.ini` | `0x221170` | | Read |
| `combiner.ini` | `0x20c644` | `0x10e8e8` | Not read: which models are merged, for speed |
| `texture.dat` | `0x22095c` | `0x139154` | Not read: textures' shadow heights |
| `subtitles\subtitle.ini` | `0x2214e8` | | Not read (TASK-176) |
| `screenres.ini`, `EMPEROR.INI`, `setup.ini`, `resource.cfg` | `0x1f8f94`, `0x1f5944`, `0x21fc74`, `0x1e2ec8` | | Ours has no need of them, `EMPEROR.INI` aside (TASK-163) |

## Subsystems

What the messages and file names show the original does. *Anchor* is a message or name that
only that subsystem uses, and *Code* where the code refers to it.

| Subsystem | Anchor | Code | Ours | Task |
| --- | --- | --- | --- | --- |
| Mission scripts | Function names `0x1fe0b0` | Switch `0xf0011` | 56 of the 128 functions the scripts use | TASK-140 to TASK-149 |
| Picture-in-picture camera | `PIPRelease` record `0x200eb0` | Cases `0xf3760`–`0xf3a5b` | Sent to the main camera | TASK-148 |
| Rules | `0x21f2cc` | `0x12bb2e` | Most figures | TASK-150 to TASK-154 |
| Turrets | `TurretControl.CPP` `0x221b00` | | Our own aiming | TASK-152 |
| Sandstorms | `sandstormobject.cpp` `0x21f36c` | `0x12be08` | Done in battles, not on the campaign's map (see below) | TASK-155 |
| Sandworms | `AiSurfaceWorm.cpp` `0x1eade0`, `unitWorm.cpp` `0x222bc0` | `0x6d9b2`, `0x171578` | Surface worms, worms from below, wormsigns; no worm riders | TASK-182 |
| Crates | `crate.cpp` `0x1f4658`, `CashCrate` … `StepOnCrate` `0x1f467c`–`0x1f46a8` | `0x9edeb`, `0x9f1bc`–`0x9f3f9` | The same, but the computer goes after those it cannot see too | TASK-157, TASK-395 |
| AI: base building | `AiConstructionManager.cpp` `0x1e5684` | `0x2e667` | Our own | TASK-158 |
| AI: tactics and scripts | `0x1ea4a4`, `0x1ea420` | `0x4e292`, `0x4e19f` | Our own | TASK-159 |
| AI: patterns, units | `0x1e7988`–`0x1e8024`, `0x1ed028`–`0x1ed690` | `0x3f3f1`, `0x405d4`, `0x40288` | Our own | TASK-160 |
| Saving and loading | `%s.igs` `0x1f1efc`, `CWorld::Save` `0x2264c8` | `0x8f584`, `0x19700e` | The original's file and its autosaves' names, with our own tags in it; see below | TASK-161 |
| Keys | `KEYS.MAP` `0x1f9f28` | `0xd9003` | Fixed keys | TASK-162 |
| Options | `0x20cfa8` | `0x10f9d4` | Not kept | TASK-163 |
| Score screen | `0x21f410`, results `0x1f05c8`–`0x1f072c` | `0x12cb7b`, `0x7f854` | None | TASK-164 |
| Health halos | `health\script.txt` `0x202ff0` | `0xf8ac9` | Our own | TASK-165 |
| Placing and waypoints | `placement\build_*.xbf` `0x222cbc`, `waypoints\WP_%s_H0.XBF` `0x222de8` | `0x17618b`, `0x1789d1` | Our own | TASK-166 |
| Radar | `Radar\%s.ini` `0x20de44` | `0x119e38` | Our own minimap | TASK-167 |
| Tooltips | `Tooltips\%s.ini` `0x1f692c` | `0xb7614` | None | TASK-168, TASK-135 |
| Sound | `0x1ee678` | `0x7209d` | In part | TASK-169 |
| Spoken messages | Events `0x1f5214` | `0xa3151` | Most | TASK-170 |
| Mission files and house opinions | `[HEADER]` `0x1fdc30`, `HOUSE OPINIONS` `0x202b58` | `0xf7353`, `0xf74e0` | None | TASK-171 |
| Campaign reserves, AI turns | `Difficulty.txt` `0x1f1b18`, `MoveReserves` `0x1f1a14` | `0x8d95b`, `0x92f9c` | By chance | TASK-172 |
| Reinforcements, retreat | `CReinforcements` `0x20e264`, `CRetreat` `0x20e6ac` | `0x123374`, `0x124973` | In part | TASK-173 |
| Model effects | `FXDataHeader` `0x1c75c3`, `0x1f603c` | `0xb3bdf`, `0xb4376` | In part: the particle systems run (see below) | TASK-174, TASK-129 |
| Spice mounds, debris, scrap, splats | `SpiceMound.CPP` `0x22112c`, `debris.cpp` `0x1f4bf8`, `Splat.CPP` `0x22117c` | `0x141db6`, `0xa103c`, `0x143417` | Debris in part | TASK-175 |
| Movies, splash, credits | `0x2214e8`, `0x1f90c8`, `0x2223c8` | `0xd6c3b`, `0x15ade5` | Movies play | TASK-176 |
| Upgraded mini-house units | `UnitProjector.CPP` `0x222b2c`, `unitNiabTank.cpp` `0x222ad8` | `0x17024f`, `0x16e007` | Projector and its replicas (projector `0x16f890`–`0x1706eb`, vtable `0x1cd1c4`; replica `0x170b50`–`0x1710f9`, vtable `0x1cd71c`), NIAB tank | TASK-16, TASK-224 |
| The Emperor Worm | `unitBigWorm.cpp` `0x222760` | `0x166ee8` | None | TASK-34 |
| Tech levels, starport | Rules `TechLevel` `0x215e5c`, `0x220a18` | `0x13bcd6` | Starport done; tech levels not | TASK-27 |
| Low power | `PowerDown` `0x1f7744` | `0xcfcd9` | Done (see below) | TASK-28 |
| LAN, Westwood Online, replays | `CLANWrapper` `0x1fc6d4`, `game.rec` `0x20e0d4` | `0x11e636` | `src/net.rs` | LAN by our own protocol, no replays (TASK-177) |
| Debug and diagnostics | `xanadu.log` `0x1e3e44`, `debugstream.ini` `0x1f597c`, memory checks `0x1e2a64` | | Not wanted | |

## What power and further makers do

A side's power figure (`0x53ee90`) is 100 less 50 times what its buildings use over what they
make, from 0 to 100, and 0 with neither. From 50 up it is powered. Below that:

- **Units** are made at twice the figure in percent, never under 25 (`0x53d090`).
- **Buildings** (`0x53cc50`) and **upgrades** (`0x53d950`) go on at their whole pace.
- The superweapon stops charging (`0x53d230`), the radar goes out unless a script gave it
  (`0x53ef10`), and what is `DisableWithLowPower` stops (`0x4879e0`).

A unit or a building takes three quarters of its `BuildTime` while its side has two of its
`PrimaryBuilding`, and half with three or more (`0x53c840`); an upgrade always takes the whole.

Ours does the same (`work_pace` in `src/units.rs`).

One difference is by choice: a computer side's superweapon does not charge in a campaign's battle
until the tech level has brought its palace, 8. GAME.EXE has any palace on the map charge.

## Sandstorms

One storm at a time goes about a battle (`0x544270`, `0x5442b0`), on a map of a world that
`MAPINFO.INI` gives `HasSpice`: Arrakis, which every map it does not name is on. It takes the
battle's option (`+0x48` of what `0x7c86dc` points at), which a skirmish has on from the first, a
campaign's battle for a territory always (`0x490327`), and its missions (`0x490fff`) and the
tutorial (`0x4e553a`) never.

- It waits `StormMinWait` updates and up to `StormMaxWait` more, and goes about for
  `StormMinLife` and up to `StormMaxLife` more, its `Surface` included; then it plays `Sink`.
- It comes up between half and nine tenths of the way across the map and down it (`0x544354`).
- It goes 3 an update (`0x52c01a`). A tenth of a unit vector by chance is added to its way each
  time, and nearer an edge than 300 it is turned back.
- Every fourth update it harms what is on the 11 by 11 squares about it, each thing once
  (`0x52c24f`). `StormDamage`'s lowest six bits are the health lost, whatever the armour. What is
  above them is the chance, out of `StormKillChance` and one, of being carried off instead: only
  infantry has any, 1 to 3 in 128.
- What flies within 160 of it loses its whole `StormDamage` (`0x52c400`).
- Whom it carries off (`0x5646f0`, `0x55c5bc`) is lost at once, and whirls round it for up to 1100
  updates, from 60 out to 180, by 4.1 to 5.1 degrees and 2 to 4 up an update.

Ours does the same (`Tornado` in `src/weapons.rs`), but for the tumbling of whom it carries off,
which only turns, and for two conditions that keep a unit from being carried off (`+0x6e`, and the
call at `+0xe8` of its class), which are not made out.

The campaign's storms (`0x497000`) are another thing: they close territories of the map to attack
until the next battle (`0x492240`). In the first phase it is one of each enemy's that border the
player's, the first with no minor house; in the next two one by chance, and one more by chance if
there are more than three. We have none.

## Crates

A battle with its crates on (`+0x49` of what `0x7c86dc` points at), which only a skirmish or a
game with others can have and which is off from the first (`0x53402f`), scatters them
(`0x593d30`):

- An update puts one down one time in 200, and 1000 more for each crate already lying about, of
  whatever kind; with more than three none.
- It goes on a square by chance of the whole map, and only if all the squares it takes, of the
  rules' `[Crate]` `Size`, are of its `Terrain` and have nobody on them (`0x596c40`).
- It lies for `Lifespan` updates (`0x49f0e0`). One with `Health = -1` lies until found.

What goes on the ground opens it by coming onto any of its squares (`0x561240`, `0x49f110`). A
crate whose kind has a `CrateGiftObject` holds that; any other one of six things, each as likely
(`0x49ee0d`, the switch at `0x49f47c`):

| | Holds |
| --- | --- |
| 0 | Money: `CASH`'s number, or 1000 without it. Shown by `CashCrate` |
| 1 | Its opener goes invisible as one that is `Stealthed` does (`+0x6f` bit 4). `StealthCrate` |
| 2 | A unit of any kind with `CrateGift`, each as likely, once opened |
| 3 | The crate's `Resource` goes off. The rules have it taken out: nothing |
| 4 | The whole map seen by its opener's side. `UnShroudCrate` |
| 5 | Its opener raised a level (`0x4c35a0`), with `VetLevelFX`; with none above, money as 0 |

All play `StepOnCrate`. Outside a skirmish a side the computer runs opens one for nothing
(`0x49f18c`). A script's `NewCrateUnit`, `Bomb`, `Stealth`, `Cash` and `Shroud` put down one
holding 2, 3, 1, 0 and 4.

In a skirmish the computer goes after crates too (`0x4504f0`): with ten things of its own, one
time in 350 for each point of its difficulty whenever it looks for something to do, it sends one
unit of the set `fast` to a crate it can see, unless one goes within eight squares of it already.
Ours goes after any crate, seen or not.

## How far a gun reaches

A target is in reach (`0x150950`) if it is no more than the bullet's `MaxRange` in tiles away along
the ground: heights count for nothing. What it is off by along x and along z is each less by half
its `Size`, 1 for a building, which is aimed at in the nearest of its squares. A level's
`ExtraRange`, `InfRockRangeBonus` and `HeightRangeBonus` add to `MaxRange`, except for what is
lobbed. The original measures from the middle of the square the shooter is on, ours from where it
is.

## Promotions

Each update a unit looks whether its score reaches a further level (`0x4c2500`). If so it keeps
the share of its health it had and shows it (`0x4c3640`): `VeteranUpgrade` sounds, whosever unit
it is and wherever, and `VetLevelFX` plays over it, 10 above its `RoofHeight`, and goes where it
goes (`0x4aca37`). A level from a crate is shown the same way; one from a script is not.

An explosion with `FaceCamera` stays upright and turns to the camera (`0x4f99ce`).

## What we have that the map confirms

Rules figures, models and their animations, the art list, the sound and dialogue tables in
part, the camera's settings, maps and their points, the campaign's Arrakis, phases and new
units, the starport, veterancy, walls and upgrades: each has its loader or table above, and
the code agrees with what the names say, except where the tasks above say otherwise.

## How a building's `Occupy` rows are read

`GameObjectAttributes` keeps a building's `Occupy` in a block of `0x148` bytes: its width (the
first row's letters, at most 20), its number of rows, then four planes of 20 rows, one 32-bit
word a row and one bit a square, at `+0x08`, `+0x58`, `+0xa8` and `+0xf8`. Each letter sets
these bits and clears the rest; any other letter is an error (`0x61f024`):

| Letter | `+0x08` | `+0x58` | `+0xa8` | `+0xf8` | Our reading |
| --- | --- | --- | --- | --- | --- |
| `b` | 1 | | | | The building, solid |
| `n` | | 1 | | | Open ground, not the building's |
| `d` | 1 | 1 | | | The building, driven over: a deck |
| `s` | | 1 | 1 | | Not the building, driven over, kept clear |
| `p` | 1 | 1 | | 1 | The building, driven over, a pad to dock on |

So the first plane is what is the building, the second what ground units may cross, the third
the room kept clear, the fourth the docking pads. A house's block is reached through the
getters at `0x525d30` (width), `0x525d40` (rows), `0x525d60` (crossable), `0x525d90` (kept
clear) and `0x525dc0` (pad). Before a building is placed (`0x595f60`), every square of the
whole grid, turned as the building faces, whose first or third bit is set, `b`, `d`, `p` or
`s`, is checked to be free to build on (`0x595d70`), and at least one of them near the house's
own buildings (`0x595c90`); squares marked `n` are not looked at. So a building's plan on the
grid is its grid less its open ground, and not always a rectangle. Once up, it marks the map's
squares (`0x485e1e`): those of its first plane as built on, and of the rest those kept clear
with `0x10` (`0x485e78`), which `0x595d70` refuses. Its open ground is left as it was, for
another building to use. Where moving units read
the planes (`0x485bxx`, `0x434xxx`) is not traced yet.

## Who a starport offers

The rules' keys are a table of 349 names, 200 bytes each, from `0x20e3b4`, but the parsers
number them from the 26th, `0x20f73c` (`0x126fcd`): a key's number is its place in the whole
table less 25. `GameObjectAttributes` switches on that number less 47 (`0x127040`), so its
first case is `Health`, the table's 73rd name. (An earlier reading here left out the 25 and so
named the wrong fields.) `Starportable` is number 129: its case (`0x12732b`) keeps it in byte
`+0x3c4` of the kind's attributes, read in the starport's code at `0x13beb4`, `0x13bf21` and
`0x13c712`. Others: `Dockable` `+0x381`, `Selectable` `+0x386`, `Projectable` `+0x387`,
`CanDie` `+0x388`, `CanBeDeviated` `+0x389`, `CanBeEngineered` `+0x38b`. The starport's entries
for each kind and side are filled at `0x13d79e`, and the checks of what a side may make or
order are at `0x13cb80` and `0x13d840`. Not yet traced through: which of those the starport's
offers go by.

## When a side has lost

`0x57aa80` says whether a side has lost, and `0x57a8a0` asks it of every player's side on each
update. Sides a script makes are not asked about.

- **Skirmish and network games** (game type 1). A side stands while it has a unit or a building
  whose kind is not `ExcludeFromSkirmishLose` (`+0x3b9`), or an MCV; a building of the
  `Incidental` house does not count. The rules mark the harvester, the carryalls, the scouts,
  the gunship, the ornithopter, the Atreides' and Ordos' drones, the eye in the sky, the
  frigates, the sub-houses' flyers, the small windtraps and the great houses' walls; the
  Harkonnen drone `HKADP` they do not.
- **The campaign's battles for a territory** (types 2 and 3). A side stands while it has a
  building that is neither `ExcludeFromCampaignLose` (`+0x3ba`: walls and small windtraps) nor
  `Incidental`, or an MCV. No other unit counts. A side in a counted retreat (`0x5240c0`) has
  not lost yet.
- **Scripted missions** (`+0x50` of the game's setup, set by `SetupMissionData`, `0x490f30`).
  Never by itself: only the script ends them. The first missions' scripts never lose, but send
  more units once the player has none. `NormalConditionLose` asks by the campaign's rule.
- **What is left** of a side that has lost, units and buildings, has its health set to nothing
  (`0x53b4c0`).

A computer's side has a building to stand by from the start: its construction manager puts a
finished construction yard of its house at its start point if it has neither a yard nor an MCV
(`0x42e9b0`, from `0x47e9e0`), after the buildings kept from an earlier battle are put back
(`0x480000`).

## What the cursor does over a thing

The battlefield's hover code (`0xbb0e0` to `0xbba09`) finds what the cursor is on, puts up its
name (`0xbd640`) and chooses what a click would do (`0xb9cd0`), kept at `+0x198`; `0xbd0d0`
turns that into a cursor, kept at `0x812df0` in memory.

- **Picking.** Every node of a thing's model is named `~` and its handle in hex (`0xfafc0`), and
  the ray's nearest node so named is the thing (`0x1771f0`). Nothing is left out by its kind.
- **Modifiers.** Shift, Ctrl and Alt are bits 1, 2 and 4 (`0xd7892`), read at `0x812e1c` in
  memory: add to the selection, force an attack, force a move.
- **Attacking.** `0xba100`: with Ctrl, the attack is offered on anything the selected units'
  weapons can hit; without it only if `0x197750` says the player's side and the thing's are
  enemies (a relation of 1; 2 is neutral, and 3 reads as 0). No rules key has a part in it.
- **Whose things are.** `0xe658a` makes side 14 an enemy of all and side 15, the scripts'
  `GetNeutralSide` (`0x68710`), neutral to all. A map's things go to the player, an enemy or
  side 14 by their owner figure 0, 1 or 3, and to side 15 by any other (`0xe65c1`). So the
  gallows, barrels, trees, wrecks, houses and a map's frigates of side 15 need Ctrl. Ours lets
  the wrecks that leave a crate be attacked without it, by choice.
- **Names.** The name is the kind's entry in `ObjectTips` of the disc's string tables
  (`0x146430`); a kind with none shows nothing. The gallows ("Gallows") and the three houses'
  frigates have entries. Of the rules' kinds only these have none: `GPSFXLavasmoke`,
  `GPSFXLavasmokeNL`, `GPSFXGreensmoke`, `GPSFXGreensmokeNL`, `INGUCyclopseHouse`, `CubScout`,
  `INYakHauder`, `GUWormCatcher`, `FakeHarvester`, `SmallWorm`, `SurfaceWorm`, `BigWorm`.

## How the projector makes its replicas

The projector is `0x16f890`–`0x1706eb`, its replicas `0x170b50`–`0x1710f9`.

- **Order.** The cursor asks each selected unit, before all but deploying what it is on and only
  with no key held, whether it would project what is under it (`0xba9d0`, `+0xd8` of its virtual
  table, `0x16fd10`): any unit, whoever's, that is `Projectable`, not flying and not a replica.
  With room it shows `ATTACK`, without it `CANT_ATTACK`; the click goes to the projectors alone
  (`0xbc859`).
- **Room.** The three tiles by three from the third ahead of it must be ones it could drive on
  with nothing there (`0x16fe90`). Where the replica goes on to, from the fifth ahead, there may
  be no building, no enemy and no deployed unit (`0x16ff30`).
- **Birth.** The replica is made at the first (`0x194250`) and told to go to the second
  (`0x1701fd`). It stands and holds its fire over `ReplicaProjectionTime` and
  `ReplicaVanishTime` (`0x170dc0`), scaled by `0x170f40`.
- **End.** Its health is the projector's `Lifespan`, one less an update. It fades at none, at any
  hit (`0x170cb0`), without its projector, or with another side's unit within its own `Size` in
  tiles (`0x15ee70`).
- **Looks.** It has the colours of what it copies (`+0x184`). `0xf8260` gives its model white
  vertex colours, and `0x11fad` then builds its corners with those and no normals, so no light
  shades it. Its health bar is a whole unit's to all but its own side (`0xc72bc`), whose tip also
  says `Replica` (`0xbd701`).

## Who comes out of a destroyed building

`0x878b0` makes the building's `NumInfantryWhenGone` (`+0x348` of its type) of what `0x84f10`
picks: its `ObjectTypeWhenGone` (`+0x35c`) if it has one, else the cheapest `Infantry` with a
weapon (`+0x3cd`, set by a `TurretAttach` that has a bullet) of the building type's own `House`
(`+0x80`), not of the side that has it. They go to that side, or to the killer with
`GiftsToKiller`. So `HKLightInf`, `ATInfantry` and `ORChemical` come only out of their own
houses' buildings, `TLContaminator` out of the Tleilaxu's, `IMSardaukar` out of the Imperial,
`FRFremen` out of the Fremen's and `IXSlave` out of Ix's. The Guild and `Incidental` have no such
infantry, so no one comes out of theirs.

## How pictures are blended

The picture loader at `0x41c931` reads the marks in a picture's name: `!` sets flag `0x4`, and
`!` with `@` also `0x200`. The effect loaders at `0x4b3320` (called from `0x46e3d1`) and
`0x4b34c0` (numbered pictures, `%s%d.tga`) clear `0x200` and set it again unless the name holds
`@`, so an effect's picture not marked to be seen through is added whole, its alpha left aside.
`0x4cfdb0` sets `0x200` on its picture whatever it is named. The selection halo's pictures
(`health\script.txt`) keep the loader's marks: `@!Health`, `@!Harv` and the other bars are
added, `!Halo`, `!Veteran`, `!guard` and `!%star` laid over by their alpha. Hence the Hawk Strike's beams, the
Atreides palace's beam and the hawk over what flees, painted with `eaglebeam.tga`, whose alpha
is nothing anywhere, and its hawk's `eaglewing.tga`, show only added.

Every model's own pictures come in the same way: the model reader asks `0x421400` for each, which
calls the loader hooked into `0x673514`, `0x54b5a0` (set at `0x4d6a37`), and that `0x54b7b0`. At
`0x54ba85` it clears `0x200` for a name with `@` and sets it for any other, so a model's
see-through picture without `@` is added whole. Hence the ring behind the popup a battle loads
under shows both its halves, though its left one's `!emprings1_128.tga` has an alpha of nothing
anywhere. Ours adds whole only such pictures of the menus' scenes; the others without `@`, the
`%` ones among them, it still adds as much as their alpha shows.

A picture marked `!` is drawn blended, with alpha testing off (`0x40ee20`): added with
`0x200` (D3D `ONE`/`ONE`), multiplied with `0x80` (`ZERO`/`SRCCOLOR`), and otherwise laid over
what is behind by its alpha (`SRCALPHA`/`INVSRCALPHA`). One whose file keeps no alpha, as a
24-bit TGA, is given one as it is handed to Direct3D (`0x408980`, `0x408d0d`): the figure of
the two digits right after its `!`, if there are, 17 times over; otherwise the brightest of
its red, green and blue shifted down by 2, a quarter of it. So a particle's smoke such as
`!@sm`, grey puffs on black, shows faintly and nothing of its black.

## How the models' particle systems run

A model's effects block starts with `FXDataHeader`, padded to `0x14` bytes, then its version
(5 on the disc), a count, and a byte: if the version is above 2 and the byte is not 0, the
particle systems follow, read at `0x4b3880`. They are a count, then each system (`0x4b34c0`,
`0x6c` bytes in memory), then the size of the table of what the animation sets off and the
table (`0x5447c0`). Each system is read in this order:

| Read | In memory | What |
| --- | --- | --- |
| Name's length and name | `+0x44` | As `73D83BE0#320`; the events name it |
| 32 bits | `+0x00` | Not used by the particles (0, 1 or 2) |
| 32 bits | `+0x04` | How many particles at a time |
| 32 bits, 32 bits | `+0x08`, `+0x0c` | Life in updates, and up to how many more by chance |
| float | `+0x10` | Speed, in world units an update |
| float | `+0x14` | Fall, read again further on and kept then |
| float | `+0x18` | Size; half of it is set on the particle |
| 3 × 32 bits | `+0x1c`–`+0x24` | Red, green, blue as given off |
| 32 bits | `+0x34` | Updates each picture shows after the first |
| 32 bits | `+0x38` | Updates between bursts; -1 for one burst whose particles stay on the part |
| float | `+0x3c` | Spread in degrees: 0 any way; above 0 a cone; -1, -2 and others a ring |
| float | `+0x40` | How much less far each update it flies along the way it was given off |
| float | `+0x14` | Fall: how much farther each update it falls than the last |
| 32 bits | `+0x2c` | How many pictures, read as the name then 0, 1… then `.tga` (`%s%d.tga`) |
| Name's length and name | `+0x30` | The pictures' name |
| From version 4: 32 bits | `+0x28` | Alpha as given off, never used |
| 3 × 32 bits | `+0x54`–`+0x5c` | What is added to each color an update, clamped to 0…255 |
| 32 bits | `+0x60` | What is added to the alpha, never used |
| 32 bits, 32 bits, float | `+0x50`, `+0x68`, `+0x64` | Updates before the color changes, and before the size is multiplied, each -1 for never; and what it is multiplied by |

The table is a count of tracks, each its number of frames, the length of a name, how many
effects each frame from 0 sets off, the name, then the effects one frame after another
(`0x46edc0`). Each effect is its kind, 100, and bits for what it carries: names for `0x02`,
`0x04` and `0x10`, and 8, 4, 8, 96 and 12 bytes for `0x08`, `0x20`, `0x40`, `0x80` and
`0x100`. The FX manager's switch (`0x46e170`) hides a part for kind 1, shows it for 2, starts
the named system on the named part for 3 (`0x4b1cc0`) and stops it for 4 (`0x4b1de0`), which
also takes away the particles that stay on that part (`0x4b3990`).

Once an update (`0x4b2190`), each system going waits out its updates between bursts; then it
gives off its particles at its part's middle (`0x410510`), the way the part's -z points: each
with its life, its picture from the first, its color, and flying at its speed that way, or
turned off it, or round a ring, by its spread (`0x4b2671`). Then each particle (`0x4b2ca0`)
loses an update of life, unless it stays on its part, and goes when it has none; one on its
part goes where the part is; any other moves by its speed less how much it has slowed, along
the way it was given off, and down by how far it has fallen, then slows and falls by more.
Its color changes and its size grows each update from their own updates on, and it shows
its next picture after its updates for each. There are at most 2000 particles; a new one past
that takes the place of one by chance. None are given off where the player cannot see, and
fewer when the game runs below 25 frames a second. A particle's picture is added to what is
behind it unless its name has `@`, when it is seen through (`0x4b34c0` sets flag `0x200`).
Particles are not turned: each update writes for each into one of two lists of points (2000
and 100, made at `0x4b1764`) only where it is, half its size and its color, with the place of
its picture among the system's frames copied beside it (`0x4b30ff`), and nothing to turn it
by; each shows square to the screen.

A building going up is welded by its `_HC` model's own systems: 18 `!D1light` sparks an update
from each `#part…` node its `Construct` run has started them on. Not every model has them: on
the disc the turrets, windtraps, walls and sub-houses' buildings have none, nor do the Atreides
barracks, outpost, hangar and starport, the Harkonnen outpost, factory, smelter and palace, and
the Ordos refinery; the helipads have a flash (`!Dlight`) only.

## How a bullet flies and whom it hurts

A bullet's update is at `0x88640`. It goes by the rules' keys, which `BulletAttributes`
(from about `0x128400`) stores in the bullet's type: `Homing` at `+0x39a`, `Continuous` at `+0x39e`,
`BlastRadius` at `+0x314` (16 if the rules give none) and `FriendlyDamageAmount` at `+0x3b0`
(100 if they give none; `DamageFriendly = False` makes it 0).

- `Homing` (`0x896e0`): once its `HomingDelay` is over, it turns by up to its `TurnRate` on
  each update towards where its target is now, and flies for up to twice the way there. The
  Devastator's `DevRocket_B` is one, its `DevPlasma_B` is not.
- `Continuous` (`0x89240`), as the sonic tank's `Sound_B`: it flies its range (`0x194cef`),
  never under the ground, and **deals its damage on every update**, not once to each it meets.
  When the range is out it goes to where it was aimed and deals it there once more, and for its
  `LingerDuration` after that.

Whom it reaches (`0x88750`): each unit but the one that fired it, within its `BlastRadius` and
12.8 for each step of the unit's `Size`; and the building on the square it is over (`0x889c0`).
The damage (`0x88d50`) is taken down to the `FriendlyDamageAmount` only for the shooter's own
side (`0x89001`): an ally takes all of it.

- `Trajectory` (`+0x3ab`, `0x893a0`): it is lobbed, falling by `BulletGravity` on each update, and
  bursts where it was aimed. It comes down on the ground among buildings.
- Any other flies straight to where it was aimed (`0x89570`), and one whose `Speed` is below 0
  strikes there at once (`0x890d0`).

One in the air stops early (`0x89b60`) where it is 16 under the ground, or 16 under the `RoofHeight` of
a building it was neither fired from nor at, which it is put halfway up. What is not lobbed is
aimed halfway up its target's `RoofHeight` (`0x89dd0`).

So a sonic wave strikes a tank it goes straight through four or five times, for 720 each, and
one of its own side's for 360 each, of a sonic tank's 2000 health.

An anti-aircraft mine (`AirborneMine`, `+0x3c0`) looks for the enemy aircraft nearest it, along the
ground, within the `MinRange` of the bullet its `Resource` names (`0x165920`): while it waits (state
`0x15`), and while it attacks (state 8), when it has to be the one it was told to. It does not
on its way elsewhere. It lets go of as many of those as its `Lifespan`, evenly all the way round,
each level and 32 out from it, and is gone. It can be told to attack what is up in the air (`0x165410`).

An Ixian infiltrator (`UnitInfiltrator.CPP`, `0x16c150`) told to deploy goes up once its `Lifespan`,
5 updates, is over, and cannot take it back: in the bullet its `Resource` names, `SaboteurBomb`,
and, as whatever dies, in its `ExplosionType` (`0x15ebe7`). Every other side's units less than its
`BlastRadius`, 10 tiles, from it are then seen for its `Damage`, 100 updates (`0x0c3740`).

## What is seen of firing and damage

- **Firing**: a gun's bullets leave at the frames of its model's firing run that its effects
  block marks (kind 10), each out of the weapon end the mark numbers.
- **Trails** (`0xeb5b0`): what has a `MissileTrail` leaves a point an update, at most its
  `MissileTrailLength`, swung aside and up by two sines that its `…WiggleFreq` turns, its
  `…WiggleScale` wide at first and times its `…Delta` after each. The first point is not swung. It is
  drawn with `systemmissiletrail_32.tga`, eight columns of four texels, one for each kind, fiery at
  the top, by the missile, and grey at the bottom.
- **Craters** (`0xac948`): an explosion with a `DamageToTile` adds up to as much, by chance, to the
  byte of the square it goes off on, up to 255; the byte's top two bits pick its picture.
- **Light** (`0xac8c6`, `0xacbc0`): every explosion, a muzzle flash too, gives a light of
  (255, 180, 39) 50 above it. Its range goes up to 410 over 4 updates and down to nothing over the
  next 28. `d` away it is as strong as 1 / (0.00001 + 0.001 d + (33.3333 − 0.001 range) (d / range)²).
- **Damage** (`0xf9f40`): what has less than 0.33 of its health left shows its `DamageEffect`, an
  explosion's model that goes round, unless it is a replica.

## How a unit aims, and what it fires moving

Each named run of a model says which of its five animations playing at once it is of: the third
number after the run's name (`0x564200`, `0x552126`). A gun whose `Fire N` run is of any but the
first fires at any time, moving too; one of the first only standing. On the disc the former are
the Buzzsaw's and the flame tank's two guns, the Devastator's rockets, the Mongoose, the sonic
tank, the laser tank, the Ordos APC, the Deviator, the gunship, the ornithopter and the
Harkonnen and Atreides air drones.

On every update (`0x551ad0`) a gun turns towards its target by its joints'
`TurretYRotationAngle` and `TurretXRotationAngle`, as far as their least and most let it, on the
move too. What that leaves the body turns by its own `TurnRate`, standing (`0x551980`). It fires
once nothing is left to turn, a joint's `AcceptableAim` counting as nothing (`0x5510b0`).

With nothing to fire at, a gun that turns waits 200 updates, and then turns level towards a
direction by chance between its least and most, for 20 to 199 updates, over and over
(`0x5511d0`); on the move it comes back to face ahead (`0x552df0`). A turret that pops up plays
`Deploy Gun` before it fires and `Undeploy Gun` as soon as it has nothing to fire at
(`0x486a50`).

## Who is seen

What is `Stealthed`, or `StealthedWhenStill`, counts updates (`0x55f150`). Every bullet it lets
go sets the count to `StealthDelayAfterFiring`, 10; it counts down, and at 0 the unit is hidden.
One `StealthedWhenStill` counts up instead while it moves, and at `StealthDelay`, 30, is seen. It
is seen besides (`0x55f070`) while it plays a run of firing, below 0.33 of its health, deployed,
and with an enemy unit within its own `Size` in tiles (`0x55ee70`); and what has an
`UnstealthRange` finds every enemy within so many tiles, setting its count as firing does. A
condition of the campaign's computer sides at `0x55f076` is not read yet.

## Who ducks

Every hit on a unit that `CanBeSuppressed` has a chance of one in `SuppressionProb`, 5, to
suppress it for `SuppressionDelay`, 200, and up to 39 updates more by chance, unless it is so
already (`0x563b00`). Meanwhile it plays `Lay Down` standing, `Crawl` moving and `Lay Down Fire`
firing (`0x563095`), and goes at the second figure of its `Speed`, or half its first if there is
none (`0x5641a0`); it is hurt as much as ever. Told again within 10 updates to go to the same
square, it gets up and runs (`0x55e271`).

## How a repair vehicle mends

With nothing to do it goes to the nearest hurt unit of its own side, not an ally's, within
`RepairTileRange`: not a building, not in the air, and not of a kind with `CanBeRepaired = FALSE`
(`0x5706f0`). Within a square of those that takes up (`0x4c2c80`) it turns to it at its
`TurnRate`, plays `Repair Arms Out`, then `Repair Arms Hold` over and over, giving 5 of health on
every update (`0x5707f0`, `0x4c2870`), and at the end `Repair Arms In`. Pads only load
(`RearmRate`, `0x442f7b`); nothing else mends units but their own `CanSelfRepair`.

## What an Eye in the Sky lets go

Deployed (`0x5683d0`), it goes up in its `ExplosionType`, leaves one `ORSaboteur` where it was,
and lets 10 of its `Resource`'s bullets go, one every 36 degrees round, level, each at a speed by
chance from 1 to the bullet's own `Speed`, to fall by `BulletGravity`.

## Which model a building going up is drawn with

A model is loaded by its name, the suffix of its piece of wall (`0x602e20`: none, `_End`,
`_Middle`, `_Corner`, `_TJoin`, `_Cross`) and `_HC` or `_H0` to `_H3` (`0x4f8680`), and one not on
the disc leaves its place empty (`0x4fc54f`). A joined piece of wall whose `_HC` is empty is drawn
as the plain wall's, and anything else whose is, as its whole model (`0x4fa928`). Only the plain
wall's runs are kept, for all its pieces (`0x4fc5a1`). The disc has `_HC` models of the plain wall
and the corner.

The picture loader reads a figure only from the two characters right after a `!`, and only if
both are digits (`0x41c973`): `!05halfblack` has 5, while `!%01fire` and `!5flash` have none.

## Where buildings and made units stand

The disc's space is left-handed: a model's x runs to its left. Of the `Occupy` grid of a
building facing +z, column `c` is so the `(w − 1 − c)`th from the least x.

- **An object of a map** (`0x0e6560`, `0x0e6680`) stands with the first square across and down
  of its whole `Occupy` grid, the `s` rows too, at its point. Its facing's number goes through
  `0x0c33c0`: 0 is −z, 1 +x, 2 +z and 3 −x.
- **What a script or the game puts down** (`0x1951b0`, `0x1953e0`) stands at its very point
  (`0x194fb0`), or else at the middle of the first square round it that it fits (`0x0e5eb0`),
  ring by ring as far as the greater side of the map. Ring `r` starts at `(r − 1, r)` and runs
  along the greatest z towards −x, along the least x towards −z, along the least z towards +x
  and along the greatest x towards +z. If it fits nowhere it is not made.
- **A building** has its grid's origin (`0x087bf0`) at `floor(point / 32 − offset[facing])`,
  the offsets worked out at `0x12aa60`. It fits (`0x196b20`, `0x195d70`) if every square it
  takes or keeps clear (`s`) is on the map, on ground of its `Terrain`, and free.
- **A unit made in a building** (`0x13df50`) comes out of the side's primary one once its door
  is open. `DeployTile` gives up to three pairs of squares of its `Occupy` grid (`0x127b80`):
  the unit appears on the first of a pair, once no other stands there, facing as the building
  does, and is sent to the second, then to the gathering point if there is one. A barracks'
  `2,4 2,2` is from the middle of its front to the square just out from it.
- **With that square taken** (`0x162110`) it goes to the free one nearest it: up to 10 squares
  off, twice as far each time none is; of those as near, the nearest to the unit; then the least
  z, then the least x. A square is free (`0x1613f0`) if it is on the unit's `Terrain`, on the
  same stretch of ground, without a building, and is where no other unit stands or goes to stay.
  Those only passing over it do not count, and nobody there before is asked to move: this is how
  soldiers come to stand in rows before a barracks.

## Which faces of a model are drawn

Culling is set once, as the device is made (`0x017ca0`, `0x017d80`), to `D3DCULL_CCW` and never
again: a face shows by the order its corners are drawn in, and its normals have no say. A `?`
at the start of a part's name (`0x0fb2ac`) leaves the part without a shadow; it is drawn.

`[Shroud]`, `FogAmount` and `FogAlpha` of the art's rules (`0x11b8b0`) are for the radar alone.

## How aircraft fly and circle

What flies goes to a point by `0x042030`. Its nose comes round to it by up to twice its
`TurnRate` an update. While the point is more than a quarter turn off its nose, it stays where it
is; after that it goes straight there at its `Speed`, whichever way it faces. Nearer than about
`Speed / TurnRate`, and not facing it yet, it goes at a share of its `Speed`: how far it is of
that. The speed it works out gaining 0.4 an update (`+0x58`) is used for nothing.

Once there, what has `Circles = TRUE` (`Carryall`, the drones of `ATADP` and `GUNIAP`,
`TLINFlyer`, `GUScavenger`, `StuntFrigate`) is moved by `0x041ce0` instead. Each update it turns,
always from +z round towards +x, and goes on a quarter of its `Speed` along its nose:

1. As it gets there it notes the place and turns by half its `TurnRate`: a circle of
   `Speed / TurnRate / 2`.
2. Once it is `Speed / TurnRate` from that place, half way round, it turns by a quarter of its
   `TurnRate` instead: a circle of `Speed / TurnRate`, whose middle is the place it was sent to.

One that attacks (`0x165480`) flies at its target until that is in reach, and then goes round the
wide circle from where it is, until it is out of reach again.

A gunship flies at its target until it has it in reach and fires (`0x169dc5`), and then a loop, on
which it fires at nothing (`0x169ac0`): straight on for π / (2 `TurnRate`) updates at its full
`Speed`, round by its `TurnRate` an update for π / `TurnRate`, one way or the other by chance, and
both once more, which brings it back to where it began.

An ornithopter takes the first of eight places about its target that no other of its side's at
that target has (`0x16e640`), each an eighth of the way round from the last, the first towards +x,
a tile within its range (`0x16e750`); with none left it makes for the target. There it stays with
its nose on the target, and once that has been in reach for 80 updates slides round it for 20, 0.02
radians each, one way or the other by chance, firing at nothing (`0x16e9d0`). Then it stays again
for as long. With its target out of reach it makes for its place again.

No flier moves to where it would touch another (`0x041bc0`), as spheres of 16 a square of `Size`.
It stays, and one of the two makes room (`0x043f10`): one with nothing to do (state `0x15`) goes
to a point in a direction at random, 8 squares off, or 3 if it does not circle (`0x0434aa`), or
turns by its `TurnRate` if that is off the map. Otherwise the higher one goes up by its `Speed`
for 8 updates (`0x044000`), going nowhere else, and so passes over. What is above the height it
flies at comes down by half its `Speed` an update (`0x041f40`).

A carryall and the Eye in the Sky lean 0.05 radians an update to the side of what they make for,
up to 10 times that, and back once it is less than 0.1 off their nose (`0x041810`); a gunship and
an ornithopter 0.1. One that circles makes for a point to its inner side, only so that it leans
in. The air drones (`unitADF.cpp`) do not lean.

Whatever flies does so 450 over the map's level (`0x1c4e44`), wherever the ground is. It goes up to
that (state `0x1c`, `0x0439cc`) and comes down by its `Speed` each update, going nowhere meanwhile,
and rests its `HeightOffset` over the ground. The starport's frigate does the same (`0x169301`).

A carryall right over what it takes (state `0x17`, `0x04367b`) turns to its heading and comes down
until it is its own `HeightOffset` and the other's `RoofHeight` over the ground. If that is still
right under it, it takes hold, for as long as its `Pickup` run plays, 8 frames, and for an enemy's
the `AdvCarryallPickupEnemyDelay` more (`0x042d87`), and goes up with it. The other is held just as
far below it all the way (`0x041a0c`): there are no cables. Where it is to leave it, it comes down
(`0x043b1b`), plays `Pickup` again, lets go (`0x042df5`) and goes up.

A saboteur leaving an Eye in the Sky goes up by 20 in the first update, by one less in each of the
24 after it (`0x171281`), and then comes down by 5 an update (`0x171318`).

Ours does the same (`fly_on`, `circle`, `make_room_in_the_air`, `climb` and `carry` in
`src/units.rs`). What differs: some maps have mountains higher than 450, which ours go over and the
original's go through; what sits on pads goes up and down past others without making room; and ours
is let go of only where a machine can stand.

## The list of a loading battle

The popup a battle loads under is `progress.xbf` with `ProgressBar.txt` over it. Each report
(`0x119890`) moves the bar and adds its line to `MessageListBox`, at the left; a campaign's
briefing goes in `ProgressBriefingBox`, in the middle (`0x108720`). Both are the interface's
`ListBox` with `Wrap` (`0x0dfee0`): a line is broken at the last space before the box's width,
or at a letter without one (`0x0df2c0`). A row is 30, the height the table of fonts (`0x1c74d8`)
gives `Standard`, times the box's `Size`: 0.6 for the list, 0.8 for the briefing. As many rows
are drawn as fit in the box (`0x0e0ff0`), from the first: 17 and 16. Neither has a scroll bar,
so what comes after that is not seen.

## Saved games

A saved game is a file `<name>.igs` in `SAVED_GAMES`, its name the game's. Written at
`0x543c10` and read at `0x543ef0`, it is, all numbers little-endian:

| What | Size |
| --- | --- |
| The header (`0x4ad010`): 1; `DUN3`; version 32.0 as two 16-bit numbers; the number at `0x7bcd68`, perhaps the build; the kind of game; 1 for a battle, 0 for the campaign's map, with three bytes of padding; the random seed; the sum of the co-op players' names' letters, else 0 | 32 |
| How many tags | 4 |
| Each tag, the last added first: its name's length and letters, no zero after them; its size; where it starts in the block | 12 + the name |
| The block's size, then the block: its unpacked size, then itself packed by zlib 1.1.3's `compress2` (`0x59d640`) | 4 + 4 + packed |
| The closing tag, `CSTeminateTag` (so spelt), as a name is written | 4 + 13 |

A battle's tags (`0x4803e0`) are `Random`, `CBattleManager`, the world's (`CWorld::Save`,
`0x596ff0`: `Model Block`, `WorldBulletCache`, `WorldIDCountChunk`), `MissionColours` and
`Radar`, with those of the subsystems it calls in between; the AI's own save code names
`AiCM%d`, `AiUC%d` and `AiPSave%02d%d`. The campaign's
(`0x48f700`) are `Random`, `CampaignManager Territory`, `ReserveMoves` (0x528 bytes of the
campaign as they lie), `CCampaignPlayer%2d` for three, `CMap%2d` for eight, `Phase Manager`,
`Phase Manager Extra`, `MissionPicker`, `UIHelpers`, `CoopMovies`, `CampaignStorms` and
`DifficultyLevel`. What is in them is the objects' memory as it lies, pointers to their
classes' tables among it.

The campaign saves itself as it enters a phase (`0x48f170`), as `<HOUSE> <chapter>.igs`:
the house's name in capitals (`AtreidesCaps`) and, by the phase, `Chapter 1` to `Chapter 3`
for 1 to 3, `Heighliner` for 10, `Defense` for 11, `Assault` for 12 and 20, `Endgame` for 13
and `Civil War` for 14 and 15 (the table at `0x48f6e0`); no other phase is saved at. The
load and save screen, `LoadSave` (`LOADSAVE.TXT` in `UI0001`), is opened from the main menu,
the battlefield's menu, the campaign's map (`CampaignLoadSave`), the briefing
(`BriefingloadSave`) and the score screen (`ScoreLoadSave`).

Ours writes the same file, with tags of its own: `OpenEmperor`, its version, and `Battle` or
`Campaign` (`src/save.rs`).
