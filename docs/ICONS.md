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
