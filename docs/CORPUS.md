# Test corpus

The test replays live in `tests/corpus/` and the reference output of [screp](https://github.com/icza/screp)
that the tests compare against lives in `tests/reference/`. Neither folder is part of the repository:
the replays are downloaded from their original sources and the reference is generated locally. Tests
that need them skip themselves when they are missing.

The corpus covers every replay format the reader supports, plus edge cases: unusual text encodings, long
games, UMS maps, missing commands and damaged files.

## Getting the corpus

```powershell
scripts\fetch-corpus.ps1      # downloads the public replays and checks their SHA-256
scripts\make-reference.ps1    # needs screp on the PATH: https://github.com/icza/screp
cargo test --workspace
```

`fetch-corpus.ps1` downloads each replay from the repository listed below, pinned to a fixed commit,
and verifies its checksum, so everyone tests against the same bytes. Two replays belong to the author
of this project and are not published; the tests that use them are skipped without them.

## Naming convention

`<family>_<mode>_<case>.rep`

| Family | Meaning |
| --- | --- |
| `legacy` | StarCraft / Brood War up to 1.16.x: `reRS` with PKWARE DCL |
| `scr118` | Remastered 1.18–1.20: `reRS` with zlib |
| `scr121` | Remastered 1.21+: `seRS` with zlib and extensions |
| `invalid` | Damaged or incomplete file: the reader must return an error without hanging |

In the mode, the race matchup (`pvz`, `tvt`…) follows the player order in the header.

## Replays and their sources

Every replay comes, unmodified, from a public repository, except two that belong to the author of this
project. Only the file name changes, to follow the convention above.

| File | Case covered | Source |
| --- | --- | --- |
| `invalid_no_chk_truncated` | 470-byte file with no map; screp fails too | [jssuh][jssuh] `test/no-chk.rep` |
| `legacy_1v1_pvp_bwapi_heartbreak` | Classic 1v1, PvP mirror between BWAPI bots | [lmnst/starcraft-replays][lmnst] `site/replays/01-win-heartbreak.rep` |
| `legacy_1v1_pvt_text_cp949` | Classic 1v1, Korean map name (CP949) | [broodrep][broodrep] `legacy_cp949.rep` |
| `legacy_1v1_pvz_long_python` | Classic human 1v1, long (53,228 frames), "One on One" game type | [bw-engine][bw-engine] `centauro_vs_djscan.rep` |
| `legacy_1v1_tvz_short_python` | Classic human 1v1, short | [bw-engine][bw-engine] `franky_vs_djscan.rep` |
| `legacy_2v2_with_computers` | Two humans against two computers | [jssuh][jssuh] `test/things.rep` |
| `legacy_ums_1v1_hunters_short` | Two humans on a UMS map | [jssuh][jssuh] `test/bug1.rep` |
| `legacy_ums_2v2_text_cp1252` | Western text in CP1252 | [broodrep][broodrep] `legacy_cp1252.rep` |
| `legacy_ums_2v2_text_utf8` | The same map with UTF-8 text | [broodrep][broodrep] `legacy_utf8.rep` |
| `legacy_ums_inactive_slots` | Inactive slots with an assigned race | [broodrep][broodrep] `legacy_ums_inactive.rep` |
| `legacy_vs_computer_no_commands` | No commands (89 frames) | [jssuh][jssuh] `test/empty.rep` |
| `legacy_vs_computer_raw_commands_chunk` | Command section stored uncompressed | [broodrep][broodrep] `legacy_raw_commands.rep` |
| `scr118_ffa_vs_computer` | The only 1.18–1.20 sample | [jssuh][jssuh] `test/scr_old.rep` |
| `scr121_1v1_pvp_reference_krasnov` | **Main reference**: 3,777 commands, PvP mirror | The author (not published) |
| `scr121_1v1_pvt_litmus` | 1v1 PvT | [headless-bwsim][bwsim] `test/fixtures/scr-native-tvp.rep` |
| `scr121_1v1_pvt_melee_litmus` | 1v1 PvT, Melee game type | [headless-bwsim][bwsim] `test/fixtures/scr-offset-pvt.rep` |
| `scr121_1v1_pvz_polypoid` | 1v1 PvZ | [headless-bwsim][bwsim] `test/fixtures/scr-native-zvp.rep` |
| `scr121_1v1_pvz_transistor` | Long 1v1 PvZ (40,856 frames) | [bw-engine][bw-engine] `larva_vs_mini.rep` |
| `scr121_1v1_tvp_mapname_32_chars` | 32-character map name | [broodrep][broodrep] `scr_mapname32.rep` |
| `scr121_1v1_tvt_very_short` | 111-frame TvT mirror: an almost empty build order | The author (not published) |
| `scr121_1v1_tvz_ums_same_team_attitude` | 1v1 on a UMS map with both players on the same team | [headless-bwsim][bwsim] `test/fixtures/scr-offset-tvz.rep` |
| `scr121_1v1_zvt_long_knockout` | Long 1v1 ZvT (32,937 frames) | [headless-bwsim][bwsim] `LastReplay.rep` |
| `scr121_1v1_zvt_trailing_bytes` | Extra bytes at the end of the file | [screp][screp] `shieldbattery_raw_trailing_0x78.rep` |
| `scr121_1v1_zvt_ums_same_team_polestar` | Another UMS 1v1 with both players on the same team | [headless-bwsim][bwsim] `test/fixtures/scr-offset-zvt.rep` |
| `scr121_2v2_shieldbattery_data` | ShieldBattery `Sbat` extension | [broodrep][broodrep] `sb_data.rep` |
| `scr121_3v3_very_long_hunters` | Very long: 56,209 frames and 36,167 commands | [broodrep][broodrep] `long_hunters.rep` |
| `scr121_6p_ums_chinese_names` | Chinese player names (UTF-8) | [broodrep][broodrep] `chinese_player_names.rep` |
| `scr121_vs_computer_korean_map_name` | Korean map name | [jssuh][jssuh] `test/scr_replay.rep` |
| `scr121_vs_computer_no_commands` | No commands | [broodrep][broodrep] `scr_empty_commands.rep` |
| `scr121_vs_computer_random_race` | Random race | [broodrep][broodrep] `sb_random_picks.rep` |
| `scr121_vs_computer_shieldbattery_game_id` | ShieldBattery game ID | [broodrep][broodrep] `sb_game_id.rep` |

### Licenses of the source repositories

| Repository | License |
| --- | --- |
| [ShieldBattery/broodrep][broodrep] | Apache-2.0 |
| [icza/screp][screp] | Apache-2.0 |
| [ShieldBattery/jssuh][jssuh] | MIT |
| [broodwar-live/bw-engine][bw-engine] | MIT (test data; the `bw-engine` crate itself is excluded by its authors) |
| [lmnst/starcraft-replays][lmnst] | No license stated |
| [Gooseheaded/headless-bwsim][bwsim] | No license stated |

Build Order Studio does not redistribute these replays: the script downloads them from their authors'
repositories.

## Reference output

`scripts/make-reference.ps1` runs screp on every replay and writes, per replay:

| File | Content | Read by the tests |
| --- | --- | --- |
| `<name>.header.txt` | Header fields and players, one per line | Yes |
| `<name>.commands.txt` | Every command: frame, player, type and argument | Yes |
| `<name>.json` | screp's raw JSON output | No |

screp is only used to produce this reference. It is not part of the application.

## Cases not covered

| Case | Reason |
| --- | --- |
| Original StarCraft (no Brood War, engine 0) | No public sample was found. |
| Identified 1.08–1.15 versions | Recordings exist since 1.08, but the header does not store the exact version, and the sites that tagged it (bwreplays.com) are gone. |
| Before 1.08 | They do not exist: replays arrived with patch 1.08. |
| Human 1v1 on 1.18–1.20 | The only sample is a game against the computer. |
| 1v1 with observers | No sample. |
| Human 1v1 with a random race | The only case is against the computer. |
| ZvZ mirror | No sample. |
| `SGCM` extension (Sagi.gg camera) | No sample. It does not affect the build order. |

[broodrep]: https://github.com/ShieldBattery/broodrep
[jssuh]: https://github.com/ShieldBattery/jssuh
[bw-engine]: https://github.com/broodwar-live/bw-engine
[lmnst]: https://github.com/lmnst/starcraft-replays
[bwsim]: https://github.com/Gooseheaded/headless-bwsim
[screp]: https://github.com/icza/screp
