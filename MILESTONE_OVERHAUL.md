# Project Ricochet — Environment & Animation Integration Overhaul

Technical documentation, detailed changelog, validation & regression report, measured performance results, and known asset limitations for the Blender asset, authored map, and animation overhaul milestone.

Engine baseline: **Bevy 0.20.1**, **Avian 3D 0.8**, Rust edition 2024, crate version `0.1.0` (unchanged).

---

## 1. Technical Architecture

### 1.1 Milestone Manifest & 86-GLB Asset Pipeline (`src/milestone.rs`, `src/assets.rs`)
- `MilestoneRegistry` parses `assets/milestone/manifest.json` at startup via typed `serde` structs (`MilestoneManifestFile`, `ManifestMap`, `ManifestCharacter`, `ManifestClip`, `ManifestExecution`) and indexes maps by `ArenaArchetype` and executions by `(EnemyKind, variant)`.
- `GameAssets` loads all **86 GLBs** (`TOTAL_EXPECTED_GLBS = 86`):
  - **22** milestone character/viewmodel/enemy GLBs (`assets/milestone/characters/*.glb`), preserving all legacy clips and all **150** pin-down clips while binding **477** new `rc_*` animation clips and `SOCKET_*` attachment nodes.
  - **4** authored map visual GLBs + **4** authored map collision proxy GLBs (`assets/milestone/maps/*.glb`, `assets/milestone/collision/*.glb`).
  - **28** synchronized execution GLBs (`assets/milestone/executions/<id>/{player,victim}/*.glb`) covering all **14** manifest execution pairs, compiled directly into each matching `AnimationGraph` (**140** staged clip bindings across viewmodels and enemies).
  - **28** remaining prop/debris/gib/hazard/shrine/sanctuary GLBs.
- **Sampler policy**: Embedded high-resolution PBR textures (`>= 128px` albedo/normal/roughness maps) are upgraded to `Linear` filtering with `Repeat` addressing and `anisotropy_clamp: 8`, while crisp 16×16 / 32×32 pixel-art textures remain `Nearest` to preserve the crunchy industrial retro-modern aesthetic.

### 1.2 Authored Map, Collision & Navigation Integration (`src/arena.rs`, `src/quests.rs`, `src/enemies.rs`)
All 4 Codex-authored arenas replace primitive procedural rooms while remaining fully wired into the 3-act roguelike progression, seeded prop/hazard economy, encounter spawning, and Act Sanctuary portal flow:

| Map ID | Title | Biome Act | Archetype | Colliders Spawned | Grapple Anchors | Encounters | Terminals |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `sunken_foundry` | `01 / SINK WORKS` | Act I — Industrial Foundry | `SunkenFoundry` | 46 cuboid + 10 trimesh | 6 | 6 | 2 |
| `twin_crater_yard` | `01 / DUAL SUMP` | Act I — Industrial Foundry | `TwinCraterYard` | 39 cuboid + 10 trimesh | 4 | 6 | 2 |
| `skybridge_citadel` | `02 / COLD REGISTRY` | Act II — Cryo Skybridge Vault | `SkybridgeCitadel` | 55 cuboid + 4 trimesh | 4 | 6 | 2 |
| `pillar_colosseum` | `03 / CROWN REACTOR` | Act III — Reactor Core Colosseum | `PillarColosseum` | 59 cuboid + 9 trimesh | 8 | 6 | 1 |

