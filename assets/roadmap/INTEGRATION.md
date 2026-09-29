# Project Ricochet roadmap integration

Load [manifest.json](manifest.json) under `assets/roadmap/`. Asset IDs are stable keys and file paths are relative to the manifest. Existing dependencies with names beginning `vertical/` or `milestone/` are relative to `assets/`. The package adds opt-in assets for runtime integration in Bevy and Avian. The [coverage matrix](coverage.json) records what is available for each feature and where further art or contact validation is needed.

## Integrated gameplay

**Reactive containers.** Authored barrel slots cycle through the barrel, pressure tank and chemical cask by spawner index. Each model fits the existing cylinder while preserving its mass, launch speed, damage, respawn interval and audio. An armed vessel switches to its damaged mesh. At 8 m/s and 18 m/s the beacon uses the critical and imminent pulse rates in the manifest. Impact consumes the barrel once and produces the matching ruptured shell and fragment using the live body transform and velocity. Avian controls both pieces. They collide with the arena and expire after four seconds. The original scene remains usable when a set is unavailable or the barrel comes from an unindexed spawn.

**Optional collapse layouts.** Start a normal run with one of the following arguments. Placement checks the footprint against arena and hazard colliders, samples the supporting floor and excludes existing navigation lanes. A map with no clear candidate skips the assembly.

| Argument | Runtime behavior |
| --- | --- |
| `--roadmap-collapse=bridge` | The deck loses its optional route and grapple anchor on the first failed bearing. The remaining bearing keeps the rigid deck seated until it fails. |
| `--roadmap-collapse=machinery` | The pump and skid release together when the pier fails. |
| `--roadmap-collapse=hinged` | The casting bay deck swings around its authored axis using an Avian revolute joint with a 57° travel limit. |
| `--roadmap-collapse=partial` | The inboard deck retains the hinge with a 13° travel limit and the outboard section separates at its authored origin. |

An ordinary punch or a sufficiently strong blast damages a designated pier. A second hit breaks it. Overdrive can break it in one hit. A direct strike requires a clear ray to the damage socket. Failure swaps the pier proxy, invalidates the optional lane and cancels a grapple targeting the discarded anchor. The authored grade lanes are independent of every bearing. Test evidence is in [runtime_validation.txt](runtime_validation.txt).

**Optional rooms.** Start a normal run with `--roadmap-modules`. The current map selects one recipe from `map_variants.json`. The run seed orders positions and quarter-turn orientations. Placement aligns the room ports, checks the authored proxy and spawn volumes, and sweeps a player capsule from the entrance across the proposed installation. Existing solids, occupants, required lanes, spawns and interactives can reject a candidate. A valid candidate installs the existing scene assets, static Avian compounds and one optional return route. The gallery and rare encounter bay register their authored grapple anchors. In `--verify`, a second sweep measures the installed route and checks capsule clearance at each authored room spawn. Recipe devices, optional gate logic and encounters still need gameplay integration. [Map recipes](map_variants.json) · [Runtime results](runtime_continuation.txt)

**Grapple and enemy stacks.** The grapple can target a visible animated socket on an enemy that currently provides formation support. The tether records the dependent member and reservation generation, and resolves that same socket until the player releases the grapple or the tether pulls the support. Occlusion or a stale reservation cancels the pull. Once the tether is under tension it launches the support through the common combat path. The formation systems own the resulting edge invalidation and falling actors. This path uses the existing viewmodel grapple while the authored combination takes await runtime binding. [Runtime results](runtime_continuation.txt)

**Symbiote.** From endless wave 9 onward, an eligible non-boss wave can spend one Swarmer’s threat cost on a Symbiote. It approaches an eligible stock Brute or Stalker. The actor sweeps its body proxy before climbing to `PK_Support_UpperBack`, and the fitted clamps lock against the rigid torso. Each frame the mount uses the socket transform after host animation. The `host_boost` cue activates a 15% movement and attack damage bonus until release. An exposed-side strike, significant blast, obstruction, host stagger, host loss or expiry ends the boost and releases the independent actor to Avian. The development flag `--verify-symbiote` runs the dedicated windowed scenarios. [Runtime results](runtime_symbiote.txt)

