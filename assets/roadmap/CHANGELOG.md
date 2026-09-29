# Roadmap asset changelog

## Parasite reanimation

Added nine fitted actions to the Parasite Blender source and model. An endless-wave Parasite can mount a defeated Swarmer, Brute or Shieldbearer, bring its original body upright and hand it back to stock AI at the authored cue. A blocked rise or exposed-side strike can break the mount. The Parasite then becomes an independent Avian body. Moved ambient mote updates after run resets to prevent a deferred spawn carrying the previous run ID. [Runtime results](runtime_parasite.txt)

## Symbiote encounter

Added six fitted stock-host actions to the Symbiote source and GLB. Integrated the independent creature into the endless wave budget, with a live moving mount, cue-controlled host boost, exposed-side counterplay and a dynamic release when the host or contact becomes invalid. The dedicated windowed scenarios exercised both host archetypes, obstruction, stagger and removal of a boosted host. [Runtime results](runtime_symbiote.txt)

## Host contacts and optional rooms

| Batch | Added or changed |
| --- | --- |
| Host and formation fitting | Baked fitted clamp actions for two live-host studies and three corpse-host studies. Fitted the Collective's command jaws and upper members' feet using the existing rigid joints. Preserved the authored cue times and recorded before and after contact measurements. |
| Modular rooms | Moved three spawn sockets clear of manifold colliders and rebuilt their editable sources and model GLBs. Added opt-in seeded placement with live Avian footprint, route and spawn checks on the four authored maps. |
| Grapple | Added live formation socket targeting, tether generation checks, interruption on occlusion and a bounded pull through the existing launch path. |
| Coverage | Updated the evidence for six open rows. The matrix remains at 18 complete and 22 partial rows. [Validation report](VALIDATION.md) |

## Roadmap continuation

| Batch | Added or changed |
| --- | --- |
| Collapse and ordnance | Added two editable collapse installations and the retained inboard deck. Integrated bearing damage, grapple invalidation, hinged and detached releases, and reactive vessel warnings and fragments in Bevy and Avian. |
| Boss variants | Added left/right Leviathan breaches, shell debris and animated wreck, a Reactor wreck and staged shutdown, and damaged geometry and proxies for every Architect device. Added Reflection wall loops and combination transitions. |
| Evolution and rival art | Added bilateral Mimic wall loops, Colossus stride and heavy attack, measured Collective and host review scenes, and a packed Pursuer scar-mask. |
| Equipment and execution | Fitted eight alternate devices to the third-person wrist sockets. Retargeted the 14 staged execution pairs and authored their matching corpse-grapple follow-throughs. Added a synchronized Brute execution cinematic with two reacting Swarmers. |
| Validation and scope | Closed `collapsible_platforms`, `explosive_containers` and `cinematic_scenes`. Recorded the outstanding acceptance items for the other 22 rows. [Validation report](VALIDATION.md) |

## Initial Blender package

| Production batch | Added or changed |
| --- | --- |
| Representative casting bay | Authored an independently fracturable concrete pier, a hinged catwalk, an axial fan, a Berserker variant, the Blood terminal and a standalone bay. The bay has an optional upper route and two permanent grade routes. |
| Structural and electrical interactions | Added five structural families, closed and broken partitions, independently centered fragments, liquid and pressure vessels, suspended machinery, conductive floor plates, conduits, a crushing press and a gravity inverter. Captured visual states and reference motion. |
| Evolutions and contracts | Added the eight evolution packages, six contract terminals and glyphs, six fixtures, two articulated chamber gates and a shared reward case. Added source scenes for the roster, attached entities and the Colossus formation. |
| Ability combinations | Added the player gauntlet and Swarmer reaction extensions, including bilateral carry, impact and ragdoll reactions. The stock jaw-rip follow-through begins from the authored execution exit pose. |
| Bosses | Added the six boss assets. The Collective uses independent actor slots and support edges. The Leviathan exposes bone-relative climb sockets and an evaluated, mounted full-body reference. The Hunter includes a vertical arena. The Architect includes five independently movable arena devices. |
| Modular rooms | Added eight prefabs with compatible ports and typed clearance volumes, nine condition recipes and placements to evaluate on the four base maps. Rendered a multi-room assembly. |
| Rival | Added The Pursuer, its separate armor components, run-local appearance state mapping, movement and combat clips, reference entry, damaged presentations and a geometry LOD. |
| Replay | Added the full-body player, first-person timing references, animated scene layouts, camera presets and replay presentation-state requirements. Exported five short motion videos from the source timelines. |
| Packaging | Added source and export build entry points, an inventory and coverage matrix, Blender round-trip validation, Bevy load results, animation events and the integration guide. The existing arena palette gained an optional tile resolution argument. Its default remains 512 px; the roadmap kit uses 128 px. |

The visual review corrected a suspended pier fragment, rebar rings without supports, catwalk floor penetration in the demo, cropped lineup poses and missing inherited execution sockets. Existing GLBs served as animation donors for compatible variants. The game’s audio, runtime code and external releases are outside this asset package.
