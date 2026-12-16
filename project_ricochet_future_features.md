# Project Ricochet — Future Gameplay Roadmap

## Objective

Deepen combat, improve replayability, and create memorable encounters using the existing physics, parkour, climbing, enemy stacking, glory kills and roguelike progression systems. Preserve responsive movement and the revised difficulty balance. Dynamic music and sound design are excluded because they are already implemented.

## 1. Interactive and destructible environments

Make arena geometry and machinery part of combat rather than purely decorative scenery.

| Feature | Gameplay interaction |
|---|---|
| Structural pillars | Destroy designated supports to collapse platforms and disrupt enemy formations. |
| Industrial fans | Launch enemies into rotating machinery. |
| Explosive containers | Trigger cascading explosions and physics reactions. |
| Suspended machinery | Release heavy objects onto enemies. |
| Electrical conduits | Create temporary electrical hazards. |
| Breakable walls | Reveal secret rooms and alternative routes. |
| Industrial presses | Activate machinery to damage enemies. |
| Gravity generators | Temporarily alter local gravity. |

Use selective, authored destruction with intact, damaged and destroyed states, simplified debris colliders, and bounded debris lifetimes. Update traversal and navigation when supports disappear. Telegraph hazards and prevent destruction from permanently blocking required routes. Ensure environmental damage cannot create unlimited recursive damage chains or trivialize bosses.

## 2. Enemy evolution during endless rounds

Introduce new enemy capabilities as rounds progress, rather than relying exclusively on health and damage scaling.

| Evolution | Behavior |
|---|---|
| Predator | Pursues players using advanced parkour. |
| Berserker | Becomes more aggressive when injured. |
| Symbiote | Attaches to another enemy and strengthens it. |
| Colossus | Combines several smaller enemies into a larger threat. |
| Mimic | Uses selected player abilities. |
| Guardian | Protects nearby enemies. |
| Parasite | Reanimates defeated enemies unless eliminated. |
| Adaptive | Temporarily develops limited resistance to repeatedly used attacks. |

Integrate evolution into the existing encounter threat budget. Introduce variants gradually and provide distinct silhouettes, readable telegraphs and reliable counterplay. Prevent incompatible modifier combinations, permanent immunity and excessive crowd control. Preserve ordinary enemies as satisfying targets for executions and ricochet chains.

## 3. Optional risk-versus-reward contracts

Allow players to voluntarily increase encounter difficulty in exchange for stronger rewards.

| Contract | Risk | Reward |
|---|---|---|
| Blood Contract | Reduced maximum health | Increased damage |
| Overload | Faster enemies | Additional upgrade choices |
| Containment Breach | Increased encounter threat budget, potentially double where appropriate | Legendary reward |
| Last Stand | Healing disabled during the next encounter | Substantial reward |
| Unstable Gravity | Altered gravity affecting both player and enemies | Additional reward |
| No Escape | Selected traversal abilities disabled during an optional challenge | Additional reward |

Display conditions and rewards before acceptance. Keep contracts optional, avoid impossible combinations, and ensure rewards follow existing stacking limits. No Escape must only appear in arenas that remain navigable without the restricted abilities. Tune rewards so contracts are attractive without becoming mandatory for competitive builds.

## 4. Rival enemy system — The Pursuer

Introduce a recurring elite opponent that develops across encounters within a run.

- Appear unexpectedly at eligible encounters and pursue the player across arenas.
- Use climbing, grappling and wall jumping where appropriate.
- Acquire new, clearly telegraphed abilities between encounters.
- Retain visible damage from previous encounters within the same run.
- Provide an exceptional reward when finally defeated.

Maintain a run-local rival state containing encounter history, abilities, damage presentation and defeat status. Give the player fair opportunities to defeat the rival early; do not force arbitrary escapes or invulnerability. Limit encounter frequency and ensure rival appearances respect the threat budget. Distinguish the rival from ordinary elite enemies through behavior and presentation.

## 5. Physics-based ability combinations

Expand interactions between existing abilities rather than adding unnecessary input bindings.

| Combination | Result |
|---|---|
| Wall jump + Meteor Slam | Directional high-momentum impact. |
| Grapple + enemy stack | Pull a supporting enemy out of the formation and trigger collapse. |
| Parry + dash | Redirect momentum into a counterattack. |
| Glory kill + grapple | Launch the defeated enemy into another target. |
| Wall run + melee | Momentum-enhanced strike. |
| Meteor Slam + falling debris | Secondary environmental impacts. |
| Enemy collision + electrical hazard | Chain electrical damage. |

