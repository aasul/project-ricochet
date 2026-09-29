# Project Ricochet roadmap validation

## Parasite reanimation

Closed `parasite`. The live matrix has **20 complete and 20 partial rows**. The strict gate exits 1 for the 20 open rows. [Coverage matrix](coverage.json) · [Strict gate output](coverage_gate.txt)

Blender 5.3.1 rebuilt the creatures batch. The Parasite source and model gained nine stock-host actions, with six target pads per host. The largest sampled gap in the authored locked tracks was 2.218 mm. The existing collision GLB matched byte for byte. The asset validator passed 167 of 167 model records across 34 review scenes and 359 clips. Blender reimported all 319 GLBs and read all 201 editable libraries. [Contact profiles](records/creatures.json) · [Editable source](source/evolution_parasite.blend) · [Reimport results](reimport.json)

The dedicated Bevy and Avian verifier passed five windowed scenarios. A player execution released the original stock Swarmer, Brute or Shieldbearer into the debris pool and the harness seated the defeated body in a clear lane. The actor spent the host’s threat cost and retained the latched pose before frame 5. Stock AI resumed on the same entity at 1.594 s, the first sampled step after the frame-38 cue at 1.583 s. Each reanimated host moved under stock AI. The largest sampled gap at its six pad targets was 2.1 mm across the final installed runs. A strike and an obstruction before control left their hosts as corpses. An exposed-side strike after control returned each moving host to an uncontrolled corpse. The independent Parasite traveled over 0.10 m in each release check. The Symbiote regression verifier also passed all five scenarios. Two fresh-profile runs against the installed assets passed all five Parasite cases after the harness learned to retry a rejected execution approach. An earlier installed run timed out before the Shieldbearer execution started. [Runtime results](runtime_parasite.txt)

Locked offline Cargo check, build, Clippy and all 40 tests passed. The relevant Rust modules passed targeted rustfmt. Repository-wide formatting still reports the same 24 files. The legacy GLB verifier passed 50 of 50 exports at 24 FPS. [Runtime results](runtime_parasite.txt)

Both final full windowed runs passed 17 of 18 gates. All four module recipes reported clear routes and spawn volumes. Gate 17 reproduced the untouched binary’s `staged_gk=false` with matching diagnostics. Earlier runs reported intermittent teardown failures at Gates 10, 11, 16 and 18. The previous Symbiote build with its original assets also reported the Gate 11 failure. The Gate 10 diagnostic identified an ambient particle created with the old run ID. Reordering ambient particle updates after the run reset removed that race. All four teardown gates passed in both final runs. [Full run comparison](runtime_parasite.txt)

## Symbiote encounter

Closed `symbiote`. The live matrix advanced to **19 complete and 21 partial rows**. The strict asset gate exits 1 for those 21 partial rows. [Coverage matrix](coverage.json) · [Strict gate output](coverage_gate.txt)

The five windowed Symbiote scenarios checked normal threat-budget entry, moving Brute and Stalker mounts, boost activation, a strike to the exposed side, a physical obstruction during attachment, stagger before grip and removal of a boosted host. The creature lost its boost during release, and its independent Avian body moved at least 0.10 m in each release scenario. [Runtime results](runtime_symbiote.txt)

The `creatures` batch rebuilt on Blender 5.3.1. Six fitted actions were added to the editable Symbiote source and exported model. The collision GLB matched the starting asset byte for byte. The asset validator checked all 167 model records and the stock-host contact profiles. Blender reimported all 319 GLBs, including all 15 Symbiote actions, and read all 201 editable source libraries. [Contact profiles](records/creatures.json) · [Reimport results](reimport.json)

Locked offline Rust check, build, Clippy and all 40 tests passed. The touched entry points and Symbiote modules passed targeted formatting. The repository-wide format check still reports differences in 24 files. The original 50 GLBs passed the legacy verifier at 24 FPS. [Runtime results](runtime_symbiote.txt)

The previous build and the final build both passed 17 of 18 full windowed gates. Gate 17 reproduced `staged_gk=false` with matching diagnostics. Earlier pre-defer runs reported a teardown leak at Gate 10 and varying Act II and Act III failures at Gate 16. The final build defers Symbiote asset loading until the player enters endless mode, and both gates passed on the final run. [Full run comparison](runtime_symbiote.txt)

## Host contacts and room placement

