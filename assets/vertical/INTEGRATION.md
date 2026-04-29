# Project Ricochet vertical combat handoff

This package is an opt-in asset layer for Bevy 0.20.1 and Avian 0.8.0. The asset paths in [manifest.json](manifest.json) are relative to this directory. Paths beginning with `milestone/` are relative to the game's `assets/` root. The shipping asset selectors, controller, enemy AI, physics, and execution dispatch still live in Rust.

## Source audit

The [Blender library inventory](source_audit.json) records 79 source and art-review libraries and 2,048 Action entries, including repeated Action names across source files. Character builders live at the repository root. The existing environment and animation build code is under `scripts/milestone/`. The audit and build used the installed Blender 5.3.1.

| Existing area | Contract used by this package |
| --- | --- |
| First person | `view_root → shoulder_L/R → elbow_L/R → wrist_L/R`. The stock left wrist carries `grapple_hatch`. Five device viewmodels and three mod viewmodels share the same joint pattern and keep their additional joints. Traversal clips were solved per rig. The reference left and right labels follow the existing bone names. |
| Enemy roster | All 13 shipped rigs use rigid node animation. Their proportions, mesh nodes, legacy clips, and `SOCKET_*` attachment paths were the base of each export. Hover cores, mechanical legs, blades, and utility appendages have different traversal eligibility. |
| Movement and combat | The existing clips include dashes, punches, parry, grapple, Meteor Slam, reactions, and ragdoll entry. Parkour assets add `pk_` keys. For follow-up combat, blend into the currently selected weapon or ability clip and keep gameplay events on their existing clock. |
| Glory kills | The previous 14 synchronized player/victim pairs remain available under `milestone/executions/`. Elevated and airborne parkour entries lead into the existing eligibility, alignment, contact and variant selection in `src/glory_kill.rs`. |
| Sunken Foundry | The new casting approach uses the grade lane beside the sink and rejoins the eastern casting balcony. Existing balcony ramps supply the return path. |
| Twin Crater Yard | The service approach rises from the south service yard to the east overlook. The sumps, pump spine, and existing access ramps remain the lower combat routes. |
| Skybridge Citadel | The registration approach rises from the open forecourt to the registration bridge. Existing side ramps and the underpass provide exits. |
| Pillar Colosseum | The induction approach uses the shoulder of the reactor pit and rejoins the northeastern capacitor terrace. The pit, core service arms, and terrace access remain part of the route network. |

See the existing milestone manifest for full encounter, light, route, surface, legacy execution and spawn records. [Milestone integration](../milestone/INTEGRATION.md)

## Load and apply the assets

1. Load `vertical/actors/<id>.glb` under the same scene parent as the current milestone actor. Use `Gltf.named_animations` to bind `pk_*` by name. Existing joint paths, roots, indexed legacy clips, meshes and original materials remain compatible in these copies. Keep the existing glTF coordinate settings so Bevy derives the same animation target paths. The raw first-person rig reaches toward asset +Z. Preserve the existing pi-radian Y rotation on the viewmodel entity in `src/player.rs` so it reaches toward camera -Z. Apply that same parent basis to the authored first-person contact references.
2. Bind the supplied actions into the existing per-actor animation graph. Loops use the exact reported duration and a wrapped phase. Select the matching hand or side by the named bone. Animation time is in seconds, evaluated from frame zero at 24 fps.
3. Use the optional `player_gauntlets_contact.glb` as a traversal-only viewmodel visual at the existing camera origin. It has jointed fingers and the matching `pk_` clips for the stock gauntlets. Trade visibility and transfer the traversal pose at state boundaries. Keep the combat graph on the original viewmodel, including the grapple emitter, combat gear, and execution rig. The other eight viewmodels retain their existing rigid fist and equipment geometry.
4. Use `actors/lod/<id>.glb` for distant supporting enemies. They share the same joint paths and are mesh-only exports. Resolve the animation handles from the matching full GLB. Keep one live rig per enemy. For distant agents, use the stable support pose or an update-rate budget based on visibility. The close-up clips remain available at all levels.

### State mapping