Use the existing damage and physics pipelines. Define clear activation conditions, momentum limits, damage attribution and chain termination rules. Prevent repeated contact events from duplicating damage. Preserve responsiveness and ensure combinations reward execution rather than uncontrolled multiplier stacking.

## 6. Mechanically distinct bosses

Design bosses around specific combat and traversal mechanics instead of merely increasing enemy size or health.

| Boss | Encounter concept |
|---|---|
| The Leviathan | Climb parts of a massive moving enemy to reach vulnerable areas. |
| The Collective | An enemy formation that continuously rebuilds itself until its support mechanics are disrupted. |
| The Hunter | Pursues the player through vertical environments. |
| The Reactor | Manipulates gravity and activates industrial hazards. |
| The Reflection | Uses selected player movement and combat abilities. |
| The Architect | Alters arena geometry throughout the encounter. |

Prioritize The Collective as a direct extension of enemy stacking, followed by The Leviathan if moving-surface traversal is sufficiently reliable. Provide readable attack patterns, meaningful counterplay and distinct encounter phases. Avoid routine three-hit boss defeats, permanent stun-locks, excessive invulnerability and arbitrary damage gates. Strong builds should still defeat bosses faster.

## 7. Procedural run variation

Retain handcrafted arenas and vary their gameplay conditions between runs.

- Randomized enemy compositions and spawn sequences.
- Alternative traversal routes and optional rooms.
- Challenge chambers and secret areas.
- Environmental events and hazard configurations.
- Rare enemy encounters.
- Different boss sequences.

Use seeded generation for reproducibility. Validate route connectivity, spawn clearance, traversal accessibility and encounter budgets. Avoid fully procedural geometry until there is evidence that handcrafted arenas are insufficient. Ensure randomization changes tactical decisions rather than merely rearranging decorations.

## 8. Replay and cinematic systems

Capture the most distinctive moments of physics-driven combat and support player-created promotional clips.

- Instant replay.
- Free-camera replay mode.
- Slow-motion playback.
- Photo mode.
- Automatic highlight detection.
- End-of-run combat highlights.
- Personal records for the largest enemy formation collapse, longest ricochet chain and highest impact velocity.

Investigate a bounded rolling buffer of transforms, animation states and gameplay events. Do not assume input-only deterministic replay will reproduce physics accurately across hardware or builds. Keep replay playback isolated from live gameplay and measure CPU, memory and storage overhead. Start with short local replays and highlight markers before expanding to full-run recording.

## Recommended implementation order

| Priority | Feature | Estimated effort |
|---|---|---|
| 1 | Interactive environments | High |
| 2 | Enemy evolution | Medium–high |
| 3 | Risk-versus-reward contracts | Medium |
| 4 | Physics-based ability combinations | Medium |
| 5 | Mechanically distinct bosses | High |
| 6 | Procedural run variation | Medium–high |
| 7 | Rival enemy system | High |
| 8 | Replay and cinematic systems | High |

These priorities and effort estimates are provisional, not measurements from the current codebase. The first milestone should combine interactive environments, enemy evolution and optional contracts. Prototype one representative arena before extending the systems across all maps.

## Production workflow and acceptance criteria

- Audit existing systems before implementation; reuse working assets, skeletons and gameplay architecture.
- Use Codex and Blender for new models, animation clips, destructible variants, collision proxies and contact metadata where needed. Use Antigravity for runtime integration, physics, AI, progression and testing.
- Validate fresh and fully upgraded profiles across early and late endless rounds. Preserve meaningful power growth without trivializing encounters.
- Test interactions with climbing, grappling, glory kills, enemy stacking and formation collapse.
- Profile large encounters, debris, animation and replay overhead against the existing performance baseline.
- Preserve save compatibility and existing audio systems.
- Document measured results, known limitations and regressions; do not treat simulated results as human playtesting.
- Conduct an independent public playtest after the first milestone before committing to every remaining feature.

## Scope exclusions

Defer multiplayer, open-world environments, extensive crafting, large skill trees, additional basic movement abilities and wholesale engine or animation rewrites. These would increase scope without directly addressing the current gameplay objectives.
