# What a skirmish cannot build

Every building and unit the original's `Rules.txt` lists, or lists and comments out, that no
side can build in a skirmish, and where the campaign puts each one.

A skirmish side is one of the three great houses. It builds its own house's buildings and
units, and the `Harvester`, `MCV` and `Carryall` every house has. Allied with a sub-house, it
also builds that sub-house's main building (`TLFleshVat`, `IXResCentre`, `GUPalace`,
`IMBarracks` or `FRCamp`) and the two units it makes. Everything else is in the table.

**Reading the table**

- **Name**: what the game's text strings (`STRINGS0001`) call it, by its rules name; — where
  they have none.
- **On maps**: the maps whose own objects include it, as each map's `test.xbf` lists them.
- **In mission scripts**: the scripts that name it, put down, given, or checked for. A
  territory battle's script fights on that territory's map: `ATP2M4IX` is the Atreides,
  phase 2, attacking (`M`; `D` defending) territory 4 with Ix, on map `#t4`.
- **—**: no map or script on the disc has it.
- Up to three of each are named, then how many more there are.

The large windtraps and smelters are commented out in the rules, but the disc has every
house's model of them. Our `--large-windtraps` and `--smelters` let a side build them.

| Kind | Rules name | Name | House | Why a skirmish cannot build it | On maps | In mission scripts |
| --- | --- | --- | --- | --- | --- | --- |
| Building | `HKFactoryFrigate` | Harkonnen Frigate | Harkonnen | No `PrimaryBuilding` | `#h1` Atreides Heighliner, `#h2` Ordos Heighliner, `#h3` Heighliner Mission and 1 more | — |
| Building | `HKConYard` | Harkonnen Construction Yard | Harkonnen | No `PrimaryBuilding`: a construction yard comes from deploying an MCV | `#t1` Harkonnen Jump Point, `#a3` Harkonnen Capital, `#c1` Harkonnen Civil War Attack | `ATENDMission`, `ATTutorial`, `HHK Civil War Defence Mission` and 5 more |
| Building | `ATFactoryFrigate` | Atreides Frigate | Atreides | No `PrimaryBuilding` | `#h1` Atreides Heighliner, `#h2` Ordos Heighliner, `#h3` Heighliner Mission | `Atreides Heighliner Mission`, `HHK Heighliner Mission` |
| Building | `ATConYard` | Atreides Construction Yard | Atreides | No `PrimaryBuilding`: a construction yard comes from deploying an MCV | `#t33` Atreides Jump Point, `#a1` Caladan Capital | `ATStart`, `ATTutorial`, `HKENDMission` and 1 more |
| Building | `ORFactoryFrigate` | Ordos Frigate | Ordos | No `PrimaryBuilding` | `#h2` Ordos Heighliner, `#h3` Heighliner Mission | `HHK Heighliner Mission` |
| Building | `ORConYard` | Ordos Construction Yard | Ordos | No `PrimaryBuilding`: a construction yard comes from deploying an MCV | `#t31` Ordos Jump Point, `#a2` Draconis IV Homeworld | `ATENDMission`, `ATP1M9GN` (`#t9`), `HKENDMission` and 4 more |
| Building | `HKRefineryDock` | Extra Refinery Pad | Harkonnen | No `Cost`: a refinery's extra dock, which comes with its upgrade | — | — |
| Building | `ATRefineryDock` | Extra Refinery Pad | Atreides | No `Cost`: a refinery's extra dock, which comes with its upgrade | — | — |
| Building | `ORRefineryDock` | Extra Refinery Pad | Ordos | No `Cost`: a refinery's extra dock, which comes with its upgrade | — | — |
| Building | `BeaconFlare` | Beacon | Incidental | A marker a script puts down | — | `ATTutorial` |
| Building | `INHouse` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t26` Bidriyah Sink | `ATP2M16TL` (`#t16`), `ATP3D1FR` (`#t1`), `HKP1D7HK` (`#t7`) and 8 more |
| Building | `INMartHouse` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t14` Huanui Basin, `#t18` Hajra Plains, `#t20` Plaster Basin and 8 more | `ATP2M16TL` (`#t16`), `ATP3D1FR` (`#t1`), `HKP1D7HK` (`#t7`) and 8 more |
| Building | `INMartHouse2` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t14` Huanui Basin, `#t18` Hajra Plains, `#t24` Sihaya Ridge and 7 more | `ATP2M16TL` (`#t16`), `ATP3D1FR` (`#t1`), `HKP1D7HK` (`#t7`) and 7 more |
| Building | `INPalace` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t27` G'Albana Valley | `ATP2M16TL` (`#t16`), `ATP3D1FR` (`#t1`), `HKP2M17TL` (`#t17`) and 4 more |
| Building | `INStore` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t25` Tsimpo Heights, `#t6` Alazor Steppe | `ATP2M16TL` (`#t16`), `ATP3D1FR` (`#t1`), `HKP1D7HK` (`#t7`) and 8 more |
| Building | `INStore2` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t25` Tsimpo Heights, `#t26` Bidriyah Sink, `#t27` G'Albana Valley and 3 more | `ATP2M16TL` (`#t16`), `ATP3D1FR` (`#t1`), `HKP1D7HK` (`#t7`) and 8 more |
| Building | `INWorkshop` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t27` G'Albana Valley, `#t6` Alazor Steppe, `#u2` Or Start and 1 more | `ATP2M16TL` (`#t16`), `ATP3D1FR` (`#t1`), `HKP1D7HK` (`#t7`) and 9 more |
| Building | `AKINhungfigure` | Gallows | Incidental | Scenery or a prop: nobody's | `#t10` Tsimpo Rise, `#t11` Qanat Pass, `#t17` Chin Rock and 6 more | — |
| Building | `AKINhungfigure2` | Gallows | Incidental | Scenery or a prop: nobody's | `#t10` Tsimpo Rise, `#t11` Qanat Pass, `#t17` Chin Rock and 6 more | — |
| Building | `AKINhungfigure3` | Gallows | Incidental | Scenery or a prop: nobody's | `#t17` Chin Rock, `#t7` Bilar Slopes, `#t8` Baklawa Flats and 3 more | — |
| Building | `AKINhungfigure4` | Gallows | Incidental | Scenery or a prop: nobody's | `#t1` Harkonnen Jump Point, `#t10` Tsimpo Rise, `#t2` Shield Wall and 6 more | `ATP1M6FR` (`#t6`) |
| Building | `CNINATTree` | Tree | Incidental | Scenery or a prop: nobody's | `#t19` The Green Place, `#a1` Caladan Capital, `#d1` Atreides Homeworld Defence and 1 more | — |
| Building | `CNINATTree2` | Tree | Incidental | Scenery or a prop: nobody's | `#t19` The Green Place, `#a1` Caladan Capital, `#d1` Atreides Homeworld Defence and 1 more | — |
| Building | `CNINATTree3` | Tree | Incidental | Scenery or a prop: nobody's | `#t19` The Green Place, `#a1` Caladan Capital, `#d1` Atreides Homeworld Defence and 1 more | — |
| Building | `CNINATTree4` | Tree | Incidental | Scenery or a prop: nobody's | `#t19` The Green Place, `#a1` Caladan Capital, `#d1` Atreides Homeworld Defence and 1 more | — |
| Building | `HKINTrafford` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t1` Harkonnen Jump Point, `#a3` Harkonnen Capital, `#c1` Harkonnen Civil War Attack | `ATP1M6FR` (`#t6`), `HKP1M18GN` (`#t18`) |
| Building | `HKINTYower` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t1` Harkonnen Jump Point, `#a3` Harkonnen Capital, `#c1` Harkonnen Civil War Attack and 1 more | — |
| Building | `HKINTwafford` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t1` Harkonnen Jump Point, `#a3` Harkonnen Capital, `#c1` Harkonnen Civil War Attack and 1 more | — |
| Building | `HKINStepHouse` | Civilian Building | Incidental | Scenery or a prop: nobody's | — | — |
| Building | `HKINRockHouse` | Civilian Building | Incidental | Scenery or a prop: nobody's | — | — |
| Building | `HKINPyramid` | Civilian Building | Incidental | Scenery or a prop: nobody's | — | — |
| Building | `HKINMossPalace` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t1` Harkonnen Jump Point, `#t3` Dragons Nest | — |
| Building | `HKINHut` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t3` Dragons Nest | — |
| Building | `HKINHexhouse` | Civilian Building | Incidental | Scenery or a prop: nobody's | — | — |
| Building | `HKINHammock` | Civilian Building | Incidental | Scenery or a prop: nobody's | — | — |
| Building | `HKINApartments` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#a3` Harkonnen Capital, `#c1` Harkonnen Civil War Attack, `#v1` Harkonnen Homeworld Defence | — |
| Building | `HKINTennament` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t1` Harkonnen Jump Point, `#a3` Harkonnen Capital, `#c1` Harkonnen Civil War Attack and 1 more | `HKP1M18GN` (`#t18`) |
| Building | `HKINTennament2` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#c1` Harkonnen Civil War Attack, `#v1` Harkonnen Homeworld Defence | — |
| Building | `HKINTownhall` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t1` Harkonnen Jump Point, `#a3` Harkonnen Capital, `#c1` Harkonnen Civil War Attack and 1 more | — |
| Building | `HKINSultan` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#a3` Harkonnen Capital, `#c1` Harkonnen Civil War Attack, `#v1` Harkonnen Homeworld Defence | — |
| Building | `HKINHouse` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t1` Harkonnen Jump Point, `#a3` Harkonnen Capital, `#c1` Harkonnen Civil War Attack and 1 more | — |
| Building | `HKINHouse2` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t1` Harkonnen Jump Point, `#t3` Dragons Nest, `#a3` Harkonnen Capital and 2 more | — |
| Building | `HKINHouse3` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t3` Dragons Nest | — |
| Building | `HKINHouse5` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t3` Dragons Nest | — |
| Building | `HKINGiediRef` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t1` Harkonnen Jump Point, `#a3` Harkonnen Capital, `#c1` Harkonnen Civil War Attack and 1 more | — |
| Building | `ORINBubbleHouse` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t31` Ordos Jump Point, `#a2` Draconis IV Homeworld, `#d2` Ordos Homeworld Defense | `Ordos Homeworld Defense` |
| Building | `ORINIndi` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t31` Ordos Jump Point, `#d2` Ordos Homeworld Defense | — |
| Building | `ORINOuthouse` | Civilian Building | Incidental | Scenery or a prop: nobody's | — | — |
| Building | `ORINSnakehouse` | Civilian Building | Incidental | Scenery or a prop: nobody's | — | — |
| Building | `ORINTower` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t31` Ordos Jump Point, `#a2` Draconis IV Homeworld, `#d2` Ordos Homeworld Defense | — |
| Building | `ORINTower2` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t31` Ordos Jump Point, `#d2` Ordos Homeworld Defense | — |
| Building | `ORINTownhall` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t31` Ordos Jump Point, `#d2` Ordos Homeworld Defense | — |
| Building | `ORINhall` | Great Hall | Incidental | Scenery or a prop: nobody's | `#a2` Draconis IV Homeworld | `Ordos Homeworld Defense`, `Ordos homeworld assault`, `Ordos homeworld assault _Atreides` |
| Building | `ATINSultan` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t33` Atreides Jump Point, `#a1` Caladan Capital | `DAT Save The Duke` |
| Building | `ATINBrancastle` | Civilian Building | Incidental | Scenery or a prop: nobody's | — | `DAT Save The Duke` |
| Building | `ATINEagleHouse` | Civilian Building | Incidental | Scenery or a prop: nobody's | — | — |
| Building | `ATINStPauls` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t33` Atreides Jump Point, `#u2` Or Start, `#u3` Hk Start | — |
| Building | `ATINHouse2` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t33` Atreides Jump Point, `#a1` Caladan Capital, `#d1` Atreides Homeworld Defence and 2 more | `ATP1M19GN` (`#t19`), `DAT Save The Duke` |
| Building | `ATINHouse3` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t33` Atreides Jump Point, `#d1` Atreides Homeworld Defence, `#u2` Or Start and 1 more | `ATP1M19GN` (`#t19`), `DAT Save The Duke` |
| Building | `ATINHouse4` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t33` Atreides Jump Point, `#a1` Caladan Capital, `#d1` Atreides Homeworld Defence and 1 more | `ATP1M19GN` (`#t19`), `DAT Save The Duke` |
| Building | `HLINLighGate` | Energy Gate | Incidental | Scenery or a prop: nobody's | `#c1` Harkonnen Civil War Attack, `#h1` Atreides Heighliner, `#h3` Heighliner Mission | `ATP1M6FR` (`#t6`) |
| Building | `HLINMhut` | Maintenance building | Incidental | Scenery or a prop: nobody's | `#h2` Ordos Heighliner, `#h3` Heighliner Mission | — |
| Building | `HLINMHut2` | Maintenance building | Incidental | Scenery or a prop: nobody's | `#h1` Atreides Heighliner, `#h2` Ordos Heighliner, `#h3` Heighliner Mission | — |
| Building | `HLINOxygen` | Oxygen recycling plant | Incidental | Scenery or a prop: nobody's | `#h3` Heighliner Mission | `Ordos Heighliner Mission` |
| Building | `HLINElectricVent` | Cooling Vent | Incidental | Scenery or a prop: nobody's | `#h3` Heighliner Mission | — |
| Building | `GPSFXLavasmoke` | — | Incidental | Scenery or a prop: nobody's | `#a3` Harkonnen Capital, `#c1` Harkonnen Civil War Attack, `#h2` Ordos Heighliner and 2 more | — |
| Building | `GPSFXLavasmokeNL` | — | Incidental | Scenery or a prop: nobody's | `#a3` Harkonnen Capital, `#c1` Harkonnen Civil War Attack, `#v1` Harkonnen Homeworld Defence | — |
| Building | `GPSFXGreensmoke` | — | Incidental | Scenery or a prop: nobody's | `#h2` Ordos Heighliner, `#u1` At Start, `#u3` Hk Start | `Ordos Heighliner Mission` |
| Building | `GPSFXGreensmokeNL` | — | Incidental | Scenery or a prop: nobody's | `#h3` Heighliner Mission | — |
| Building | `GUWormhead` | Emperor Worm | Guild | A sub-house's; an ally gets only its main building | — | `ATENDMission`, `HKENDMission`, `ORENDMission` |
| Building | `GURefinery` | Guild Refinery | Guild | A sub-house's; an ally gets only its main building | — | `ATENDMission`, `HKENDMission`, `ORENDMission` |
| Building | `GUbubble` | Guild Building | Guild | A sub-house's; an ally gets only its main building | `#t30` Rock Valley | `ATENDMission`, `HKENDMission`, `HKP2D9IX` (`#t9`) and 2 more |
| Building | `GUpyramid` | Guild Building | Guild | A sub-house's; an ally gets only its main building | `#t30` Rock Valley | — |
| Building | `Guglasstank` | Guild Building | Guild | A sub-house's; an ally gets only its main building | — | `ATENDMission`, `HKENDMission`, `ORENDMission` |
| Building | `INIXTower` | Ixian Building | Incidental | Scenery or a prop: nobody's | — | `ATP2M4IX` (`#t4`), `ORP2M17IX` (`#t17`), `ORP2M7IX` (`#t7`) |
| Building | `INIXTower2` | Ixian Building | Incidental | Scenery or a prop: nobody's | — | `ATP2M4IX` (`#t4`), `ORP2M17IX` (`#t17`), `ORP2M7IX` (`#t7`) |
| Building | `INIXDome` | Ixian Building | Incidental | Scenery or a prop: nobody's | — | `ATP2M4IX` (`#t4`), `ORP2M17IX` (`#t17`), `ORP2M7IX` (`#t7`) |
| Building | `INFRCampFire` | Campfire | Incidental | Scenery or a prop: nobody's | `#t14` Huanui Basin, `#t25` Tsimpo Heights, `#t33` Atreides Jump Point and 2 more | `ATP1M1FR` (`#t1`), `ATP2M1FR` (`#t1`), `ATP2M7FR` (`#t7`) and 9 more |
| Building | `INFRTent` | Stilltent | Incidental | Scenery or a prop: nobody's | `#t33` Atreides Jump Point, `#u2` Or Start, `#u3` Hk Start | `ATP1D6FR` (`#t6`), `ATP1M1FR` (`#t1`), `ATP2M1FR` (`#t1`) and 10 more |
| Building | `INFRTent2` | Stilltent | Incidental | Scenery or a prop: nobody's | `#u2` Or Start, `#u3` Hk Start | `ATP1D6FR` (`#t6`), `ATP1M1FR` (`#t1`), `ATP2M1FR` (`#t1`) and 10 more |
| Building | `INGUCyclopseHouse` | — | Incidental | Scenery or a prop: nobody's | — | — |
| Building | `INGUJackelHouse` | Guild Building | Incidental | Scenery or a prop: nobody's | — | `ATENDMission`, `HKENDMission`, `ORENDMission` |
| Building | `INIMShed` | Sardaukar Building | Incidental | Scenery or a prop: nobody's | — | `ATJump_reb`, `ATJump_reb2`, `ATP1M3SA` (`#t3`) and 8 more |
| Building | `INIMShed2` | Sardaukar Building | Incidental | Scenery or a prop: nobody's | — | `ATJump_reb`, `ATJump_reb2`, `ATP1M3SA` (`#t3`) and 8 more |
| Building | `INTLWindtrap` | Windtrap | Incidental | Scenery or a prop: nobody's | — | `ATENDMission`, `ATP2M3SA` (`#t3`), `ATP3M8TL` (`#t8`) and 10 more |
| Building | `IXRefinery` | Ixian Refinery | Ix | A sub-house's; an ally gets only its main building. It names the construction yards as its `PrimaryBuilding` all the same | — | `ATP2M19IX` (`#t19`), `ORP2M14IX` (`#t14`) |
| Building | `IXWindtrap` | Windtrap | Ix | A sub-house's; an ally gets only its main building. It names the construction yards as its `PrimaryBuilding` all the same | — | `ATP2M19IX` (`#t19`), `ATP2M4IX` (`#t4`), `ORP1M16GN` (`#t16`) and 3 more |
| Building | `IXWall` | Wall | Ix | A sub-house's; an ally gets only its main building. It names the construction yards as its `PrimaryBuilding` all the same | `#t24` Sihaya Ridge | — |
| Building | `INBarrel1` | Barrel | Incidental | Scenery or a prop: nobody's | `#t11` Qanat Pass, `#t12` Harg Plateau, `#t13` Horseshoe Temple and 11 more | `ATP1D7FR` (`#t7`), `ATP1M6FR` (`#t6`), `ATStart` and 3 more |
| Building | `INBarrel2` | Barrel | Incidental | Scenery or a prop: nobody's | `#t1` Harkonnen Jump Point, `#t10` Tsimpo Rise, `#t11` Qanat Pass and 20 more | `ATP1D7FR` (`#t7`), `ATP1M6FR` (`#t6`), `ATStart` and 3 more |
| Building | `INCrash` | Crash Wreckage | Incidental | Scenery or a prop: nobody's | `#t33` Atreides Jump Point | `ATP1D19GN` (`#t19`), `ATP1M9GN` (`#t9`), `HKP1D18GN` (`#t18`) and 1 more |
| Building | `TLINGreenhouse` | Tleilaxu Container | Incidental | Scenery or a prop: nobody's | — | `ATP3M8TL` (`#t8`), `ATp3M10FR` (`#t10`), `HKP3M10FR` (`#t10`) |
| Building | `IMMonument` | Sardaukar Monument | Incidental | Scenery or a prop: nobody's | — | `HKP1M5SA` (`#t5`), `ORP1M6SA` (`#t6`) |
| Building | `SMStarport` | Smuggler Starport | Incidental | Scenery or a prop: nobody's | `#t25` Tsimpo Heights, `#t29` Hajj Plateau, `#t32` Bled El-Hajra and 1 more | `ORP2M5SM` (`#t5`) |
| Building | `BirdBuilding` | — | Incidental | Scenery or a prop: nobody's | `#t10` Tsimpo Rise, `#t12` Harg Plateau, `#t2` Shield Wall and 5 more | — |
| Building | `TLTurret` | Tleilaxu Living Turret | Tleilaxu | A sub-house's; an ally gets only its main building | — | `ATENDMission`, `ATP2M3SA` (`#t3`), `ATp3M10FR` (`#t10`) and 8 more |
| Building | `Seaguls` | — | Incidental | Scenery or a prop: nobody's | `#a1` Caladan Capital | — |
| Building | `Whale` | — | Incidental | Scenery or a prop: nobody's | — | — |
| Building | `PenguinRock` | — | Incidental | Scenery or a prop: nobody's | — | — |
| Building | `Ship` | — | Incidental | Scenery or a prop: nobody's | — | — |
| Building | `GPINSpotlight` | Spot Light | Incidental | Scenery or a prop: nobody's | `#t1` Harkonnen Jump Point, `#u1` At Start, `#u2` Or Start and 1 more | — |
| Building | `INBuggyWreck` | Wrecked Sand Buggy | Incidental | Scenery or a prop: nobody's | `#t1` Harkonnen Jump Point, `#t10` Tsimpo Rise, `#t11` Qanat Pass and 32 more | — |
| Building | `INHarvesterWreck` | Wrecked Harvester | Incidental | Scenery or a prop: nobody's | `#t10` Tsimpo Rise, `#t11` Qanat Pass, `#t12` Harg Plateau and 28 more | — |
| Building | `INMedicalWreck` | Wrecked Medical Vehicle | Incidental | Scenery or a prop: nobody's | `#t1` Harkonnen Jump Point, `#t10` Tsimpo Rise, `#t11` Qanat Pass and 27 more | — |
| Building | `INSandCrawlerWreck` | Wrecked Sandcrawler | Incidental | Scenery or a prop: nobody's | `#t1` Harkonnen Jump Point, `#t10` Tsimpo Rise, `#t11` Qanat Pass and 28 more | — |
| Building | `GUMegaCannon` | Guild Mega Cannon | Guild | A sub-house's; an ally gets only its main building | `#t30` Rock Valley | `ATENDMission`, `HKENDMission`, `ORENDMission` |
| Building | `IXMegaCannon` | Ixian Mega Cannon | Ix | A sub-house's; an ally gets only its main building | `#t24` Sihaya Ridge | — |
| Building | `AKINSilo` | Civilian Building | Incidental | Scenery or a prop: nobody's | — | — |
| Building | `AKINDrKynes` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t14` Huanui Basin, `#t18` Hajra Plains, `#t20` Plaster Basin and 10 more | — |
| Building | `AKINNoddingDonkey` | Civilian Building | Incidental | Scenery or a prop: nobody's | `#t1` Harkonnen Jump Point, `#t10` Tsimpo Rise, `#t11` Qanat Pass and 7 more | — |
| Building | `IXTransport` | — | Incidental | Scenery or a prop: nobody's | `#t18` Hajra Plains, `#t19` The Green Place, `#t23` 3 Sisters Pass and 8 more | — |
| Building | `TLTransport` | — | Incidental | Scenery or a prop: nobody's | `#t18` Hajra Plains, `#t19` The Green Place, `#t2` Shield Wall and 9 more | — |
| Building | `HKLaWindtrap` | — | Harkonnen | Commented out. Built with our `--large-windtraps` | — | — |
| Building | `ATLaWindtrap` | — | Atreides | Commented out. Built with our `--large-windtraps` | — | — |
| Building | `ORLaWindtrap` | — | Ordos | Commented out. Built with our `--large-windtraps` | — | — |
| Building | `HKSmelter` | — | Harkonnen | Commented out. Built with our `--smelters`; it only stands and uses power | — | — |
| Building | `ATSmelter` | — | Atreides | Commented out. Built with our `--smelters`; it only stands and uses power | — | — |
| Building | `ORSmelter` | — | Ordos | Commented out. Built with our `--smelters`; it only stands and uses power | — | — |
| Building | `TLDoom` | — | Tleilaxu | Commented out; it has no section at all | — | — |
| Infantry | `IMGeneral` | Sardaukar General | Imperial | A story character | — | `ATP1M18SA` (`#t18`), `HKP1M17SA` (`#t17`), `HKP1M6SA` (`#t6`) and 6 more |
| Infantry | `ATGeneral` | Atreides General | Atreides | A story character | `#a1` Caladan Capital | `ATP1M9GN` (`#t9`), `Atreides Heighliner Mission` |
| Infantry | `HKGeneral` | Harkonnen General | Harkonnen | A story character | — | `ATP1D7FR` (`#t7`) |
| Infantry | `ORGeneral` | Ordos General | Ordos | A story character | — | — |
| Infantry | `IXScientist` | Ixian Scientist | Ix | A story character | — | `ATP2M19IX` (`#t19`), `ATP2M4IX` (`#t4`), `HKP2M16IX` (`#t16`) and 6 more |
| Infantry | `TLScientist` | Tleilaxu Scientist | Tleilaxu | A story character | — | `ATP2D16TL` (`#t16`), `ATP2M13IX` (`#t13`), `ATP3M5TL` (`#t5`) and 4 more |
| Infantry | `IXSlave` | IX Suboid | Ix | No `PrimaryBuilding` | — | `ATP2D4IX` (`#t4`), `ATP2M4IX` (`#t4`), `ORP2D7IX` (`#t7`) and 2 more |
| Infantry | `CubScout` | — | Incidental | Scenery that moves | — | — |
| Infantry | `ATMilitia` | Militia | Atreides | No `PrimaryBuilding` | `#h3` Heighliner Mission | `DAT Save The Duke` |
| Infantry | `StoryFRFremen` | Fremen Warrior | Fremen | The missions' own Fremen; the buildable one is `FRFremen` | — | `ATENDMission`, `ATP1D16GN` (`#t16`), `ATP1D1FR` (`#t1`) and 39 more |
| Infantry | `StoryFRADVFremen` | Fremen Fedaykin | Fremen | The missions' own Fedaykin; the buildable one is `FRADVFremen` | — | `ATP1D1FR` (`#t1`), `ATP1D6FR` (`#t6`), `ATP1D9GN` (`#t9`) and 23 more |
| Infantry | `INFemaleCiv` | Female Civilian | Incidental | A civilian | — | `ATP1M1FR` (`#t1`), `ATP1M6FR` (`#t6`), `ATP2M16TL` (`#t16`) and 23 more |
| Infantry | `INMaleCiv` | Male Civilian | Incidental | A civilian | — | `ATP1D7FR` (`#t7`), `ATP1M11OR` (`#t11`), `ATP1M6FR` (`#t6`) and 19 more |
| Infantry | `GUAdvisor` | Spacing Guild Operative | Ix | A story character; the rules give it to Ix, not the Guild | — | — |
| Infantry | `DukeAchillus` | Duke Achillus Atreides | Atreides | A story character | — | `DAT Save The Duke` |
| Infantry | `Scout` | — | — | Commented out, marked "all houses"; each house has its own; it has no section at all | — | — |
| Infantry | `Thumper` | — | — | Commented out, marked "all houses"; it has no section at all | — | — |
| Vehicle | `HKDeathHand` | Harkonnen Death Hand | Harkonnen | The palace's superweapon: fired, not built | — | — |
| Vehicle | `ATHawkWeapon` | Atreides Hawk Strike | Atreides | The palace's superweapon: fired, not built | — | — |
| Vehicle | `ORBeamWeapon` | Ordos Chaos Lightning | Ordos | The palace's superweapon: fired, not built | — | — |
| Vehicle | `IMDropShip` | Dropship | Imperial | No `PrimaryBuilding` | — | — |
| Vehicle | `WormRider` | Fremen Worm Rider | Fremen | No `PrimaryBuilding` and no `TechLevel` | — | — |
| Vehicle | `INYak` | Yak | Incidental | Scenery that moves | `#u3` Hk Start | `ATP1M1FR` (`#t1`), `ATP2M16TL` (`#t16`), `ATP2M1FR` (`#t1`) and 7 more |
| Vehicle | `INYakHauder` | — | Incidental | Scenery that moves | `#u3` Hk Start | `HKP1M7HK` (`#t7`), `ORP1M5FR` (`#t5`) |
| Vehicle | `INYakRider` | Yak Rider | Incidental | Scenery that moves | — | `HKP1M7HK` (`#t7`), `ORP1M1FR` (`#t1`), `ORP1M5FR` (`#t5`) |
| Vehicle | `INSandCrawler` | Sand Crawler | Incidental | Scenery that moves | — | `ATP2M11SM` (`#t11`), `ATP2M16TL` (`#t16`), `ATP3D1FR` (`#t1`) and 10 more |
| Vehicle | `INBuggy` | Sand Buggy | Incidental | Scenery that moves | — | `ATP2M11SM` (`#t11`), `ATP2M16TL` (`#t16`), `ATP3D1FR` (`#t1`) and 13 more |
| Vehicle | `INMedicalVehicle` | Medical Vehicle | Incidental | Scenery that moves | — | `ATP1M12GN` (`#t12`), `HKP1M11GN` (`#t11`), `ORP1M9GN` (`#t9`) |
| Vehicle | `INTLTransport` | Tleilaxu Transport | Incidental | Scenery that moves | — | `ATP2M4IX` (`#t4`), `ATP3D1FR` (`#t1`), `ATP3M5TL` (`#t5`) and 3 more |
| Vehicle | `INIXTransport` | Ixian Transport | Incidental | Scenery that moves | — | `ATP2D13IX` (`#t13`), `HKP2D14IX` (`#t14`), `HKP2D16IX` (`#t16`) and 6 more |
| Vehicle | `INTLWalker` | Tleilaxu Walker | Incidental | Scenery that moves | — | `ATP2M4IX` (`#t4`), `ATP3M5TL` (`#t5`), `ORP3M6SA` (`#t6`) and 1 more |
| Vehicle | `INFRBiker` | Fremen Biker | Incidental | Scenery that moves | — | `ATP1M3SA` (`#t3`), `HKP1M6SA` (`#t6`), `HKP2M16IX` (`#t16`) and 4 more |
| Vehicle | `GUWormCatcher` | — | Incidental | Scenery that moves | — | — |
| Vehicle | `SMQuad` | Smuggler Quad | Incidental | Scenery that moves | — | `ATENDMission`, `ATP1D16GN` (`#t16`), `ATP2D11SM` (`#t11`) and 12 more |
| Vehicle | `FakeHarvester` | — | — | No `PrimaryBuilding` | — | `ATP2D11SM` (`#t11`), `ATP2M11SM` (`#t11`), `HKP2D12SM` (`#t12`) and 1 more |
| Vehicle | `SmallWorm` | — | Incidental | A sandworm | — | — |
| Vehicle | `SurfaceWorm` | — | Incidental | A sandworm | — | — |
| Vehicle | `Frigate` | Frigate | Imperial | Brings what the starport orders | — | — |
| Vehicle | `BigWorm` | — | Incidental | A sandworm | — | — |
| Vehicle | `StuntATADVCarryall` | Atreides Advanced Carryall | Atreides | A mission's carryall; the buildable one is `ATADVCarryall` | — | `DAT Save The Duke` |
| Vehicle | `StormUnit` | Dust Storm | Incidental | The sandstorm | — | — |
| Vehicle | `StuntFrigate` | Frigate | Imperial | A mission's frigate | — | `ATP2M11SM` (`#t11`) |
| Vehicle | `TLINFlyer` | Tleilaxu Flyer | Tleilaxu | No `PrimaryBuilding` | — | — |
| Vehicle | `GUNIAP` | Guild NIAP Flyer | Guild | No `PrimaryBuilding` | `#e1` End Mission Emperor Worm | — |
| Vehicle | `IMAPC` | Imperial Sardaukar APC | Imperial | No `PrimaryBuilding` | — | — |
| Vehicle | `IMTANK` | Imperial Sardaukar Tank | Imperial | Its `PrimaryBuilding = HKFactory` is commented out | — | — |
| Vehicle | `GUScavenger` | Guild Flyer | Guild | Its `PrimaryBuilding = HKHanger` is commented out | — | — |
| Vehicle | `Scavenger` | — | — | Commented out, marked "all houses"; it has no section at all | — | — |
