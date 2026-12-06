# Glossary

Terms used across the engine specification. Definitions describe the game; exact numbers live in the
documents that specify them.

## Time

| Term | Meaning |
| --- | --- |
| **Frame** | One step of the game's simulation. Everything the game does happens in whole frames. |
| **Game speed** | How long a frame lasts in real time. At *Fastest*, the speed of competitive games, a frame lasts 42 ms; Build Order Studio shows game time at that speed. |
| **Phase** | One part of the work done in a frame, in a fixed order (commands, orders, movement…). Specified in `model/`. |

## Space

| Term | Meaning |
| --- | --- |
| **Pixel** | The unit of positions and distances in the game. |
| **MiniTile** | An 8 × 8 pixel square of terrain, the smallest piece with its own flags (walkable, height…). |
| **MegaTile** | A 32 × 32 pixel square of terrain made of 4 × 4 MiniTiles. A map's size is given in MegaTiles, usually just called *tiles*. |
| **Tile group** | A set of MegaTiles that share settings (buildable, creep…), defined by the tileset. |
| **Tileset** | The terrain theme of a map (Badlands, Space Platform, Installation, Ash World, Jungle World, Desert, Ice, Twilight) and the files that define its tiles. |
| **Map (CHK)** | The scenario: size, tileset, terrain, starting units and locations, resources, triggers. Stored in a section-based format called CHK. |

## Data

| Term | Meaning |
| --- | --- |
| **DAT file** | A table of game settings (`units.dat`, `weapons.dat`…), stored as one array per setting. |
| **TBL file** | A table of strings (`stat_txt.tbl` holds the names of units, buttons and their hotkeys). |
| **Archive** | The container of the game's files: MPQ in classic StarCraft, CASC in StarCraft: Remastered. |
| **Installation** | The user's copy of the game, where the simulator reads the data files. |
| **Generated table** | A numeric table produced from the game's data by a script and compiled into Build Order Studio. |

## Entities

| Term | Meaning |
| --- | --- |
| **Unit** | Any game object a player can own or interact with: workers, army, buildings, resources, larvae. Defined in `units.dat`. |
| **Flingy** | The movement settings of a moving object: top speed, acceleration, turn radius. Defined in `flingy.dat`. |
| **Sprite** | What is drawn for a unit or effect at a position, with its selection circle and health bar settings. Defined in `sprites.dat`. |
| **Image** | One graphic layer of a sprite, controlled by an animation script. Defined in `images.dat`. |
| **Animation script (iscript)** | The script attached to an image that decides its frames, timing, sounds and the moments when an attack hits or a worker finishes gathering. Stored in `iscript.bin`. |
| **Order** | What a unit is doing (move, gather, build, train, attack…), with its own flags. Defined in `orders.dat`. |
| **Weapon** | Damage, range, cooldown and targeting of an attack. Defined in `weapons.dat`. |
| **Technology** | A research that unlocks an ability (Stim Packs, Burrow…). Defined in `techdata.dat`. |
| **Upgrade** | A research with levels that improves stats (weapons, armor, speed…). Defined in `upgrades.dat`. |

## Players and economy

| Term | Meaning |
| --- | --- |
| **Player slot** | One of the 12 positions of a game; 8 can hold players. |
| **Supply** | The population a player uses and the maximum their supply buildings provide. Build Order Studio counts it in half units, because a Zergling uses half a supply. |
| **Resources** | Minerals and vespene gas. |
| **Mineral field** | A unit holding minerals that workers gather. |
| **Vespene geyser** | A unit holding gas; a refinery building on it lets workers gather. |
| **Town hall** | Command Center, Nexus, Hatchery, Lair or Hive: where workers return resources. |
| **Production queue** | The orders a building has accepted and not finished, specified in `mechanics/`. |

## Simulation

| Term | Meaning |
| --- | --- |
| **Command** | An action a player gave, as recorded in the replay (select, train, build, right click…). |
| **Deterministic** | Given the same map and commands, every run produces exactly the same game. |
| **Trace** | A record of the simulated state, frame by frame, used to check the simulator. |
| **Requirement** | A numbered, testable statement of the specification (see [requirements.md](requirements.md)). |