| Runtime state | Clip keys following the `pk_` prefix |
| --- | --- |
| Wall attach and hang | `surface_approach`, `grip_left`, `grip_right`, `attach_both`, `hang`, `hang_one_handed` |
| Surface travel | `climb_up/down/left/right`, `reach_higher`, `reposition_hands`, `climb_pull`, `corner_external/internal` |
| Pillar travel | `pillar_front`, `pillar_alternate`, `pillar_lateral`, `pillar_cylinder`, `pillar_next_face`, `pillar_top_reach`, `pillar_top_out`, `pillar_launch` |
| Ledge and top-out | `mantle_low/waist/chest`, `ledge_overhead`, `hang_to_mantle`, `running_mantle`, `sprinting_mantle`, `airborne_ledge`, `falling_ledge_recovery`, `sideways_ledge`, `one_handed_ledge`, `grapple_to_ledge`, `dash_to_ledge`, `ledge_release` |
| Vault | `vault_low/running/sprinting/one_handed/two_handed/directional`, `vault_to_air`, `vault_to_land` |
| Wall run and wall jump | `wall_run_left/right_entry`, `wall_run_left/right`, `wall_run_accelerate/release/jump`, `wall_run_to_grapple/mantle/dash`, `wall_kick_front/left/right`, `wall_jump_backward/upward/directional/recovery` |
| Slide, fall and landing | `slide_entry/hold/left/right/recovery`, `slide_to_jump/attack`, `air_speed/adjust_left/adjust_right/fall/controlled_descent`, `land_light/heavy/momentum`, `land_to_sprint/attack` |
| Traversal combat | `pillar_launch_attack`, `climb_to_meteor`, `wall_run_to_meteor`, `wall_jump_melee`, `grapple_air/hang`, `grapple_to_climb/mantle`, `climb_to_dash`, `air_parry`, `air_melee_left/right`, `hang_guard_right`, `elevated_glory_entry`, `air_glory_entry` |
| Recovery | `grip_fail`, `climb_release`, `fall_away`, `jump_away`, `emergency_grab`, `missed_grip_recovery`, `traversal_interrupt` |

The manifest contains the exact names. A slash in this table denotes variants. `entry_pose`, `exit_pose`, and `compatible_transitions` describe pose families. Validate the candidate using current velocity, side, load state, and environmental reach before a graph transition. Select the mirrored state or mirror the runtime contact frame for opposite leads where only one key exists. Keep armed side, wall side, and contact side as separate values.

## Events and movement ownership

- `events` in the JSON and optional GLB extras are the authored event times. Grip, release, foot placement, grapple launch, impact, parry, and ragdoll handoff are present when applicable. The Blender Actions store `events_seconds`. Source markers are review references. Read the sidecar in Bevy and detect threshold crossings, including loop wrap and large frame steps.
- `hand_phases_frames` gives consecutive approach, grip, support, reposition and release ranges on the reference clock. A support phase ending at the clip boundary transfers only if the incoming pose and physical grip are still valid. Treat `interruptible_frames` as preferred release or blend windows. Game interruptions can still break contact on any frame with a short weight ramp.
- `reference_eye_track` and `reference_eye_yaw_rad` show the reference displacement used to stage FP motion. The actor's movement and camera remain driven by gameplay. The rig's animated root contains local posture only. Capsule sweeps determine attainable displacement and clearance. Preserve approach velocity or project it onto the wall tangent as the move allows, and drive viewmodel clip speed from actual motion within a tested band.
- Contact action keys describe visual intent. Grapple, melee, parry, Meteor Slam and glory kill systems retain authority for target selection, hit resolution, and cooldowns. A combat interruption clears all abandoned contact handles.

## Geometry and runtime IK

Blender `(x, y, z)` in meters exports to glTF `(x, z, -y)`. The exported convention is right-handed with +Y up. Map layers use the base arena root and marker positions in map space. Kit surface metadata is module-local. A map instance adds its `origin` to these points. Collision descriptor positions are in the layer's space. Socket translations, normals and rotations are bone-local in exported axes. Quaternion arrays use XYZW. Transform normals with the normal matrix and normalize them. Keep visual, collision, route marker, and anchor transforms together when placing a layer.

1. Find the surface and a stable anchor from the module's finite region and the live collision shape. For a cylinder use the projected radial normal, height range and angular travel. For rectangular surfaces keep the current face ID and test the adjacent face before putting the second hand across a corner. Reserve grip spans and reject contact that would exceed either arm's reach.
2. For a ledge, resolve the top surface and exposed edge together. Use `ledge` and `mantle_target` as seed positions. Sweep the body corridor to the mantle target and verify landing support. Use `vault_bounds` to test the across-obstacle capsule path. Hands approach before the pull starts. Move the body through the pull and over the lip only after the designated hand is planted.
3. Take the outward normal and grip tangent at the hit. Construct the palm frame from both, with stable tangent selection near vertical and curved surfaces. Offset the runtime wrist along the normal using `wrist_to_contact_m`. In the hand hierarchy, `PK_Palm_*` marks the palm reference and `PK_Wrist_*` the wrist. `PK_ElbowPole_*` provides the authored bend side. Values in `grip_references` contain reference points and wrist orientations for the authored phase. Keep the solved palm in front of the surface, curl around supported edges, and check armor clearance as well as the palm plane.
4. On grip, store an anchor in surface-local space and move it with the surface transform each tick. Evaluate the clip first, solve current wrist, elbow pole and forearm orientation second, and apply finger curl last. Ramp IK weights at approach and release. Preserve the grip on the supporting side while the other hand repositions. Blend or retarget an off-hand action while keeping the loaded hand planted.
5. Use `PK_FootReference_*` and the foot event windows as body placement references for wall contact, kick and landing. The first-person art covers the arms. The feet apply to the capsule or any future body rig. A two-hand solution must agree with body clearance and both arm reach cones. On solver failure use the release or missed-grip clip and keep control responsive.

## Enemy pursuit and formation