The matrix started and ended the host contact and room placement pass at **18 complete and 22 partial**. Six rows gained evidence. The table records their status at the end of that pass.

| Row | Observed result | Remaining acceptance |
| --- | --- | --- |
| `symbiote` | Maximum sampled Brute and Predator clamp gaps went from 162.167 mm and 141.972 mm to below the 0.001 mm reporting resolution. [Host poses](records/evolution_review.json) | Validate the live host constraint, boost and forced release on defeated or invalid hosts. |
| `parasite` | The Brute, Shieldbearer and Swarmer corpse studies reduced the worst sampled gap from 249.084 mm to 0.001 mm. The fitted action retains `reanimation_start` at frame 5 and `host_controls_live` at frame 38. [Corpse study](source/reviews/parasite_corpse_host_contacts.blend) | Verify mounting, interruption and the control handoff against actual defeated bodies. |
| `colossus`, `collective` | In the editable locked contact scene, the worst sampled foot gap went from 78.355 mm to below the reporting resolution. The largest jaw gap went from 460.599 mm to 0.001 mm. The fit retains independent actor roots and uses the existing joint lengths. [Formation study](source/reviews/collective_locked_contacts.blend) · [Samples](records/collective.json) | Live member attachment, attack clearance, load loss, ragdoll and rebuild during the encounter. |
| `grapple_stack` | The Bevy and Avian scenario moved a grapple socket, occluded it with an arena collider, then replaced its reservation. The original generation became invalid and the blocked ray left the edge intact. The production path can launch an eligible support after tether tension. [Runtime results](runtime_continuation.txt) | Live camera confirmation of the combination takes and an end-to-end pull, member separation and ragdoll scenario. |
| `procedural_variation` | All four recipes installed in windowed runs with `route_clear=true spawn_clear=true`. The headless scenario rejected a blocked entrance and an overlap with a required lane, then swept the installed route using the normal player capsule. Three spawn sockets were moved clear of manifolds. [Runtime results](runtime_continuation.txt) | Optional gates, device conditions, encounter activation and route checks through their state changes. |

| Verification | Observed result |
| --- | --- |
| Blender rebuilds | `collective`, `evolution_review` and `modules` rebuilt on Blender 5.3.1. The three moved module sockets changed their editable sources and model GLBs. Their collision proxies were identical. |
| Asset and source checks | Asset validator passed 167 of 167 model records across 34 review scenes. Blender reimported 319 of 319 GLBs and read all 201 editable libraries. The legacy check passed 50 of 50 GLBs at 24 FPS. Roadmap Python and shell syntax checks passed. [Reimport results](reimport.json) |
| Rust | Locked offline check, build, Clippy and all 40 tests passed. Clippy reports existing warnings. Repository-wide formatting still reports differences in the same 24 files as the starting tree. The new room module and updated roadmap entry points pass targeted formatting. The live checkout has no Git metadata, so the change review used a file comparison. [Runtime results](runtime_continuation.txt) |
| Windowed verification | The untouched binary and the updated build each passed 17 of 18 gates. Gate 17 reported `staged_gk=false` with identical diagnostic fields. The updated build reported `route_clear=true spawn_clear=true` on the four authored maps. [Runtime results](runtime_continuation.txt) |
| Strict asset gate | `python3 scripts/roadmap/validate.py --require-complete` exits 1 while 22 rows remain partial. [Strict gate](coverage_gate.txt) |

The boss phase and wreck assets, moving-surface IK, dedicated evolution and rival encounters, remaining combination cinematics and replay reconstruction still require the runtime work specified in their matrix entries. The fitted review poses and windowed verifier are automated evidence.

## Previous continuation

The live matrix began this pass with 15 complete and 25 partial rows. Three rows passed their listed checks. The current matrix has **18 complete and 22 partial rows**. The strict coverage gate remains open. [Coverage matrix](coverage.json) · [Strict gate output](coverage_gate.txt)

## Rows closed in this pass

