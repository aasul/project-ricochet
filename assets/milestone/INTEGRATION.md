# Project Ricochet asset handoff

The package lives in `assets/milestone`. The running game still loads its original files and builds its arenas in Rust. Use the manifest as the contract for the opt-in integration.

- [Asset manifest](manifest.json) contains paths relative to its own directory, meter dimensions, map and marker coordinates, runtime requirements, collision IDs, animation timings, and socket definitions.
- [Validation report](VALIDATION.md) records the checks that ran and the remaining playtest work. [Per-file measurements](validation.json) include geometry counts, texture payloads, and contact-plane measurements.
- [Map studies](previews/maps.jpg), [environment modules](previews/module_catalog.jpg), [viewmodel frames](previews/player_gauntlets.jpg), [enemy frames](previews/enemies_1.jpg), and [execution frames](previews/executions_1.jpg) are rendered from the authored Blender scenes.

## Source audit

| Area | Existing contract | Asset decision |
| --- | --- | --- |
| Arenas | `src/arena.rs` produces a 160 m square from `ArenaLayout`, with pits, ramps, elevated routes, randomized placements, and four archetypes over three acts. The checkout contains no authored gameplay map GLBs. | Supply an authored layout for each archetype at its existing footprint and meter scale. Use the maintenance theme for Twin Crater Yard and the containment theme for Cryo Vault. |
| Character scenes | `src/assets.rs` binds named clips from `Gltf` scenes. The 13 enemy and nine viewmodel/equipment GLBs animate rigid articulated nodes. Their Blender builders live at the repository root. | Append named clips and child sockets to copies of the current GLBs. The existing mesh/material data, rest transforms, parent paths, clips, and impact metadata stay intact. |
| Executions | `src/glory_kill.rs` selects contextual variants, resolves skeletal sockets and outwards normals, aligns the player, solves hand IK, validates contact, controls hit-stop, and releases the victim into a ragdoll. | Publish reference animation pairs against the same dispatch IDs. Preserve the original clips and variant graph. Include bone-relative runtime socket data and the authored reference alignments. |
| Props and hazards | Current barrel, bumper, biome hazard, portal, forge, shrine, debris, and character assets have established spawn behavior. | Keep these available to the existing systems. Map markers identify where to reuse them. The new presses, pods, and terminals also have static scenic geometry. |

## Coordinate and import contract

One Blender unit is one meter. Authoring coordinates `(x, y, z)` export as `(x, z, -y)`. Manifest vectors are already in the game basis. The GLBs have their default `Scene0`, Y-up, right-handed and with the viewmodel facing game `-Z`. Load them with the same Bevy glTF coordinate settings as the shipping rigs. Keep visual scenes, collider scenes, and manifest points under the same placement transform if rotating an archetype.

Map roots use the current arena center. Kit origins are at the floor, mounting surface, or midline appropriate to the module. Map module instances carry intentional placement transforms and often share the same glTF mesh. Retain those transforms or bake them into vertices before building colliders.

## Arena integration

| Act / archetype | Authored scene | Traversal and encounter intent |
| --- | --- | --- |
| Foundry / Sunken Foundry | **Sink Works** | Four routes down into the casting pit. Two elevated casting balconies climb toward the Die 17 press hall. Heat exchanger columns break sightlines around the static machinery while the center stays open for fast reversals. |
| Foundry / Twin Crater Yard | **Dual Sump** | Two repair sumps with access at both ends, a raised pump spine and service overlooks, and two covered maintenance bypasses with open ends. The intakes identify each half at speed. |
| Cryo Vault / Skybridge Citadel | **Cold Registry** | Two ways up to a straight registration bridge, grade-level underpass, raised observation platforms, four friction-zone hints, and a breached containment ward behind glass. |
| Reactor Core / Pillar Colosseum | **Crown Reactor** | Central reactor and four raised service arms, a recessed four-entry combat ring, field piers, lift points, and separated capacitor terraces. The open outer lane and barrel locations support movement chains and Meteor Slams. |

1. Resolve the current `BiomeAct` and `ArenaArchetype` in the existing arena entry point. Load `milestone/maps/<id>.glb` by its scene label. Keep the procedural path as a fallback while testing.
2. Load the companion `milestone/collision/<id>.glb` for its mesh data. For a manifest `cuboid`, use its full dimensions, center, and yaw. For `trimesh`, use the named primitive mesh and its node placement. Use fixed Avian colliders. The proxy file contains no textures. Keep collision proxy entities out of the visible scene.
3. Route floor queries, safe-point tests, loot and enemy sampling through the authored surfaces and ramp footprints or through downward queries against the authored colliders. The old procedural deck heights and occupied footprints apply only to the old scene. Marker `position` is a floor coordinate for spawns and grounded objects. Apply the same center/foot offset that the current spawn system uses. `routes` are traversal guidance, including grapple or jump routes where indicated. They are separate from collision.
4. Instantiate recognizable runtime gameplay from marker kinds. Use `GrappleAnchor` at `GR_*`, current jump pads at `jump_pad`, current hazard constructors at their named hints, and the current portal activation on the authored portal socket. Use encounter roles as eligible positions for the current waves, elites, and act bosses. Preserve wave order, feature gating, loot economy, and the existing victory/portal conditions. Register markers and their world-space clearance before falling back to seeded placement.
5. Apply the current ricochet rules to `ricochet` fixed surfaces. `guard` proxies keep the balcony rail geometry legible and block ordinary walking. Author the ice regions as surface/friction modifiers using the box extents in the hazard records. Treat a static press model as architecture and activate only the separate gameplay crusher entities at the supplied hazard markers.
6. Recreate a focused subset of runtime lights from the manifest. `position`, `color_linear`, and `target` are placement and color intent. `blender_power_w` and `radius_m` come from the render rig. Tune Bevy intensity, range, falloff, and shadow budgets in-world. Broad area lights used in the previews can be approximated with wider pools or the existing act fill. Emissive panel colors are in the exported materials.