Use `pk_elevated_approach`, `pk_look_up`, `pk_reach_up`, `pk_climb_attempt`, `pk_ledge_grab`, `pk_platform_pull`, `pk_elevated_jump/land/fall`, `pk_climb_fail`, `pk_air_impact`, `pk_attack_above/after_climb`, and `pk_climb_to_combat` as the corresponding pose actions. Read each row's `runtime_mode` and contact chains. An unsuitable ledge-grab action maps to an aerial reach or launch on the hover and non-gripping archetypes.

| Archetype | Formation role |
| --- | --- |
| Swarmer | Fast climber, light support, or upper attacker. Prefer Brute, Stalker or Shieldbearer supports. |
| Stalker | Hook and climb with scythe-side contact. Prefer heavy supports and keep weapon collision clear of the load-bearing surface. |
| Brute | Primary support and slow surface climber. Another Brute is the candidate for a shared climb. Runtime capacity and actual reachable footing decide eligibility. |
| Shieldbearer | Support and brace with shield equipment clearance. Formation climbing disabled. |
| Orb, Siphon, Cryo Archon | Aerial traversal and elevated attacks follow their own run-time locomotion. |
| Mortar, Splitter, Phaser, Iron Warden, Apex Colossus, Overlord | Use their per-archetype elevated approach and attack motions. Choose jumps and steps only where the runtime locomotion profile permits them. The rig metadata leaves formation membership disabled. |

Use a directed support graph of independent actors. In the approach state, reserve an eligible support slot by ID, parent entity and generation. Choose a lower pose from `pk_brace_wall`, `pk_support_crouch/load/hold/shift/balance`. Choose an ascending pose from `pk_stack_grab/place_hands/step_on/pull/over_shoulders/layer_transition/platform_exit`. The upper actor can reach, lunge, jump or attack using the matching `pk_upper_*` clip. Only promote a climber after it owns the next support. Reject support cycles and overcapacity assignments.

Resolve `PK_Support_*` each tick from the live bone transform and `usable_dimensions_m`. Match `kind` and `compatible_states` to the climbing action. Re-evaluate both hands and leading foot after lower-layer motion, and preserve independent actor transforms. Reserve a clear footing and release the old reservation after the new contact takes over. Use feet and shoulders as distinct sockets. The demonstrators include a mesh-sampled back and hip reference solve for the nearest climbing actor.

Apply animation-driven support while stable. Query sensor/contact layers for anchoring and keep the normal world collision layer active. Temporarily filter only tested support pair collisions that fight the contact pose solver. Preserve enemy damage queries, parries, Meteor Slam impulses, and collisions with non-participating actors. Lift the filter when support ends, including during despawn and interruption.

On support removal, release dependent contacts in layer order. Choose a stumble or partial collapse while another support remains. Fully unsupported actors use `pk_collapse_full`, `pk_collapse_fall_low/high`, `pk_collapse_collision`, or `pk_collapse_ragdoll` as appropriate. At `ragdoll_handoff`, capture live bone transforms and linear/angular velocities for the existing ragdoll simulation. A strong gameplay impact may hand off sooner. Use normal combat collision filters once falling. On a nonlethal fall, choose a supported recovery pose before rejoining combat. Keep a fallback to ordinary ground navigation in every approach, failure and recovery state.

## Map registration

Load the existing map and collider first, then add the named `maps/` and `collision/` layer scenes together under the same root. The overlay GLBs contain the added geometry and marker transforms. The editable Blender files contain the existing scene and the new collections. Parse each module's surfaces, climb height ranges, ledge positions, top-out, clearance and stacking regions. Register `PK_Grapple_Transfer` as the local transfer anchor and use the base map's available grapple and ramp routes to rejoin the main arena. Give enemies graph routes from grade to the approach zone, then from the upper landing to the ordinary nav representation. Treat the elevated positions as temporary combat routes with ramps, stack approaches and drops.

Collision files use named fixed cuboids and simplified trimeshes. Use cylinder metadata for grip normals and the proxy mesh for world contact. Hand clearance and capsule sweep still need live validation at geometry seams, corners, ramp joins and in enemy stacks. Enable one map layer at a time during integration.

## Reproduce

Run the pilot in a separate destination, then build the full package from the repository root. Use Blender 5.3.1 and Python with NumPy for the asset build and validation. Pillow and FFmpeg generate the optional contact sheets and MP4s.

```bash
RICOCHET_VERTICAL_OUT=/tmp/ricochet-vertical-pilot bash scripts/vertical/rebuild.sh pilot --previews
bash scripts/vertical/rebuild.sh full --previews --sequence
python -B scripts/vertical/previews.py --out assets/vertical
```

Use `build.py --stage full --job <asset-id> --out assets/vertical` in Blender to rebuild a character. The batch jobs are `kit`, `maps`, `demos`, `actors`, and `viewmodels`. Run the `manifest` job afterward to assemble the per-asset records. In Blender, solo a new named NLA track to inspect a single take at frame zero. The source review scenes include the exact camera fixture or the independent enemy scene bindings. See the validation report for what was measured and the remaining integration risks. [Validation report](VALIDATION.md)
