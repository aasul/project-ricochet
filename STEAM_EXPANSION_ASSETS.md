# Project Ricochet Steam expansion assets

Place the GLBs in the game’s `assets/` directory. The dimensions below are measured in meters from the exported rest mesh, along glTF X × Y × Z. World rigs are Y-up, face +Z, and mount at ground level. The Cryo Archon’s mesh spans Y = 0.61 to 4.00 m. The debris and scrap meshes are centered on their bounds. Mount all viewmodels at the eye origin using the existing gauntlet orientation correction.

Animation time is measured at 24 FPS. Each clip starts at frame 0 and ends at the listed frame. Read `extras.impactFrame` from the named glTF animation and divide by 24 to get the contact time in seconds. An em dash marks a clip without an impact cue.

## Viewmodels

All five share `view_root → shoulder_L → elbow_L → wrist_L` and the mirrored right arm. `grapple_hatch` is a child of `wrist_L`. The table lists their additional joints.

| GLB | X × Y × Z (m) | Joints |
| --- | ---: | --- |
| `char_bastion_shield.glb` | 0.963 × 0.325 × 0.640 | `shield_plate`, `buckler_wing_L`, `piston_R` |
| `char_vulcan_pilebunker.glb` | 0.742 × 0.343 × 0.696 | `stake_L`, `vent_L`, `stake_R`, `vent_R` |
| `mod_pilebunker_lances.glb` | 0.678 × 0.305 × 0.727 | `lance_L`, `lance_R` |
| `mod_gravity_palms.glb` | 0.828 × 0.332 × 0.609 | `emitter_L`, `ring_L`, `emitter_R`, `ring_R` |
| `mod_arc_knuckles.glb` | 0.787 × 0.292 × 0.660 | `coil_L`, `coil_R`, `arc_tip_L`, `arc_tip_R` |

## World props and hazards

| GLB | X × Y × Z (m) | Joints |
| --- | ---: | --- |
| `forge_terminal.glb` | 1.560 × 2.400 × 1.301 | `root`, `blueprint`, `hammer`, `hammer_stage` |
| `biome_portal.glb` | 4.030 × 4.825 × 1.650 | `root`, `core_iris`, `ring_inner`, `ring_outer` |
| `shrine_cursed_contract.glb` | 1.201 × 2.567 × 1.201 | `root`, `cage_lower`, `cage_upper`, `crystal` |
| `hazard_laser_pylon.glb` | 1.164 × 3.200 × 1.164 | `root`, `turret_head`, `emitter_L`, `emitter_R` |
| `hazard_crusher_piston.glb` | 3.140 × 4.000 × 1.250 | `root`, `piston_head`, `ram_stage_lower`, `ram_stage_upper`, `warning_lamp` |
| `hazard_gravity_well.glb` | 2.199 × 0.880 × 2.199 | `root`, `grav_ring`, `singularity_core` |
| `hazard_cryo_mine.glb` | 1.088 × 1.500 × 1.020 | `root`, `core_crystal` |
| `hazard_bounce_bumper.glb` | 1.517 × 2.112 × 1.517 | `root`, `bumper_ring`, `cap` |

## Enemies and bosses

| GLB | X × Y × Z (m) | Joints |
| --- | ---: | --- |
| `enemy_splitter.glb` | 1.636 × 1.700 × 1.251 | `root`, `chassis`, `core_inner`, `hip_front_L`, `hip_front_R`, `hip_rear_L`, `hip_rear_R`, `shell_L`, `shell_R`, `shin_front_L`, `shin_front_R`, `shin_rear_L`, `shin_rear_R` |
| `enemy_phaser.glb` | 1.897 × 1.850 × 0.990 | `root`, `hip_L`, `hip_R`, `torso`, `shin_L`, `shin_R`, `shoulder_L`, `shoulder_R`, `visor`, `wing_L`, `wing_R`, `blade_L`, `blade_R` |
| `boss_cryo_archon.glb` | 3.016 × 3.390 × 1.873 | `root`, `orbit`, `thorax`, `lance_1`, `lance_2`, `lance_3`, `lance_4`, `core_prism`, `crown`, `shoulder_L`, `shoulder_R`, `emitter_L`, `emitter_R` |
| `boss_apex_colossus.glb` | 4.084 × 5.200 × 2.489 | `root`, `hip_L`, `hip_R`, `torso`, `shin_L`, `shin_R`, `cage_L`, `cage_R`, `jaw_visor`, `mortar_rack_L`, `mortar_rack_R`, `reactor_core`, `shoulder_L`, `shoulder_R`, `arm_hammer_L`, `arm_claw_R` |