**Parasite.** On eligible non-boss endless waves from wave 10 onward, a Parasite spends its prospective host’s threat cost. It approaches a settled stock Swarmer, Brute or Shieldbearer released by an execution, sweeps the approach and aligns six fitted pads to `PK_Support_UpperBack`. The original body holds its latched pose through frame 5. Avian checks upright clearance throughout the rise. At frame 38, the original entity resumes its stock AI with no restored armor or shield and the reanimated marker follows the animated host socket. A clear strike from the exposed side, a strong blast, a blocked rise, or host loss releases the independently simulated creature. A host can be reanimated once. The development flag `--verify-parasite` runs the dedicated scenarios. [Runtime results](runtime_parasite.txt)

The remaining sections describe the asset contracts for open rows. The [coverage matrix](coverage.json) identifies the runtime and verification work still needed for each.

## Scene, clip and physics contracts

| Field | Interpretation |
| --- | --- |
| `file`, `source` | Rigid glTF node tree and editable Blender source. Character rigs keep their named joints and animate rigid child meshes. |
| `joints`, `skeleton` | Clip compatibility keys. Use `Gltf.named_animations` and preserve hierarchy and transforms for animation target IDs. |
| `event_frames`, `events` | The same cues in source frames and seconds at 24 fps. Detect threshold crossings, including wrap, large time steps and skipped frames. Gate each gameplay event by a unique action instance. |
| `entry_pose`, `exit_pose`, `compatible_transitions`, `interruptible_frames` | Authored pose families and blend windows. Runtime conditions still select an eligible transition. Contract and machinery clips have state-specific phases. |
| `runtime_ik`, `moving_surfaces`, `sockets` | Blend animation first and solve against the live contact frame second. Follow the node’s evaluated world transform for bone-relative sockets. `position` in a socket record is a rest reference. |
| `collision`, `collision_file` | Choose physics proxies by ID. `position` and `size_m` use asset rest coordinates. A `follows` collider needs its local offset derived from the named joint’s inverse rest transform, then applied to its evaluated transform at runtime. `proxy_mesh: false` marks a metadata-only box. |
| `root_motion` | Actor trajectories, ragdoll paths, machinery release and platform collapse come from runtime physics. Reference and presentation clips can provide local pose or mechanism motion. |
| `mass_kg`, `center_of_mass` | Approximate starting values for dynamic debris and released machinery. Use dimensions, collision shapes and runtime scale when calculating inertia. |

Meter scale and right-handed glTF axes are consistent with the vertical kit. Blender `(x, y, z)` becomes `(x, z, -y)` on export. Character rigs face exported +Z at rest. The original viewmodel mounting still uses a π yaw under the camera. Preserve the current Bevy glTF settings when assigning inherited scenes or clips. Packed textures use the existing arena material approach at 128 px for most new industrial tiles. Inherited models carry their original textures.

An inherited actor export preserves named joint paths and the sequence of the original animation list. Metadata for new clips lives in the roadmap manifest and GLB extras. For inherited `pk_*` and `rc_*` clips, use the existing vertical and milestone manifests. Select an Action or solo its NLA track in Blender to edit new motion; the original glTF remains the authority for inherited clips.

## Interactive and destructible environments

Use the `family` and `state` fields to select an authored render/collision variant. A state swap preserves the asset origin. Attach debris at the departing fragment’s world transform using its stable slot and centered asset origin. Queue the visual swap, old collider removal and new collider insertion together. Remove obsolete traversal regions and notify occupants before applying any impulses. Cull transient fragments under the encounter debris budget, and preserve their own IDs while they remain visible.

