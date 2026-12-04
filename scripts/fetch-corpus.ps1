# Downloads the public test replays into tests/corpus/ from their original
# repositories, pinned to a fixed commit, and checks each file's SHA-256.
# Files already present with the right checksum are skipped.
#
# Two replays of the corpus belong to the project's author and are not
# published; the tests that use them skip themselves when they are missing.
#
# Usage: scripts\fetch-corpus.ps1 [-Force]

param(
    [switch]$Force
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$root = Split-Path $PSScriptRoot -Parent
$corpus = Join-Path $root 'tests\corpus'
New-Item -ItemType Directory -Force $corpus | Out-Null

# Source = <owner>/<repository>@<commit>. See docs/CORPUS.md for what each replay covers.
$replays = @(
    @{ Name = 'invalid_no_chk_truncated'; Source = 'ShieldBattery/jssuh@99adb1fe67d249b1a62c52050e4ad87249c0cd52'; Path = 'test/no-chk.rep'; Sha256 = 'ece673a17189a0a2679ee098ce9bfba57c75bbedaba7cf1cee61f6103610237d' }
    @{ Name = 'legacy_1v1_pvp_bwapi_heartbreak'; Source = 'lmnst/starcraft-replays@7bfa99fac022f77023576fa8cf1674573a0848a3'; Path = 'site/replays/01-win-heartbreak.rep'; Sha256 = 'a8a1eb173dbac48a2d775e4cf3b67673e98c0ff4a897c413701022d85989bf8b' }
    @{ Name = 'legacy_1v1_pvt_text_cp949'; Source = 'ShieldBattery/broodrep@f2846fc2ca6aa99f518f86eeb1a9a542a2f959a2'; Path = 'broodrep/testdata/legacy_cp949.rep'; Sha256 = 'd88f2e877c39dfdc7d48072502276ddf5f04fe27d49af328af7bdc1b6ff22c31' }
    @{ Name = 'legacy_1v1_pvz_long_python'; Source = 'broodwar-live/bw-engine@c1014fa068a927c3c9f09fc5cea7be157f9f5742'; Path = 'tests/fixtures/centauro_vs_djscan.rep'; Sha256 = '7a83196ad00d6cec90f993bbeb160ed44128fe5e61405d686a15ec32eeb6a764' }
    @{ Name = 'legacy_1v1_tvz_short_python'; Source = 'broodwar-live/bw-engine@c1014fa068a927c3c9f09fc5cea7be157f9f5742'; Path = 'tests/fixtures/franky_vs_djscan.rep'; Sha256 = '72ffc670d25e71d6390361808aad079031e7d4a65e4d76373cdb3e22a6d3f270' }
    @{ Name = 'legacy_2v2_with_computers'; Source = 'ShieldBattery/jssuh@99adb1fe67d249b1a62c52050e4ad87249c0cd52'; Path = 'test/things.rep'; Sha256 = '602cfd832f20d2c5c6215085b7b3c80d54815c35abdc6a29205c47abd41c5ebe' }
    @{ Name = 'legacy_ums_1v1_hunters_short'; Source = 'ShieldBattery/jssuh@99adb1fe67d249b1a62c52050e4ad87249c0cd52'; Path = 'test/bug1.rep'; Sha256 = '7b7e1520a331c5a80cc3f11d83f225e763cb4b164cf0de68d9881de75618ed7a' }
    @{ Name = 'legacy_ums_2v2_text_cp1252'; Source = 'ShieldBattery/broodrep@f2846fc2ca6aa99f518f86eeb1a9a542a2f959a2'; Path = 'broodrep/testdata/legacy_cp1252.rep'; Sha256 = 'b5955ba924601c597cb6c6176c4cff503cb4a83d8072a9289d1e909aee8f566d' }
    @{ Name = 'legacy_ums_2v2_text_utf8'; Source = 'ShieldBattery/broodrep@f2846fc2ca6aa99f518f86eeb1a9a542a2f959a2'; Path = 'broodrep/testdata/legacy_utf8.rep'; Sha256 = 'd60928b0c44cddbfe675457d02a25395cf604811589ed15a59e75628a2ed82fa' }
    @{ Name = 'legacy_ums_inactive_slots'; Source = 'ShieldBattery/broodrep@f2846fc2ca6aa99f518f86eeb1a9a542a2f959a2'; Path = 'broodrep/testdata/legacy_ums_inactive.rep'; Sha256 = '3cca8c5b4ec8c7fb98a907d0cb1aae90ccca0a53b547a56a391b58596f48ac6e' }
    @{ Name = 'legacy_vs_computer_no_commands'; Source = 'ShieldBattery/jssuh@99adb1fe67d249b1a62c52050e4ad87249c0cd52'; Path = 'test/empty.rep'; Sha256 = 'b243f0e8e850b48e2e70de9ea409f7f1e306e538f242f19c670f77029060efb0' }
    @{ Name = 'legacy_vs_computer_raw_commands_chunk'; Source = 'ShieldBattery/broodrep@f2846fc2ca6aa99f518f86eeb1a9a542a2f959a2'; Path = 'broodrep/testdata/legacy_raw_commands.rep'; Sha256 = '201a0cee28575fe105c180e6a203a53d2791e4548cc4b4e6b680911530cc4596' }
    @{ Name = 'scr118_ffa_vs_computer'; Source = 'ShieldBattery/jssuh@99adb1fe67d249b1a62c52050e4ad87249c0cd52'; Path = 'test/scr_old.rep'; Sha256 = 'fcddd695e8ae8f8961d3c28a03bd8d2b2d5d75ef6678df64613eb2926f670f43' }
    @{ Name = 'scr121_1v1_pvt_litmus'; Source = 'Gooseheaded/headless-bwsim@d8a1015464afbab9fc1d3d7426fc7e8952ce5e85'; Path = 'test/fixtures/scr-native-tvp.rep'; Sha256 = '1b58458bb761087de0e7194aeb7c187c4fb822a0f26451bf9500875ea1cb52c0' }
    @{ Name = 'scr121_1v1_pvt_melee_litmus'; Source = 'Gooseheaded/headless-bwsim@d8a1015464afbab9fc1d3d7426fc7e8952ce5e85'; Path = 'test/fixtures/scr-offset-pvt.rep'; Sha256 = '779481fbd1d08e659c672b929d9173326f52c27d4a498f034eeea3cd0d19af30' }
    @{ Name = 'scr121_1v1_pvz_polypoid'; Source = 'Gooseheaded/headless-bwsim@d8a1015464afbab9fc1d3d7426fc7e8952ce5e85'; Path = 'test/fixtures/scr-native-zvp.rep'; Sha256 = '4062ec495b0a446e23c07e130ecb92a98aed53b6659b841624c50fa3291fba7c' }
    @{ Name = 'scr121_1v1_pvz_transistor'; Source = 'broodwar-live/bw-engine@c1014fa068a927c3c9f09fc5cea7be157f9f5742'; Path = 'tests/fixtures/larva_vs_mini.rep'; Sha256 = 'a5fd697cbbde3aef46ef4d302ec2ea4f4b3bf425665bbbaf9f0748c38c4ebab1' }
    @{ Name = 'scr121_1v1_tvp_mapname_32_chars'; Source = 'ShieldBattery/broodrep@f2846fc2ca6aa99f518f86eeb1a9a542a2f959a2'; Path = 'broodrep/testdata/scr_mapname32.rep'; Sha256 = '2c7da03e4fd578531fbf19b0e275d1f05ee3934a9cbf65abae6bd9ecdb2776b7' }
    @{ Name = 'scr121_1v1_tvz_ums_same_team_attitude'; Source = 'Gooseheaded/headless-bwsim@d8a1015464afbab9fc1d3d7426fc7e8952ce5e85'; Path = 'test/fixtures/scr-offset-tvz.rep'; Sha256 = '26fc5135c69878ff97a8fe02b1e48c529e051c0b3c1a03f4a98f606da815dd2f' }
    @{ Name = 'scr121_1v1_zvt_long_knockout'; Source = 'Gooseheaded/headless-bwsim@d8a1015464afbab9fc1d3d7426fc7e8952ce5e85'; Path = 'LastReplay.rep'; Sha256 = '44b77091c689e59a4657215aff6bd281d6329dca73e4b6e1c7e9670117461ec6' }
    @{ Name = 'scr121_1v1_zvt_trailing_bytes'; Source = 'icza/screp@83667e28760781b6fec3e38d9dcc071b24584359'; Path = 'repparser/testdata/shieldbattery_raw_trailing_0x78.rep'; Sha256 = 'dbaab7f409f933e4d6acb2f0df17db04b93507639b95f2aa6c67667e6a0765ac' }
    @{ Name = 'scr121_1v1_zvt_ums_same_team_polestar'; Source = 'Gooseheaded/headless-bwsim@d8a1015464afbab9fc1d3d7426fc7e8952ce5e85'; Path = 'test/fixtures/scr-offset-zvt.rep'; Sha256 = '736baf22bc380a5ec996a2e73f2710289ea3927242181bc24aa179ea17034070' }
    @{ Name = 'scr121_2v2_shieldbattery_data'; Source = 'ShieldBattery/broodrep@f2846fc2ca6aa99f518f86eeb1a9a542a2f959a2'; Path = 'broodrep/testdata/sb_data.rep'; Sha256 = 'acd1f770b2d2ec85d9e6195e55799c4fc1d3305765002b83927f02ba27e36d63' }
    @{ Name = 'scr121_3v3_very_long_hunters'; Source = 'ShieldBattery/broodrep@f2846fc2ca6aa99f518f86eeb1a9a542a2f959a2'; Path = 'broodrep/testdata/long_hunters.rep'; Sha256 = '5c36d7043a36975ede0691fd20ca4905a4bc4bcf69e76dbcac2abb9d5368515a' }
    @{ Name = 'scr121_6p_ums_chinese_names'; Source = 'ShieldBattery/broodrep@f2846fc2ca6aa99f518f86eeb1a9a542a2f959a2'; Path = 'broodrep/testdata/chinese_player_names.rep'; Sha256 = '88e36b551e061189f74e90f46693d86ad14e4b666329a3fc890c7b26fe0e17f6' }
    @{ Name = 'scr121_vs_computer_korean_map_name'; Source = 'ShieldBattery/jssuh@99adb1fe67d249b1a62c52050e4ad87249c0cd52'; Path = 'test/scr_replay.rep'; Sha256 = '0eefb50c4da5a74a3a34336823106c91265fbb767dbf43dbce75f09b7c800708' }
    @{ Name = 'scr121_vs_computer_no_commands'; Source = 'ShieldBattery/broodrep@f2846fc2ca6aa99f518f86eeb1a9a542a2f959a2'; Path = 'broodrep/testdata/scr_empty_commands.rep'; Sha256 = 'd0063495451e620e956e38096ffc64333a0d3bf4710a4b552b6c176e441a3a25' }
    @{ Name = 'scr121_vs_computer_random_race'; Source = 'ShieldBattery/broodrep@f2846fc2ca6aa99f518f86eeb1a9a542a2f959a2'; Path = 'broodrep/testdata/sb_random_picks.rep'; Sha256 = '23fccb0dbdd01774c3d0c7b9de9ddf02788d90b52d46741b2142736d9a4320de' }
    @{ Name = 'scr121_vs_computer_shieldbattery_game_id'; Source = 'ShieldBattery/broodrep@f2846fc2ca6aa99f518f86eeb1a9a542a2f959a2'; Path = 'broodrep/testdata/sb_game_id.rep'; Sha256 = '7263c91729dc0cf9f101fbbea876ff03eda5cee0559f3f0be976057f20277867' }
)

function Get-Sha256([string]$file) { (Get-FileHash $file -Algorithm SHA256).Hash.ToLowerInvariant() }

$downloaded = 0; $skipped = 0; $failed = 0
foreach ($r in $replays) {
    $target = Join-Path $corpus "$($r.Name).rep"
    if (-not $Force -and (Test-Path $target) -and (Get-Sha256 $target) -eq $r.Sha256) { $skipped++; continue }
    $repo, $commit = $r.Source -split '@'
    # github.com/<repo>/raw/... also resolves files stored with Git LFS.
    $url = "https://github.com/$repo/raw/$commit/$($r.Path)"
    try {
        Invoke-WebRequest -Uri $url -OutFile $target -UseBasicParsing
        if ((Get-Sha256 $target) -ne $r.Sha256) {
            Remove-Item $target
            throw 'checksum mismatch'
        }
        Write-Host "OK    $($r.Name)"
        $downloaded++
    } catch {
        Write-Warning "$($r.Name): $($_.Exception.Message) ($url)"
        $failed++
    }
}
Write-Host "Downloaded: $downloaded  Already present: $skipped  Failed: $failed"
if ($failed -gt 0) { exit 1 }