- **Seam-free collision architecture**: Flat grade-level (`y = 0`) authored cuboid patches (`COL_grade_*`) are welded into a unified single-surface trimesh (`build_unified_deck_collider` with `TrimeshFlags::FIX_INTERNAL_EDGES`) to eliminate ghost-seam snagging at 21+ m/s sprint/dash speeds. Pit floors, elevated slabs, walls, columns, and guardrails spawn with exact yaw and `RicochetSurface` (`Ricochet` vs low-friction `0.12` `Guard` rails). Named ramp/trimesh proxies are extracted directly from each map's `collision/*.glb` with `FIX_INTERNAL_EDGES | DELETE_DEGENERATE_TRIANGLES`.
- **Overhead vs. grounded surface separation**: Bridges, balconies, and terraces at `y >= 4.0m` are stored in `overhead_zones` (excluded from `ground_y_at` so entities moving underneath never snap upward) while `surface_y_near` and `terrain_nav_steer` route players and enemies smoothly up ramps onto elevated levels.
- **Solid obstacle footprints & AI avoidance**: Ground-level obstacles (including `COL_crown_main` in `pillar_colosseum`) are represented as exact rotated 2D `ObstacleFootprint`s used by both seeded prop placement and `spike_avoidance_steer` (`push_out_vector`) so enemies, lootboxes, barrels, and shrines never spawn or get wedged inside geometry.
- **Interactive arena terminals (`ArenaTerminal`)**: Authored terminal locations spawn glowing interactive consoles; pressing `[E]` within range triggers a facility overload shockwave that staggers/blasts nearby enemies and awards +15 Scrap (24s cooldown).
- **Act Sanctuary & Main Menu**: `quests.rs` anchors the Act Sanctuary portal on each map's authored `portal_socket`. The Main Menu backdrop showcases the authored `01 / SINK WORKS` scene (visual-only).

### 1.3 Lighting, Atmospheric Rendering, VFX & Configurable Quality (`src/arena.rs`, `src/vfx.rs`, `src/save.rs`, `src/ui.rs`)
- **Authored industrial lighting**: Manifest lights spawn per arena (capped at 14 active point lights per scene) with subtle `IndustrialLightPulse` modulation on furnace, quarantine, and reactor-core lamps, paired with act-tuned directional sun/fill lights, 2048px 3-cascade shadows (up to 85m), and exponential atmospheric fog (`sync_act_atmosphere_lighting`).
- **Organic procedural decals (`DecalPool`)**: Raycast-aligned (`GameLayer::Arena`) blood splatter and blast scorch quads using procedural 64×64 RGBA splatter/soot-ray textures (`ClampToEdge` linear sampling, wet glossy blood vs matte charred scorch), FIFO-capped and cleaned cleanly on run resets and act transitions.
- **Transient dynamic combat lighting (`TransientCombatLight`)**: Pooled short-lived point lights triggered by radial blasts, parries, and Glory Kill lethal impacts.
- **Atmospheric environmental motes (`EnvironmentalMote`)**: Act-specific drifting foundry embers, cryo frost flakes, and reactor plasma motes, distance-culled around the player.
- **Configurable `GraphicsQuality` (`Low` / `Medium` / `High` / `Ultra`)**: Persisted in `UserSettings` (`#[serde(default)]`), exposed in the in-game Settings menu (`GRAPHICS QUALITY`), and live-synced to shadow resolution (`1024`–`2048`), bloom intensity (`0.08`–`0.21`), decal cap (`24`–`96`), ambient mote cap (`0`–`68`), dynamic combat light cap (`2`–`8`), and distant enemy animation throttle radius (`28m`–`65m`).

### 1.4 Animation Architecture (`src/anim.rs`, `src/player.rs`, `src/enemies.rs`)
- **`src/anim.rs`** provides shared primitives: `AnimPriority`, `AnimEventCursor` (threshold-crossing, hit-stop paused), `locomotion_playback_speed` (velocity-matched stride scaling clamped against foot-sliding), `smooth_yaw_toward` (shortest-arc angular velocity tracking), `PlayerAnimMachine`, and `EnemyAnimController` (with directional `HitReactionDir`).
- **First-person player animations (`src/player.rs`)**: All **27** `rc_*` viewmodel clips wired across all 9 viewmodel rigs (6 characters + 3 gauntlet mods): `rc_breathe`, `rc_walk`, `rc_sprint`, `rc_strafe_l/r`, `rc_backpedal`, `rc_jump`, `rc_fall`, `rc_land_light/heavy`, `rc_punch_l/r`, 3-hit `rc_punch_combo`, `rc_parry_l/r`, directional `rc_dash_l/r/f/b`, `rc_grapple_deploy/pull/release`, `rc_meteor_slam`, `rc_hurt_l/r`, `rc_ability`, `rc_recovery`, plus **14** staged `rc_gk_*` execution clips. Includes priority interruption, non-looping replay generation fix, and restrained procedural sway/grapple tension/dash lean.
- **Enemy animations (`src/enemies.rs`)**: All **18** `rc_*` clips wired across all 13 enemy types (`rc_idle`, `rc_walk`, `rc_run`, `rc_turn_l/r`, `rc_attack_windup/strike/recover`, `rc_hit_front/back/left/right`, `rc_heavy_stagger`, `rc_glory_ready`, `rc_knockback`, `rc_airborne`, `rc_death`, `rc_ragdoll_entry`), with smooth class-weighted turn rates (`smooth_enemy_facing`), velocity-matched stride playback, walk/run thresholding (eliminating wall-stuck foot-sliding), fixed grounded elite scaling (`y_center * scale`, `visual_y_offset * scale`), distance-based update throttling, and zero post-death animation playback.