| Feature | Assets and phase handoff |
| --- | --- |
| Pillars and support beams | `foundry_concrete_pier_*`, `steel_column_*`, `reactor_support_*`, `cylindrical_support_*`, `reinforced_beam_*`, and `platform_brace_*`. Choose intact, light damage, heavy damage, failure or destroyed. Use `support_top`, `damage_core` and `detached` or the concrete `debris` records. |
| Collapsible catwalk | `foundry_hinged_catwalk_*` and `roadmap_casting_bay`. `bearing_a` binds `support_top` to `support_bearing`, with `independent_landing` retaining the hinge. Invalidate `upper_lane` and `catwalk_deck` when support is removed. Spawn the detached outboard chunk or broken rail at its live transform. Both required grade routes remain available in the reference layout. |
| Fan | `foundry_axial_fan_guarded`, `_exposed`, `_failed`, `_blade`. Keep the shroud solid. Bind the active hazard to `COL_blade_hazard` and `drive_axis`. Start damage eligibility only when the exposed rotor is live. Preserve angular phase across speed changes. Spawn the blade at release and route sparks to `motor_sparks`. |
| Reactive containers | `reactive_barrel_*`, `reactive_pressure_tank_*`, `reactive_chemical_cask_*`. Use leak and explosion origins, swap to the matching ruptured mesh, and spawn the color-matched fragment. Pulse the critical/imminent indicator at runtime. Use `pressure_burst_ground_flash` as an optional effect mesh. |
| Suspended machinery | `suspended_cargo_*`, `suspended_reactor_*`, `suspended_counterweight_*`, `suspension_severed_cable`. Stabilize or sway on the `ceiling_mount`, then release the separate `payload` at the authored `detach` cue. Copy its world transform and velocities to a dynamic collider. The wreck is a settled visual state. |
| Conduits | `power_conduit_switchable`, `power_conduit_broken`, and `conduit_floor_*`. `arc_on` and `arc_off` bound the visual arc window. Resolve anode, cathode, floor and enemy effect sockets in world space. Optionally orient and scale `electrical_arc_strip` along a contact pair. |
| Breakable walls | `maintenance_partition_*`, `breakable_concrete_bulkhead_*` and their detached parts. Keep frame and sill colliders. Expose the optional route when the open variant is active and the corridor passes clearance. Use the two route sockets to connect the hidden room. |
| Press | `forge_press_operable` and `_failed`. Play `press_cycle` with warning, descent, impact, hold and retraction. Update the moving die from `ram`; use `ram_impact`, `press_bed` and the crushing volume for contacts. On a jam use `press_jam` and disable damage when the ram leaves a threatening phase. |
| Gravity | `gravity_inverter_operable` and `_failed`. Use `field_origin`, `field_direction` and `COL_gravity_field_reference`. `field_on`, `field_off` and `field_cut` signal the authored presentation. Apply low, high or directional gravity in the runtime field system. |

## Evolved enemies

Select the evolution presentation with the encounter state. Route existing AI, stagger, gore, execution and ragdoll handlers through the base archetype wherever the variant inherits its original rig. Recheck approach clearance around added armor. Keep attachment and formation actors independently addressable.

The Symbiote and Parasite review actions fit the existing rigid clamp chains to the evaluated host surfaces. The review records store fitted pad positions in the host mount frame, using the manifest axes and meter scale. The Collective review retains its independent rig roots and fits the feet and command jaws to the saddle sockets. The fitted tracks are editable contact references. [Host samples](records/evolution_review.json) · [Formation samples](records/collective.json)

