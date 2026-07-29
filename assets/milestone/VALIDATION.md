# Asset milestone validation

The milestone is staged under `assets/milestone`. All existing asset paths and Rust gameplay code are intact. The authored arenas are ready for the Antigravity scene adapter and a gameplay playtest.

## Delivered and checked

| Deliverable | Result |
| --- | --- |
| Arena layouts | Four authored replacement layouts for the existing archetypes. Each has overhead and ground-level rendered views, marked play space, and an independent collision GLB. |
| Environment kit | 25 reusable modules with editable source, visual GLBs, surface textures, and collision files for 19 solid modules. Individual model renders supplement the combined kit view. |
| Character animation | 477 added motion clips across 13 enemies and nine player/equipment rigs. 470 legacy clips are retained in the roster GLBs. |
| Execution pairs | Fourteen synchronized reference pairs, one for each enemy plus the Swarmer rear variant. Each has both take sources, an aligned review scene, matching event times and attached sockets. All original variants remain available in the stock runtime. |
| Blender sources | 69 `.blend` files including environments, kit, character rigs, individual execution takes, and aligned execution review scenes. |
| Game-ready bundle | 102 GLBs verified by the binary validator and loaded by the headless Bevy 0.20.1 asset loader. |

## Arena measurements

Counts below describe the entire authored layout. Visible triangle counts include instances. The source meshes are shared within each map.

| Arena | Visible triangles | Collision proxies | Encounters | Grapple anchors |
| --- | ---: | ---: | ---: | ---: |
| Sink Works | 197,425 | 65 | 6 | 6 |
| Dual Sump | 213,066 | 64 | 6 | 4 |
| Cold Registry | 189,924 | 60 | 6 | 4 |
| Crown Reactor | 180,776 | 77 | 6 | 8 |

The position check sampled the exported proxy geometry below each grounded gameplay marker and checked the space above it for headroom. The first pass caught six markers on raised ramp edges. Those markers were moved, and the check ran again. The final map collision files use geometry only and carry no texture payload. The six 512×512 texture tiles total 6 MiB decoded at RGBA8 before mipmaps. Standalone visual GLBs embed their own referenced textures. The full package includes preview and source files in addition to shipping assets.

## Visual and animation review

- Reviewed all eight final map perspectives. The second pass introduced different focal lighting for the furnace, cold ward and reactor, and added overhead structures to break the repeated perimeter silhouette. Guard rail openings and press collision profiles were refined around traversal approaches.
- Reviewed a catalog render of every kit module, first-person contact sheets for the baseline gauntlets and Bastion shield, and a contact sheet of run/hover, attack and glory-ready poses for every enemy.
- Compared execution contact and impact poses in the aligned Blender files. Initial preview and mesh checks found intersections in several small-rig executions. The revised takes follow visible armor instead of the uncorrected socket reference, use collision-checked hand retreats, and preserve matched release timestamps. The final half-frame checks found zero wrist-to-victim or wrist-to-wrist intersections in the aligned review scenes. At the impact markers, intended contact wrists were within 5.35 cm of a victim surface. The Orb, Mortar and Siphon takes use one contact hand, with the other held in guard.

## Verification

- `scripts/milestone/validate.py` checked binary bounds, finite accessor values, triangle indices, normals, UV coverage for visual meshes, degenerate faces on authored environment meshes, scene and proxy identifiers, marker placement, clip lengths, timestamp bounds, and socket parity with the current bone-space offsets.
- The validator confirms the original character binary data is a prefix of each staged asset and checks original node transforms, existing children, mesh/material data and animation definitions. Cryo Archon's legacy mesh carries six degenerate triangles and one coincident triangle. These are recorded with the preserved source mesh.
- A second headless build of Skybridge Citadel in an isolated output directory produced byte-identical visual and collision GLBs.
- The supplied `scripts/milestone/bevy_load.rs` probe loaded the final GLB assets and waited for their recursive dependencies. This exercised the Bevy loader and registration of named nodes, meshes and animation clips without a GPU window.
- `cargo check --locked --offline`, `cargo clippy --locked --offline`, and all 15 existing Rust tests passed. The repository-wide `cargo fmt --check` reports formatting differences in existing Rust source. The new standalone Bevy probe passes its own Rust formatting check. Python compilation and Bash syntax checks passed.
- The workspace exposes an empty `.git` directory and `git status` is unavailable. Delivery therefore used a parallel asset directory and append-only validation against the working GLBs.

## Integration dependencies

The Bevy loader check covers loading and dependency resolution. Runtime scene selection, collision instantiation, wave/spawn placement, lighting, gameplay binding, and movement tuning remain with Antigravity. The authored arena graphs have fixed geometry per archetype. Seeded runs can choose encounter markers through the existing game logic once the authored layout is wired in.

Execution takes were reviewed at the authored camera poses with the baseline gauntlets. Live approaches, scaling, interrupted executions, alternate equipment and camera motion still need runtime review. The runtime keeps responsibility for live IK, cooldowns, hit-stop, hit effects and ragdoll release. Surface tests sample the original rigid wrist meshes at fixed times. They do not certify every in-between pose, forearm collision, or arbitrary camera/target distance.

See the [integration guide](INTEGRATION.md), [asset manifest](manifest.json), and [machine validation report](validation.json).
