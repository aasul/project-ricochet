# Project Ricochet

Procedural low-poly FPS assets built with Blender 4.x and its bundled glTF exporter. The project includes the generators and 12 ready-to-import GLBs.

## Build

Run the build from the directory containing `build_all.py`.

```sh
blender --background --python build_all.py
```

The build starts with an empty scene for each model and writes to `exports/` beside the script. It replaces the corresponding GLB on each run. Blender’s bundled glTF exporter is the only dependency, and the build generates its textures in memory.

## Exports

Clips are sampled at 24 FPS. **Loop** indicates clips with matching start and end poses. Enable looping for these clips in the game engine.

| Exported file | Bone names | Animation clips (duration in frames) |
| --- | --- | --- |
| `player_gauntlets.glb` | `view_root`, `shoulder_L`, `elbow_L`, `wrist_L`, `shoulder_R`, `elbow_R`, `wrist_R`, `grapple_hatch` | `idle` (48, **loop**), `punch_left` (10), `punch_right` (10), `slam_down` (22), `grapple_fire` (18) |
| `swarmer.glb` | `root`, `torso`, `head`, `hip_L`, `knee_L`, `ankle_L`, `shoulder_L`, `elbow_L`, `hip_R`, `knee_R`, `ankle_R`, `shoulder_R`, `elbow_R` | `idle` (42, **loop**), `run` (16, **loop**), `stagger` (16), `flail` (24, **loop**) |
| `brute.glb` | `root`, `torso`, `head`, `hip_L`, `knee_L`, `ankle_L`, `shoulder_L`, `elbow_L`, `wrist_L`, `hip_R`, `knee_R`, `ankle_R`, `shoulder_R`, `elbow_R`, `wrist_R` | `idle` (60, **loop**), `walk` (32, **loop**), `windup` (30), `stagger` (22) |
| `volatile_orb.glb` | `hover`, `core` | `hover_idle` (96, **loop**), `pulse_critical` (20) |
| `debris_armor_plate.glb` | — | — |
| `debris_rusted_cube.glb` | — | — |
| `debris_core_shard.glb` | — | — |
| `debris_piston.glb` | — | — |
| `debris_vent.glb` | — | — |
| `debris_spike_cluster.glb` | — | — |
| `spike_pillar.glb` | — | — |
| `explosive_barrel.glb` | — | — |

