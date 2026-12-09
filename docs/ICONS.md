# Icons

The unit, building and research icons come from StarCraft: Remastered's command icons
(`cmdicons.<n>-*.png`, 128 × 128, grey renders on a transparent background).
`scripts\make-icons.ps1` scales them to 64 px, lays them out in `assets/icons/atlas.bin` (grey and alpha
planes, deflate-compressed) and writes `app/src/ui/icon_map.rs`.

## Icons the set lacks

| Item | What is used | Why |
| --- | --- | --- |
| Lurker (unit 103) | `assets/icons/extra/cmdicons.103-lurker.png`, made for Build Order Studio | The command icons have no Lurker. Until December 2026 Build Order Studio showed Lurker Aspect's research icon instead, which is not a lurker |
| Firebat (32) | Gui Montag's icon | Same model; the hero's icon is the one in the set |
| Reaver (83) | Warbringer's icon | Same model; the hero's icon is the one in the set |
| Tank Siege Mode (tech 5) | The Siege Tank's icon | The research has no icon of its own in the set |

### How the Lurker icon was made

1. Source: the StarCraft: Remastered Lurker wireframe (`SCRZ_Lurker_Wireframe.png`, 256 × 256, transparent
   background) from the [StarCraft Wiki](https://starcraft.fandom.com/wiki/Lurker_(StarCraft)). It is
   Blizzard's own art, like the rest of the icons.
2. `scripts/match-icon.py` keeps its brightness (the wireframe is tinted green, yellow and red), crops it to
   the unit, fits it in 128 × 128 and matches its tones to the Zerg unit icons (Zergling to Scourge), so it
   looks like the icons around it.
3. `scripts\make-icons.ps1` reads `assets/icons/extra` after the source folder, so the file takes the place
   of the missing icon.

To replace another icon the same way, put a `cmdicons.<unit id>-<name>.png` file in `assets/icons/extra` and
run `scripts\make-icons.ps1` again.

## Unit and building sprites

Unit and building cards show the game's HD sprite in the player's colour. `assets/sprites/sprites.bin` holds
one frame of each (south-east for units, the first for buildings), scaled to fit 96 px: its colours and the
team colour mask, about 1 MB. The colour is applied when it is drawn, as the game does: where the mask is
set, the sprite is multiplied by the player's colour.

It is built from a StarCraft: Remastered installation with:

    cargo run --release -p sc-data --example sprite_png -- build assets/sprites/sprites.bin 96

All 91 units and buildings have a sprite. The Command Center, Lurker and Dark Templar have no image file of
their own: `sd/mainsd.anim` names the image they reuse, and the builder follows it. The Archon and Dark Archon
have no team colour layer, so they are drawn as they are.

Research and upgrades keep their command icon, drawn in the console's yellow and a little smaller, as the game
shows them. An upgrade's level is always shown on its badge.

Player colours are the game's 16, read from `game/tminimap.pcx` (the same as the first shade of each player
in `game/tunit.pcx`).
