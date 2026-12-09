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

