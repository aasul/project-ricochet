# Ricochet pin-down animations

Every operative exports the same 15 clip names. Each enemy exports its own entries. A pin clip starts at frame 0 and plays in sync on the two rigs at 24 FPS. Its glTF animation `extras.impactFrame` is the contact cue, measured from frame 0.

| Victim | Loop, length/contact | Smash, length/contact | Gore or combined counter, length/contact |
| --- | --- | --- | --- |
| Swarmer | `pin_swarmer_loop` 20/6 | `pin_swarmer_smash` 30/13 | `pin_swarmer_gore` 34/18 |
| Stalker | `pin_stalker_loop` 18/5 | `pin_stalker_smash` 29/12 | `pin_stalker_gore` 36/20 |
| Brute | `pin_brute_loop` 28/9 | `pin_brute_smash` 36/17 | `pin_brute_gore` 40/22 |
| Volatile Orb | `pin_orb_loop` 24/8 | — | `pin_orb_gore` 32/17 |
| Siphon Weaver | `pin_siphon_loop` 32/12 | — | `pin_siphon_gore` 37/21 |
| Shieldbearer | — | — | `pin_shield_crush_counter` 44/29 |
| Bombardier | — | — | `pin_mortar_press_counter` 48/31 |

Repeat the `_loop` clips while the guard is contested. The loop seam matches the first pose of the associated counter. The Shieldbearer and Bombardier have combined one-shot clips. Their hold poses are at frames 18 and 20 respectively. Pause both players on the hold pose while the input challenge is active, then resume together.

Mount the viewmodel at the eye origin. Stage the enemy facing the player and align its attack point with the guard before playback. Existing `hover` and `core` nodes still drive the Volatile Orb. Its additional `root` node carries the corresponding contact motion for pin sequences. The Stalker sparks and the Orb and Bombardier flashes are animated in the assets. Camera shake, physics handoff, input handling, and spawned gibs are driven by gameplay.

## Build and verify

Run from the Project Ricochet root. The legacy build defaults to `exports/`. The explicit output argument below writes the updated files into the game asset directory.

```sh
blender --background --python-exit-code 1 --python build_all.py -- --output-dir assets
blender --background --python-exit-code 1 --python build_expansion.py
python verify_glbs.py
```

Both builders check the original NLA actions for a location key at each contact frame. The GLB verifier checks the sampled contact translation, clip lengths, loop seams, exact rig coverage, and motion on the relevant mechanical joints.