| Evolution | Runtime mapping |
| --- | --- |
| Predator | `evolution_predator` inherits Stalker. Use directional `predator_wall_*` and lunge clips, and the inherited grab, pull and elevated attack family. Bind foot targets to the active wall and check the rake pads before latching. |
| Berserker | `evolution_berserker` inherits Brute. Play `rage_activate` before the enraged loop, sprint, hammer or chain. Hide `breakaway_core_guard` to show exposure. Transition through authored recovery, stagger and defeat rather than resetting the pose. |
| Symbiote | `evolution_symbiote` remains its own entity. The stock Brute and Stalker each have fitted approach-to-attach, strengthen and attached idle actions. `host_contact_profiles` records the four targets in the host socket frame. The runtime aligns `host_mount` to `PK_Support_UpperBack` and picks the fitted actions for the selected host. [Contact profiles](records/creatures.json) |
| Colossus | `evolution_colossus_support` can brace, lock, bear weight and reuse the Swarmer’s assembly, grip, collapse and recovery motions. Store member IDs and support edges independently. Treat the staged Colossus and Collective layouts as contact references. |
| Mimic | `evolution_mimic` inherits Phaser. Bind the hostile grapple socket and the new dash, parry, counter, Meteor Slam and traverse poses. Keep enemy telegraph and hit rules separate from player ability rules. |
| Guardian | `evolution_guardian` inherits Shieldbearer. Use deploy, sustain, ally signal, impact, break and recovery. Place the protection field from `shield_field_origin` and honor the guard-failure and vulnerability cues. |
| Parasite | `evolution_parasite` and `parasite_host_marker` use fitted attach, reanimate and hold tracks for the three stock hosts. The runtime uses `reanimation_start` and `host_controls_live` for the rise and AI handoff. [Contact profiles](records/creatures.json) |
| Adaptive | `evolution_adaptive` inherits Phaser. Choose an emissive plate channel for strike, velocity or field. Drive deploy, sustain, chip and expire from the temporary modifier’s active state. Retract and enable the vulnerability presentation when adaptation expires. |

## Contracts

Use terminal asset IDs `foundry_contract_terminal_blood`, `_overload`, `_containment_breach`, `_last_stand`, `_unstable_gravity` and `_no_escape`. The matching `contract_fixture_*` supplies environmental dressing. Bind text to `display_surface`, button interaction to `interact`, and the cue light to `status_light`. `activate`, `present`, `accept`, `reject`, `challenge_start`, `challenge_complete` and `shutdown` provide the state clock.

`challenge_gate_containment_breach` and `challenge_gate_no_escape` have separately moving shutter colliders. Restrict them to optional branch rooms and check clearance before locking. `contract_reward_case` opens at `latch_release`; attach the reward at `reward_origin` and enable pickup on `interact_reward`. Keep player consent, difficulty changes, healing restrictions and rewards in the runtime contract system.

## The Pursuer

`rival_pursuer` reuses Brute joint IDs and carries separate chest, pauldrons, exposed drive, tether launcher and armor release sockets. Store appearance flags in the current run and reapply them on entry. Compose armor toggles per mesh node so an exposed chest can coexist with missing shoulder armor and compromised equipment. `pursuer_armor_fragment` supplies a detached pauldron. `rival_pursuer_lod` preserves the nodes and reduces geometry; keep animation handles from the main actor.

Use `pursuer_entrance`, `pursuer_stalk` and `pursuer_sprint` at encounter start. Select traversal, counters, directional attacks and injury poses on the current movement state. Anchor `pursuer_tether_muzzle` at the animated left wrist. Early defeats can use `pursuer_defeat` immediately. `pursuer_retreat` is an optional transition selected by gameplay and retains damage on re-entry.

## Physics combinations

Load the stock-player extension `player_combination_gauntlets` and the Swarmers’ reaction extension `enemy_combination_swarmer`. Keep the current first-person rig transform. Drive contacts and impulses through the established physics pipelines. Evaluate motion interruption before spawning secondary events.

| Combination | Motion and event mapping |
| --- | --- |
| Wall jump + Meteor Slam | `combo_wall_jump_meteor_left/right`. Keep the wall foot reference through `wall_foot_push`, release surface contact, then apply the slam at the runtime hit. |
| Grapple + stack | `combo_grapple_support_pull`, `combo_stack_support_disrupted_*`, `combo_stack_fall_transition_*`. Resolve the actual member/socket, break the corresponding support edge, and preserve the other members’ own clip and physics state. |
| Parry + dash | `combo_parry_dash_left/right`. Resolve parry on frame 3, redirect only after accepted contact, then use the dash and counter cues. |
| Glory kill + grapple | `combo_execution_grapple_followthrough` starts at the stock Swarmer jaw-rip exit pose. Use the existing execution contact and release first, then select the corpse socket and transfer it to physics at `corpse_release`. |
| Wall run + melee | `combo_wall_run_melee_left/right`. Carry side and wall velocity into the strike and clear wall IK at `wall_release`. |
| Meteor Slam + debris | `combo_meteor_debris` and `combo_debris_knockback_*`. Record the primary impact separately from secondary fragments and reactions. Resolve each physics impact in the runtime contact system. |
| Enemy collision + electricity | `combo_electrical_stagger_*`, `combo_electrical_ragdoll_*`. Attach the arc at `electric_contact`, use the live hazard/socket, and hand the actor to ragdoll at its event. |

