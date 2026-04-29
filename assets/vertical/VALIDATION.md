# Vertical combat asset validation

The playable pilot paired a ribbed pillar, maintenance landing and mantle ledge with the climb loop, chest mantle, Brute support, Swarmer step and pull, and a multi-enemy collapse scene. The pilot GLBs passed the binary and rest-path checks before the full catalog was assembled. The first-person pilot also exposed an unreadable fist silhouette, an intersecting ledge fixture and reach overshoot. The revised authoring used articulated fingers, a corrected camera fixture and reachable wrist curves. Map review found an unsupported transfer waypoint and an obstructed Foundry review camera. The corrected maps have grounded waypoints and a clear review angle.

## Export and loader checks

- **Inventory.** 1,232 appended animation takes across nine first-person/equipment rigs and 13 enemy rigs. This is 101 first-person takes per compatible rig and 323 enemy takes. The compatibility copies retain 947 inherited clips. The package also contains 20 visual/collision modules, four map layers with separate collision files, nine formation demonstrations, 46 editable Blender files and four distant meshes.
- **GLB and animation integrity.** 70 primary exports passed the package validator. The articulated glove scene and four LOD exports passed as companion files. The checks covered BIN and accessor ranges, finite vertices, UV arrays, normal lengths, key ordering, quaternion norms, exact names, durations, event bounds, loop endpoints, attachment orientation and unique node paths. All new static exports had zero degenerate triangles. Existing actor geometry was checked against its base file.
- **Compatibility.** The validator compared the inherited binary buffers, meshes, scene metadata, clip data, and original node properties and child ordering against the 22 milestone rigs. The four base map visuals matched their recorded hashes. Bevy 0.20.1's actual glTF loader registered scenes, named nodes, meshes and clips for all 75 GLBs and reported their dependencies loaded. The probe used the project's existing `scripts/milestone/bevy_load.rs` with the headless glTF animation and PBR features. [Bevy probe log](bevy_load.txt)
- **Map traversability checks.** All 24 authored route waypoints found the stated floor elevations in the composed base and overlay proxies. The point probes found at least 1.7 m of vertical clearance. These are geometric point checks at authored waypoints. Playtesting still needs swept capsules, grip reach, wall-run trajectories, tackle paths and static collision between sampled points.
- **Budgets.** The largest module is the 4,152-triangle reactor support. Shared kit textures use 512 × 512 tiles. Companion support LODs reduce triangle counts from 2,088 to 1,234 for Brute, 1,852 to 1,152 for Shieldbearer, 1,488 to 928 for Stalker, and 972 to 724 for Swarmer. They retain animation-compatible node paths. The loader probe did not measure animation CPU cost or graphics memory under sustained formation load.

Per-export measures, loop seam values and map floor probes are in [validation.json](validation.json). The [source audit](source_audit.json) records the Blender libraries inspected before production.

## Contact and visual review

The stock traversal glove was checked at 1,007 fully loaded wrist samples. The check evaluates the posed palm and finger geometry in the authored planar or tangential surface frame. The straight climb and cylindrical wrap had about 1.5 mm maximum gap and less than 0.001 mm of loaded wrist drift in the reference solve. The chest mantle showed about 13.2 mm maximum plane gap, with less than 0.001 mm of loaded drift. Across the sampled actions, the largest plane gap was 17.9 mm on ledge release. Emergency grab showed up to 10.6 mm of IK clamp and wrist drift. The evaluated reference planes showed no measured penetration at those loaded samples. This method measures contact planes at baked sample frames and does not perform a swept mesh collision check. [Contact measurements](contact_validation.json)

Rendered reviews cover wall climbing, a cylinder wrap, chest mantle, a one-hand vault, left wall run, frontal wall kick, slide entry, climb release to Meteor Slam and airborne parry. Formation scenes show a two-member support pair through larger stacks, layer transfer, top-out, partial collapse, complete collapse and Meteor Slam. Each map layer was rendered with its base arena. Reference cameras and contact axes for four pillar profiles are available in the editable scene.

- [First-person review](previews/first_person.jpg), [climb loop](previews/climb_up.mp4), [chest mantle](previews/mantle_chest.mp4)
- [Formation review](previews/formations.jpg), [support pair](previews/pair_brace.mp4), [collapse](previews/collapse_complete.mp4)
- [Map routes](previews/maps.jpg), [module kit](previews/kit.png), [pillar profiles](previews/pillar_fixtures.png)

## Open validation and integration work

- The contact variant has articulated fingers for the stock first-person gauntlets. Equipment-specific variants reuse the rigid combat mesh. Their shoulder and wrist motion exports passed technical checks. Device clearance and grip silhouettes still need in-game checks per equipment loadout.
- Planar contact results are fixture measurements. Apply runtime hand placement from actual surface hits, and validate raised lips, interior corners, cylindrical rails and moving supports. Some ledge poses still need the explicit contact correction described above.
- Formation demos are animation blockouts played by independent characters, with a close pair fitted to posed back and hip sockets. They do not simulate dynamic loads or resolve every inter-enemy mesh overlap. Validate support capacity, multi-body contact, destruction, inter-enemy clipping and ragdoll handoff in the engine.
- Map layers add a local traversal chain to each existing arena. Validate grapple speeds, wall-run and mantle thresholds, headroom for each enemy size, path reconnection and stack approach clearance with the real controller and nav queries.
- The Bevy probe verifies asset loading and registration. It does not exercise the new-state animation graph, runtime hand and foot IK, collision filtering, combat dispatch, visual LOD switches or the live Avian simulation. No engine code was part of this handoff.
- This workspace exposed an empty `.git` directory. The asset review used file inventories, generated records, original GLB comparisons and content hashes because a Git status and diff were unavailable.

See the [Antigravity integration guide](INTEGRATION.md) for state mappings, socket transforms and the runtime handoff.
