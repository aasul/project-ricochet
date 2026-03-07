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

## Import conventions

- One Blender unit is one meter. Models face Blender `-Y` with `+Z` up and export facing glTF `+Z` with `+Y` up. The `_L` side is the character’s left, at Blender `+X` in the rest pose.
- Mount the gauntlets at camera eye height. The viewmodel origin is at the eye, with the fists authored in front of and below it. The swarmer stands 1.20 m tall, the brute 2.40 m, and the orb has a roughly 1 m body diameter plus its nozzles.
- Import animated assets with their node hierarchy. In Blender each rigid mesh is parented to its joint bone. In glTF the corresponding animated transform nodes carry the rigid meshes. The locomotion and flail cycles play in place so the game can drive movement and physics.
- Each debris chunk is a standalone mesh with its bounding-box center at the origin. The 3 m pillar and 1.2 m barrel have base-centered origins at ground level.
- Materials use flat normals, embedded 16×16 and 32×32 PNGs, nearest-neighbor minification and magnification, and emissive textures on the lit parts. Keep the asset sampler settings when importing.

## Source layout

The `assets/` modules define each model’s dimensions, rest joints, and poses. `utils/geometry.py` builds flat-shaded rigid meshes. `utils/materials.py` creates reusable pixel textures. `utils/rigging.py` builds the armatures and places each keyframed Action on a named NLA track. `utils/export.py` writes the Y-up GLBs and sets their sampler filters.

The GLBs were built with Blender 4.5.0. The pipeline was also verified with Blender 4.0.2.

[Blender’s NLA track export documentation](https://docs.blender.org/manual/en/4.0/addons/import_export/scene_gltf2.html) · [glTF 2.0 sampler specification](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html#reference-sampler)