## Bosses

| Boss | Required decisions in the runtime |
| --- | --- |
| The Collective | Instantiate `boss_collective_command` and individual `evolution_colossus_support` members from the review formation recipe. Establish edges when both support contacts are aligned. Drop unsupported components, retain the command unit and ask eligible independent members to rebuild. Keep command vulnerability and load-bearing collapse independent of death. |
| The Leviathan | `boss_leviathan` supplies left/right rung chains and mantle decks on animated carapace bones. Transform grips, normals, body clearance and foot support into the current carapace pose on every update. Recompute reach or release on `hard_shake`, loss of armor or defeat. Use `heart_weak_point` during exposure. The Blender climbing review has sampled contact error results. |
| The Hunter | `boss_hunter` and `arena_hunter_vertical`. Choose pursuit, climb, mantle and selected grapple moves from actual clear paths. The vertical room exposes three elevated platforms, ladder regions and six grapple anchors. |
| The Reactor | `boss_reactor`, `reactor_interlock_fragment`, and the inverter, conduit and press assets. Link phase cues to arena hazard states. Expose the weak point at `vulnerability_open` and keep detached interlocks independent. |
| The Reflection | `boss_reflection` uses hostile dash, grapple, counter, parry, climb and slam takes with its own telegraphs. Use its boss-state timings and view references in place of the player input clock. |
| The Architect | `boss_architect` plus `architect_arena_wall`, `_platform`, `_bridge`, `_pillar` and `_barrier`. Check configuration and clearance before moving a part. Update solids and navigation as a state transaction at `anchor_settled`. The animation references supply intent and cue timing. |

The Leviathan's `damage_variants` preserve the rig and remove only the breached side's climb route and proxies. The wreck and shell fragment are independent assets. The Reactor's `wreck_swap_event` identifies the settle cue for its static wreck. The Architect devices map to `damaged_asset` records with remnant colliders and disabled traversal. For an interrupted swap, retain the currently evaluated pose until the new proxy and any route updates can be applied together.

## Modular maps and replay

Room prefabs use the `service3x330` 3.00 m by 3.30 m port profile. Match opposed orientations and overlap port clearance volumes before committing a layout. Use the documented spawn and hazard mounts to keep required lanes clear. Select a map variant after checking the referenced path, route ownership and existing map clearance. The `run_*` assets are additive modules. Optional gates, alternate rooms and environmental conditions remain independent of the four handcrafted arenas. [Map variants](map_variants.json)

`replay_player_body` carries the third-person rig and its current timing references. Retain the first-person graph for live input and sample the third-person clip at the aligned playback position. Resolve `device_mount_L/R`, palm, foot, gaze and grapple sockets through the evaluated rig. Apply replay IK and ragdoll tracks from recorded snapshots where required. [Replay presentation state](replay_state.json) describes stable playback, attachment, visibility, damage and effect keys. Capture lived transforms and state changes for dynamically supported, detached or physics-driven objects. Use the saved Blender camera presets for reference framing, with camera ownership in the replay system.

Each `replay_gear_*` export contains two independently mountable nodes. Its `replay_mounts` records identify the target wrist socket and the stock meshes to hide. Reparent each equipment node with an identity local transform. The full-body execution takes retain the event clock of all 14 staged pairs. `contact_frame_max_wrist_error_m` measures the retarget against the first-person wrist path during the contact interval. The corresponding corpse-grapple takes map back to the same pair IDs through `execution_pair`.

Profile asset loading, animation updates and the number of active colliders under representative horde and replay conditions. The measured Blender and asset-loader results are in [VALIDATION.md](VALIDATION.md).