### 1.5 Glory Kill Preservation & Enhancement (`src/glory_kill.rs`)
- Preserves all **37** existing Glory Kill variants, **11** unit tests, Hermite approach choreography, ellipsoid hand anti-clipping, hit-stop lockstep, and ragdoll handoff.
- **Live `SOCKET_*` resolution**: `resolve_enemy_socket_world` and `apply_glory_kill_hand_ik` resolve live exported `SOCKET_*` child nodes (`SOCKET_JawFront`, `SOCKET_CoreFront`, `SOCKET_SpineRear`, etc.) from `EnemyBoneCache`, falling back transparently to `bone_name + local_offset` on legacy rigs.
- **14 synchronized `rc_gk_*` execution pairs**: Mapped via `staged_execution_slot()` on baseline `player_gauntlets` (`Vanguard + Standard`), using manifest `duration_s`, `events.impact`, and `events.release` while retaining live `SOCKET_*` two-bone hand IK (`0.65x`) and ellipsoid pushout, and dialing back redundant procedural bone overrides to `0.25x`.

### 1.6 Physics Synchronization & Ricochet Reflection Fix (`src/combat.rs`)
- Clear transform ownership across locomotion, knockback, grappling, pin-downs, Glory Kills, and ragdoll states.
- **Critical ricochet bug fixed**: In `src/combat.rs`, interior pillar/wall rebounds previously skipped the `near_wall` guard on the `pos.x.abs() > pos.z.abs()` fallback branch, reflecting interior obstacle hits off outer boundary normals. Rebounds now use real Avian physics impulse normals for interior obstacles and arena boundary normals strictly when `near_wall`.

### 1.7 Spatial & Environmental Audio (`src/audio.rs`, `src/player.rs`, `src/arena.rs`)
- Added procedural `SfxKind::Footstep` (`SFX_COUNT = 30`) driven by player stride cadence and modulated by surface type (concrete deck vs. metal catwalk vs. cryo floor).
- Added 3 distinct seamless act ambient beds (`ambient_bed` Foundry, `ambient_cryo` Cryo Vault, `ambient_reactor` Reactor Core) that cleanly swap on biome act change with zero overlap.
- Added 3D spatial audio playback (`PlaySfx::spatial` with `SpatialScale::new(1.0 / 18.0)`) and attached `SpatialListener::new(0.45)` to `PlayerCamera`; spatialized crusher, gravity-well, and interactive terminal sounds.

### 1.8 Dev-Only Debugging Tools (`src/debug_tools.rs`, `#[cfg(feature = "dev")]`)
Completely stripped from release builds (`--no-default-features`):
- `F4`: Existing Glory Kill telemetry / skeleton & IK contact gizmos (`src/glory_kill.rs`).
- `F5`: Authored collision geometry wireframes (cyan = ricochet, yellow = guard rail, green = trimesh).
- `F6`: Tactical map markers (spawns, encounter zones, grapple anchors, terminals, portal socket).
- `F7`: Enemy navigation lanes, ramp waypoints, obstacle footprints, and live velocity vectors.
- `F8`: Live performance & entity telemetry HUD (frame ms, FPS, entity / enemy / debris / decal / VFX counts, active player animation state).
- `F9`: On-demand PNG screenshot capture into `dev_captures/`.

---

## 2. Detailed Changelog