## Debris and currency

| GLB | X × Y × Z (m) | Joints |
| --- | ---: | --- |
| `debris_cryo_shard.glb` | 0.440 × 0.453 × 0.276 | — |
| `debris_reactor_coil.glb` | 0.494 × 0.185 × 0.497 | — |
| `pickup_scrap_cell.glb` | 0.425 × 0.284 × 0.425 | — |

## Viewmodel clip tables

Each new viewmodel exports 38 clips. The four existing viewmodels (`player_gauntlets.glb`, `char_reaper_claws.glb`, `char_volt_tethers.glb`, and `char_colossus_hammers.glb`) also export the two new finishers. Glory Kill and Pin-Down contact cues on viewmodels use `view_root`. The matching Splitter, Phaser, and boss victim clips use `root`.

### Standard combat

| Clip | End frame | Playback |
| --- | ---: | --- |
| `idle` | 48 | Loop |
| `punch_left` | 10 | Once |
| `punch_right` | 10 | Once |
| `slam_down` | 22 | Once |
| `grapple_fire` | 18 | Once |
| `ability_special` | 30 | Once |

### Glory Kills

| Clip | End frame | Impact frame | Playback |
| --- | ---: | ---: | --- |
| `gk_swarmer_jaw_rip` | 20 | 11 | Once |
| `gk_swarmer_spine_snap` | 22 | 12 | Once |
| `gk_swarmer_piston_curb` | 20 | 11 | Once |
| `gk_swarmer_arm_beatdown` | 24 | 15 | Once |
| `gk_swarmer_clap_crush` | 18 | 10 | Once |
| `gk_brute_helm_crusher` | 26 | 15 | Once |
| `gk_brute_arm_breaker` | 26 | 15 | Once |
| `gk_brute_core_excision` | 28 | 16 | Once |
| `gk_brute_uppercut_decap` | 24 | 13 | Once |
| `gk_orb_core_shove` | 19 | 11 | Once |
| `gk_stalker_finisher` | 20 | 11 | Once |
| `gk_shieldbearer_finisher` | 26 | 15 | Once |
| `gk_mortar_finisher` | 24 | 13 | Once |
| `gk_siphon_finisher` | 19 | 11 | Once |
| `gk_boss_finisher` | 28 | 16 | Once |
| `gk_splitter_finisher` | 22 | 12 | Once |
| `gk_phaser_finisher` | 20 | 11 | Once |

### Pin-Down

| Clip | End frame | Impact frame | Playback |
| --- | ---: | ---: | --- |
| `pin_swarmer_loop` | 20 | 6 | Loop |
| `pin_swarmer_smash` | 30 | 13 | Once |
| `pin_swarmer_gore` | 34 | 18 | Once |
| `pin_stalker_loop` | 18 | 5 | Loop |
| `pin_stalker_smash` | 29 | 12 | Once |
| `pin_stalker_gore` | 36 | 20 | Once |
| `pin_brute_loop` | 28 | 9 | Loop |
| `pin_brute_smash` | 36 | 17 | Once |
| `pin_brute_gore` | 40 | 22 | Once |
| `pin_orb_loop` | 24 | 8 | Loop |
| `pin_orb_gore` | 32 | 17 | Once |
| `pin_siphon_loop` | 32 | 12 | Loop |
| `pin_siphon_gore` | 37 | 21 | Once |
| `pin_shield_crush_counter` | 44 | 29 | Once |
| `pin_mortar_press_counter` | 48 | 31 | Once |

## World prop and hazard clip table

