# Project Ricochet arena expansion

The package adds 11 rigid, flat-shaded GLBs to the existing `assets/` directory. The generator uses the project's bone-parented meshes, 24 FPS NLA tracks, and embedded nearest-neighbor pixel textures. Apply the files from the archive at the Project Ricochet root.

```sh
blender --background --python-exit-code 1 --python build_expansion.py
python verify_glbs.py
```

The build writes the 11 expansion filenames under `assets/`. The inspector reads every `assets/*.glb` and prints file sizes, joint counts, and clip lengths. Bone counts refer to rigid glTF transform nodes exported from Blender bones.

## Mounting and animation

- Viewmodels mount at the eye origin. Use the original gauntlet scene's Bevy orientation correction and viewmodel camera. Volt has a tether emitter on each wrist. Reaper's blades and Colossus's rams move on separate joints.
- World assets use meters, export Y-up facing glTF +Z, and place their model origin at ground level. The Siphon and Overlord have visible hover clearance. Siphon `tether_1/2/3` are emitter joints for gameplay VFX.
- Use repeat playback for `idle`, `move`, `stagger_glory_ready`, `ragdoll_tumble`, `idle_phase_2`, `idle_active`, `idle_depleted`, and `idle_hover` where present. Play the boss phase transition once, then hold the new silhouette with `idle_phase_2`. The shrine's `activate` ends in its depleted idle pose.
- GLBs supply presentation assets. Bevy gameplay code owns character selection, AI, physics, particles, tether targets, and event playback.

## Glory Kill timing

Each viewmodel includes the ten existing Glory Kill clips on their original Blender frame schedules and all five new attacker clips. Each new victim exports the identical clip name for that pair. Both bosses use the same attacker clip.

| Clip | Duration (frames) | Impact frame |
| --- | ---: | ---: |
| `gk_stalker_finisher` | 20 | 11 |
| `gk_shieldbearer_finisher` | 26 | 15 |
| `gk_mortar_finisher` | 24 | 13 |
| `gk_siphon_finisher` | 19 | 11 |
| `gk_boss_finisher` | 28 | 16 |

Contact time in seconds is `impactFrame / 24`. The expansion GLBs store `impactFrame` in the glTF animation `extras` object. `timing.py` contains the full schedule. Legacy pairing follows the original authored frames. The decimal timing constants in `src/combat.rs` are approximate. [glTF animation extras](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html#reference-animation-extras)