### New Files
- `src/milestone.rs` — Typed loader for `assets/milestone/manifest.json`, `MilestoneRegistry`, map/execution asset tables, and manifest unit test.
- `src/anim.rs` — Shared animation state machine primitives (`AnimPriority`, `AnimEventCursor`, `locomotion_playback_speed`, `smooth_yaw_toward`, `PlayerAnimMachine`, `EnemyAnimController`) and 3 unit tests.
- `src/debug_tools.rs` — `#[cfg(feature = "dev")]` `DevDebugToolsPlugin` (`F5`–`F9` visualizers, perf HUD, screenshot capture).
- `MILESTONE_OVERHAUL.md` — This technical report, changelog, validation summary, and benchmark record.

### Modified Files
- `src/main.rs` — Registered `milestone`, `anim`, and `#[cfg(feature = "dev")] debug_tools` modules; initialized `MilestoneRegistry` and `DevDebugToolsPlugin`.
- `src/assets.rs` — Expanded `TOTAL_EXPECTED_GLBS` to `86`; switched 22 character/enemy GLBs to `milestone/characters/`; loaded 4 visual + 4 collision map GLBs and 28 execution GLBs; bound 477 `rc_*` + 140 staged exec clips; upgraded high-res PBR texture samplers; added procedural 64×64 organic blood splatter & blast scorch decal textures and ambient mote assets.
- `src/arena.rs` — Implemented `generate_for_act_with_milestone`, `build_authored_layout`, `spawn_authored_arena`, welded seam-free grade collider (`build_unified_deck_collider`), trimesh proxy extraction, `ObstacleFootprint`, `ArenaTerminal` `[E]` overload mechanic, authored industrial lighting + `IndustrialLightPulse`, per-act atmosphere/shadow tuning, and authored Main Menu backdrop.
- `src/player.rs` — Integrated all 27 `rc_*` + 14 staged execution viewmodel clips with priority state machine, restrained procedural sway/recoil/tension, surface-aware footsteps, `player_spawn_yaw`, and `SpatialListener`.
- `src/enemies.rs` — Integrated all 18 `rc_*` clips across all 13 enemies, `smooth_enemy_facing`, velocity-matched locomotion, directional hit reactions, distance-based anim throttling, fixed elite grounding scale, authored encounter zone spawning, and `ObstacleFootprint` + `overhead_zones` navigation steering.
- `src/glory_kill.rs` — Live `SOCKET_*` child-node resolution in both socket lookup and two-bone IK, 14 synchronized `rc_gk_*` execution pairs with manifest event timing, impact combat lighting & blood decals, recovery handoff, and unit test `staged_execution_slots_cover_all_14_manifest_pairs`.
- `src/combat.rs` — Fixed interior-obstacle ricochet normal reflection bug; wired parry viewmodel requests, decal/combat-light feedback, and `DecalPool` teardown on run reset / act transitions.
- `src/vfx.rs` — Added `SpawnDecal` / `DecalPool`, `SpawnCombatLight` / `TransientCombatLight`, `EnvironmentalMote`, shockwave elevation Z-fighting fix, and automatic blood decal + enemy directional flinch coupling.
- `src/audio.rs` — Added `SfxKind::Footstep`, 3 act-specific seamless ambient beds (`ambient_bed`, `ambient_cryo`, `ambient_reactor`), and 3D spatial SFX playback.
- `src/save.rs` & `src/ui.rs` — Added `GraphicsQuality` (`Low`/`Medium`/`High`/`Ultra`) preset with persistence, live quality scaling, and Settings UI toggle.
- `src/quests.rs` & `src/showcase.rs` — Wired authored `portal_socket`, `ArenaGltfResources`, `MilestoneRegistry`, and `DecalPool` cleanup.
- `src/verify.rs` — Expanded Gate 1 (`86/86` GLBs, `477 rc_*`, `140` staged exec, `72/72` WAVs), updated Gates 9 & 15 for staged clips, added **Gate 17** verifying all 4 authored maps, live cuboid+trimesh colliders & terminals, `rc_*` player/enemy playback, live `SOCKET_*` nodes, staged Glory Kill execution, decals, and zero-leak teardown, plus optional `RICOCHET_CAPTURE_DIR` screenshot capture.

---