### Art and behavior split

| Included in the exports | Engine-side binding |
| --- | --- |
| Architecture, marked lanes, wall and floor wear, directional signage, emissive fixture faces, blood traces, industrial props, and landmarks | Scene lifetime, LOD or static batching if profiling requires it, texture sampler policy, exposure, render-graph lighting, and actor/prop spawn effects |
| Named proxy meshes, cuboid descriptors, ramp geometry, static closed door meshes | Avian collider instantiation and collision layers. Doors are static until an interaction is implemented. The kit door proxy can be moved or disabled by an eventual door animation. |
| Empty transforms for encounters, hazards, terminals, grapple rings, and portal | Entity components, encounter composition, conduit or hazard animation, and user interaction. Terminals are set dressing until wired to a prompt or objective. |
| Embedded base color, normal, scalar metal/roughness, and emissive values | SSAO, bloom, fog, hit flashes, impacts, and placed lighting. Blender render-only cameras and area lighting live in source scenes. |

Environment source tiles are packed into the .blend scenes and embedded into visual GLBs. The six PNGs in `textures/` are also supplied separately. The hard-surface materials and projected UVs were authored at two meters per tile. Kit collision files describe common envelopes. Use each map's paired collider file for its final placement and openings.

## Animation integration

Use the original entity scene parenting and existing `RigAnimationBinding` path. The expanded actors are copies of the existing rigid articulated assets, with no migration or new skinning format. Clip keys are prefixed `rc_`. Existing clip names and sampler indices remain available, including the pin, stagger, device, and glory-kill clips. Use new clips by name.

- Player clips include breathing, walk, sprint, strafe, backpedal, jump, fall, two landings, individual punches and combo, sided parries and dashes, forward/back dash, grapple phases, Meteor Slam, damage, ability, and recovery. The existing character-specific device moves and mods remain available. Keep the arm rig attached to the existing camera/viewmodel root. Runtime eye pitch and camera response still drive where the player looks, including during Meteor Slam.
- Ground enemy locomotion uses baked support phases and two-joint IK with separate role rates and stride lengths. Hover enemies use tilting and rig-specific stabilizers. Blend by actual velocity and use `reference_speed_mps` as a reference for planted steps. Use the game transform for actor movement. Blend turn, stagger, and recovery with current state transitions. The new death and ragdoll-entry clips expose a handoff marker for the existing physics pose transition.
- Each take has 24 fps source sampling and exported durations in seconds. `events` appear in animation extras and in the manifest. Consume the manifest timestamps for game events and preserve the current combat authority. Trigger markers on threshold crossing, including frame steps that span the event, and gate them during hit-stop. The existing `impactFrame` metadata is left in place.

### Execution adapter

Each row in `executions` names a player GLB, victim GLB, exact clip, engine variant ID, neutral camera position relative to the victim, and both contact bones. The player take is authored for `player_gauntlets`. Test other gauntlet widths and attached equipment with the runtime IK before using the take there. Use the `legacy_execution_variants` table to retain the full dispatch list and keep the stock animation for every variant without a new staged pair.

1. Opt in by victim model and variant. Register the player and victim clip handles in the existing animation graphs. Use one execution clock and the current dual-clip hit-stop sync.
2. Use the manifest's reference eye and yaw to reproduce the authoring setup in a fixture. At runtime, recompute approach and height from the actual target and capsule. Preserve current eligibility, alignment and anti-clipping behavior. Existing `EnemySocketKind` offsets are represented under `SOCKET_*` child nodes and still follow the live victim bone.
3. Keep the authored contact targets and runtime sockets distinct. The contact review took a visible plate on the rig as the brace or strike point. `authored_contacts` identifies the reference plate surface and owning bone. The original gameplay socket drives the actual variant hand solve.
4. Use contact, impact, release, and complete at the paired timestamps when evaluating the new clips. The brace reaches first on some takes. Keep the existing phase gates, damage, camera response, input restoration, ragdoll, audio and effects hooks. Asset clips themselves carry pose and metadata.
5. Gate enabling a new pair on in-engine review of live bone alignment, clearance, variant transitions, and release, especially for moving and airborne enemies, scaled bosses, different hand rigs, or interrupted execution. The contact sheets cover the authored neutral setups.

## Rebuild and review

From the repository root, Blender 5.3.1 and Python 3 with NumPy and Pillow reproduce the package:

```bash
bash scripts/milestone/rebuild.sh --samples 12
```

Set `RICOCHET_MILESTONE_OUT` to build in an isolated output directory. A single job can be reopened and rendered directly:

```bash
blender --background --factory-startup --python-exit-code 1 \
  --python scripts/milestone/build.py -- skybridge_citadel --samples 20
blender --background --factory-startup --python-exit-code 1 \
  --python scripts/milestone/contact_check.py -- --out assets/milestone
python scripts/milestone/validate.py
python scripts/milestone/sheets.py
```

The map sources include a hidden proxy collection, a marker collection, and two render cameras. The source animation files include named NLA takes. Each execution also has an aligned review scene with both rigs, a camera, and timeline markers. Unmute the take you want to inspect, with other takes muted. The staged character export process verifies the rest hierarchy and appends only the new curve data and child sockets to the stock binary.

Technical reference for [glTF 2.0 units, transforms, materials, and animations](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html).