| Row | Verification and evidence |
| --- | --- |
| `collapsible_platforms` | Blender rebuilt the original catwalk, an inboard section and both alternate assemblies. The asset validator checked bearing alignment within 1 mm. Bevy and Avian scenarios rejected an occluded strike, kept a damaged bearing active, cancelled an existing grapple on failure, released the bridge after the last bearing failed, and swept both alternate layouts' grade bypasses after settlement. Separate tests checked retained pivots during full and partial catwalk collapse and the independent outboard body. [Runtime results](runtime_validation.txt) · [Bridge](source/reviews/bridge_support_collapse.blend) · [Machinery collapse](source/reviews/machinery_support_collapse.blend) |
| `explosive_containers` | The headless scenario loaded all three vessel sets, checked normal, damaged and warning visibility, and launched one barrel against a physical wall. Its blast armed and launched two neighboring vessels. The scenario observed one detonation per vessel, the established 11 m blast and 52 m/s launch parameters, all three 18-second respawn slots, and expiry of all six debris bodies. [Runtime results](runtime_validation.txt) · [Warning source](source/reactive_warning_beacon.blend) |
| `cinematic_scenes` | The scene pairs a full-body player and Brute execution with two Swarmer reactions. The execution tracks use a shared timeline with contact at frame 14, impact at 22, release at 27 and completion at 33. Inspected the contact, impact, release and final renders. `ffprobe` reported H.264, 640×384, 27 sampled frames and 2.25 seconds. The verification applies to the Blender cinematic. [Editable scene](source/reviews/synchronized_glory_kill.blend) · [Preview](previews/synchronized_glory_kill.mp4) |

## Checks run

| Check | Observed result |
| --- | --- |
| Affected Blender rebuilds | `structures`, `environment`, `collapse_layouts`, `evolutions`, `collective`, `evolution_review`, `combinations`, `leviathan`, `bosses_roadmap`, `pursuer`, `player_body`, `player_equipment` and `cinematics` ran under Blender 5.3.1. The cinematic motion preview was rendered separately. |
| Asset validator | 167 of 167 model records validated. The manifest contains 152 collision exports, 344 new named clips and 34 review scenes. [Manifest](manifest.json) · [Machine-readable results](validation.json) |
| Blender reimport and editable sources | 319 of 319 model and collision GLBs reimported with their expected actions. Blender read the scene and object inventory of all 201 editable libraries. [Reimport results](reimport.json) |
| Bevy asset loader | 319 of 319 model and collision GLBs loaded with dependencies in batches of up to 20 on Bevy 0.20.1. [Asset load output](bevy_load.txt) |
| Legacy export and script checks | `verify_glbs.py` passed 50 of 50 original exports at 24 fps. Python bytecode compilation and the shell syntax check passed. |
| Rust build, lint and tests | `cargo check --locked --offline` and `cargo build --locked --offline` passed. `cargo test --locked --offline` passed all 38 tests, including four roadmap scenarios. `cargo clippy --locked --offline --all-targets` exited successfully with existing warnings. [Runtime results](runtime_validation.txt) |
| Rust formatting and diff | The new Rust modules and `main.rs` passed targeted `rustfmt --check`. The repository-wide `cargo fmt --check` reported existing formatting differences on both the starting tree and the final tree. A file comparison checked the scoped diff because the source checkout's `.git` directory was empty. |
| Windowed Bevy verification | Both the bridge and partial-catwalk builds passed 17 of 18 existing gates using an isolated profile. Gate 17 reported `staged_gk=false`. The untouched game binary reproduced Gate 17 with the same reported checks. The final run installed the partial-catwalk assembly in eligible arena layouts. [Runtime results](runtime_validation.txt) |

## Evidence from rows still open

- The Collective review records gaps up to 78 mm at the member feet and 461 mm at the command jaws. The positions identify where the formation needs alignment before runtime attack and rebuild testing. [Formation samples](records/collective.json)
- The full-body execution retargets use the 14 staged first-person tracks. The largest sampled wrist deviation over a staged contact interval is 80.5 mm. The alternate devices have editable mounted reference scenes. Live replay reconstruction, equipment articulation, contact clearance and LOD still require validation. [Retarget records](records/player_body.json) · [Mounted equipment](source/reviews/replay_alternate_equipment.blend)
- The Leviathan breach and wreck states, Reactor wreck and shutdown reference, and five Architect remnant states passed export, package and import checks. Their live encounter phases, moving-surface contact and route changes remain open. [Leviathan records](records/leviathan.json) · [Boss records](records/bosses_roadmap.json)
- The four handcrafted map exports and audio were preserved. The windowed verification reported the baseline 150-enemy stress gate passing. The modular placement recipes and replay overhead have no new runtime performance measurement in this pass. [Integration guide](INTEGRATION.md) · [Remaining items by row](coverage.json)
