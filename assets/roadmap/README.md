# Project Ricochet roadmap assets

This package contains editable Blender sources, glTF exports and Bevy/Avian integration for the [gameplay roadmap](../../project_ricochet_future_features.md). The [integration guide](INTEGRATION.md) describes the gameplay entry points and asset contracts. The [coverage matrix](coverage.json), [validation report](VALIDATION.md) and [changelog](CHANGELOG.md) track completion and verification.

| Artifact | Location |
| --- | --- |
| Editable assets and cinematic scenes | `source/` and `source/reviews/` |
| Bevy-compatible render, animation and collision exports | `models/` and `collision/` |
| Geometry, rig, animation, contact, support and placement metadata | [manifest.json](manifest.json) |
| Seed-selection references for the four existing maps | [map_variants.json](map_variants.json) |
| Replay presentation-state fields | [replay_state.json](replay_state.json) |
| Rebuild entry point | [scripts/roadmap/rebuild.sh](../../scripts/roadmap/rebuild.sh) |

## Previews

- [Detached bridge](previews/bridge_support_collapse_034.png) and [machinery support collapse](previews/machinery_support_collapse_034.png)
- [Synchronized glory-kill cinematic](previews/synchronized_glory_kill.mp4)

- [Casting bay](previews/casting_bay_023.png) and [hinged collapse video](previews/bay_collapse.mp4)
- [Contract terminals and fixtures](previews/contract_display_lineup_023.png)
- [Enemy evolutions](previews/evolution_roles_018.png) and [independent host attachments](previews/paired_evolution_mounts_021.png)
- [The Collective formation video](previews/collective_formation.mp4) and [The Leviathan climb video](previews/leviathan_moving_surface.mp4)
- [Boss action poses](previews/boss_phase_telegraphs_017.png), [Pursuer entrance video](previews/pursuer_entrance.mp4) and [Pursuer damage progression](previews/pursuer_persistent_damage_009.png)
- [Modular route crossroads](previews/modular_route_crossroads_024.png) and [replay player](previews/replay_player_motion_012.png)
- [Meteor Slam and ricochet video](previews/meteor_and_ricochet.mp4)

## Rebuild

Run from the project directory with Blender 5.3.1 and Python 3. The build uses Blender’s bundled glTF exporter and the project’s existing rigid-rig, animation and arena utilities. Set `RICOCHET_ROADMAP_OUT` for a separate output directory.

```sh
bash scripts/roadmap/rebuild.sh
```

Rebuild a specific batch by changing the final argument to a batch name from `scripts/roadmap/build.py`. Regenerate the manifest after changing a batch. `--require-complete` treats unfinished coverage as a release-gate failure.

```sh
blender -b --factory-startup --python-exit-code 1 --python scripts/roadmap/build.py -- structures
python3 scripts/roadmap/validate.py
```

The motion preview exporter uses FFmpeg. Pass scene IDs to render a subset.

```sh
blender -b --factory-startup --threads 6 --python-exit-code 1 --python scripts/roadmap/motion.py -- bay_collapse
```