| GLB | Clip | End frame | Impact frame | Contact joint | Playback |
| --- | --- | ---: | ---: | --- | --- |
| `forge_terminal.glb` | `idle_active` | 60 | — | — | Loop |
| `forge_terminal.glb` | `forge_hammer` | 36 | 18 | `hammer` | Once |
| `forge_terminal.glb` | `idle_depleted` | 72 | — | — | Loop |
| `biome_portal.glb` | `idle_dormant` | 60 | — | — | Loop |
| `biome_portal.glb` | `activate` | 42 | 24 | `core_iris` | Once |
| `biome_portal.glb` | `idle_open` | 48 | — | — | Loop |
| `shrine_cursed_contract.glb` | `idle_active` | 60 | — | — | Loop |
| `shrine_cursed_contract.glb` | `activate` | 38 | 19 | `crystal` | Once |
| `shrine_cursed_contract.glb` | `idle_depleted` | 72 | — | — | Loop |
| `hazard_laser_pylon.glb` | `idle_spin` | 48 | — | — | Loop |
| `hazard_laser_pylon.glb` | `overcharge` | 24 | — | — | Once |
| `hazard_crusher_piston.glb` | `idle_raised` | 30 | — | — | Loop |
| `hazard_crusher_piston.glb` | `windup` | 20 | — | — | Once |
| `hazard_crusher_piston.glb` | `slam_impact` | 24 | 10 | `piston_head` | Once |
| `hazard_gravity_well.glb` | `idle_pull` | 48 | — | — | Loop |
| `hazard_gravity_well.glb` | `pulse_eject` | 24 | 12 | `singularity_core` | Once |
| `hazard_cryo_mine.glb` | `idle_pulse` | 36 | — | — | Loop |
| `hazard_bounce_bumper.glb` | `idle` | 36 | — | — | Loop |
| `hazard_bounce_bumper.glb` | `rebound_hit` | 16 | 4 | `cap` | Once |

## Enemy clip table

| Clip | Splitter end frame | Phaser end frame | Impact frame | Playback |
| --- | ---: | ---: | ---: | --- |
| `idle` | 48 | 40 | — | Loop |
| `move` | 24 | 18 | — | Loop |
| `attack_windup` | 18 | 14 | — | Once |
| `attack_strike` | 16 | 14 | — | Once |
| `stagger` | 16 | 16 | — | Once |
| `stagger_glory_ready` | 24 | 24 | — | Loop |
| `ragdoll_tumble` | 18 | 18 | — | Loop |
| `ragdoll_wall_splat` | 12 | 12 | — | Once |
| `gk_splitter_finisher` | 22 | — | 12 | Once |
| `gk_phaser_finisher` | — | 20 | 11 | Once |

## Boss clip table

| Clip | Cryo Archon end frame | Apex Dreadnought end frame | Impact frame | Playback |
| --- | ---: | ---: | ---: | --- |
| `idle` | 60 | 64 | — | Loop |
| `move` | 40 | 44 | — | Loop |
| `windup_slam` | 36 | 38 | — | Once |
| `windup_barrage` | 38 | 40 | — | Once |
| `phase_transition` | 52 | 56 | — | Once |
| `idle_phase_2` | 48 | 48 | — | Loop |
| `stagger_glory_ready` | 32 | 32 | — | Loop |
| `gk_boss_finisher` | 28 | 28 | 16 | Once |
| `death` | 56 | 64 | — | Once |

Play `phase_transition` once, then loop `idle_phase_2`. The Archon flares all four lances and accelerates its crown. The Dreadnought opens its chest cage and deploys its mortar racks. Debris and currency have no animation clips.

## Build and verify

Run from the project root. The `build_all.py` command writes to `exports/`. Copy its `player_gauntlets.glb` into `assets/` to install only the updated original gauntlets.

```sh
blender --background --python-exit-code 1 --python build_all.py
cp exports/player_gauntlets.glb assets/player_gauntlets.glb
blender --background --python-exit-code 1 --python build_expansion.py
blender --background --python-exit-code 1 --python build_steam_expansion.py
python verify_glbs.py
```
