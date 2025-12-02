FPS = 24

# Durations and contact frames from the original paired Blender clips.
LEGACY_FINISHERS = {
    "gk_swarmer_jaw_rip": (20, 11),
    "gk_swarmer_spine_snap": (22, 12),
    "gk_swarmer_piston_curb": (20, 11),
    "gk_swarmer_arm_beatdown": (24, 15),
    "gk_swarmer_clap_crush": (18, 10),
    "gk_brute_helm_crusher": (26, 15),
    "gk_brute_arm_breaker": (26, 15),
    "gk_brute_core_excision": (28, 16),
    "gk_brute_uppercut_decap": (24, 13),
    "gk_orb_core_shove": (19, 11),
}
STEAM_FINISHERS = {
    "gk_splitter_finisher": (22, 12),
    "gk_phaser_finisher": (20, 11),
}
FINISHERS = {
    "gk_stalker_finisher": (20, 11),
    "gk_shieldbearer_finisher": (26, 15),
    "gk_mortar_finisher": (24, 13),
    "gk_siphon_finisher": (19, 11),
    "gk_boss_finisher": (28, 16),
    **STEAM_FINISHERS,
}

# Contact frames mark the main guard hit, counter impulse, or execution beat.
PIN_CLIPS = {
    "pin_swarmer_loop": (20, 6),
    "pin_swarmer_smash": (30, 13),
    "pin_swarmer_gore": (34, 18),
    "pin_stalker_loop": (18, 5),
    "pin_stalker_smash": (29, 12),
    "pin_stalker_gore": (36, 20),
    "pin_brute_loop": (28, 9),
    "pin_brute_smash": (36, 17),
    "pin_brute_gore": (40, 22),
    "pin_orb_loop": (24, 8),
    "pin_orb_gore": (32, 17),
    "pin_siphon_loop": (32, 12),
    "pin_siphon_gore": (37, 21),
    "pin_shield_crush_counter": (44, 29),
    "pin_mortar_press_counter": (48, 31),
}

STEAM_VIEWMODELS = (
    "char_bastion_shield", "char_vulcan_pilebunker", "mod_pilebunker_lances",
    "mod_gravity_palms", "mod_arc_knuckles",
)
VIEW_COMBAT = dict(idle=48, punch_left=10, punch_right=10, slam_down=22,
                   grapple_fire=18, ability_special=30)
STEAM_IMPACTS = {
    "forge_terminal": {"forge_hammer": ("hammer", 18)},
    "biome_portal": {"activate": ("core_iris", 24)},
    "shrine_cursed_contract": {"activate": ("crystal", 19)},
    "hazard_crusher_piston": {"slam_impact": ("piston_head", 10)},
    "hazard_gravity_well": {"pulse_eject": ("singularity_core", 12)},
    "hazard_bounce_bumper": {"rebound_hit": ("cap", 4)},
    "enemy_splitter": {"gk_splitter_finisher": ("root", FINISHERS["gk_splitter_finisher"][1])},
    "enemy_phaser": {"gk_phaser_finisher": ("root", FINISHERS["gk_phaser_finisher"][1])},
    "boss_cryo_archon": {"gk_boss_finisher": ("root", FINISHERS["gk_boss_finisher"][1])},
    "boss_apex_colossus": {"gk_boss_finisher": ("root", FINISHERS["gk_boss_finisher"][1])},
}

ENEMY_REACTIONS = dict(stagger=16, stagger_glory_ready=24, ragdoll_tumble=18, ragdoll_wall_splat=12)
BOSS_REACTIONS = dict(idle_phase_2=48, stagger_glory_ready=32,
                      gk_boss_finisher=FINISHERS["gk_boss_finisher"][0])
STEAM_CLIPS = {
    **{name: VIEW_COMBAT | {clip: duration for clip, (duration, _) in
                            (LEGACY_FINISHERS | FINISHERS | PIN_CLIPS).items()}
       for name in STEAM_VIEWMODELS},
    "forge_terminal": dict(idle_active=60, forge_hammer=36, idle_depleted=72),
    "biome_portal": dict(idle_dormant=60, activate=42, idle_open=48),
    "shrine_cursed_contract": dict(idle_active=60, activate=38, idle_depleted=72),
    "hazard_laser_pylon": dict(idle_spin=48, overcharge=24),
    "hazard_crusher_piston": dict(idle_raised=30, windup=20, slam_impact=24),
    "hazard_gravity_well": dict(idle_pull=48, pulse_eject=24),
    "hazard_cryo_mine": dict(idle_pulse=36),
    "hazard_bounce_bumper": dict(idle=36, rebound_hit=16),
    "enemy_splitter": dict(idle=48, move=24, attack_windup=18, attack_strike=16,
                           **ENEMY_REACTIONS, gk_splitter_finisher=FINISHERS["gk_splitter_finisher"][0]),
    "enemy_phaser": dict(idle=40, move=18, attack_windup=14, attack_strike=14,
                         **ENEMY_REACTIONS, gk_phaser_finisher=FINISHERS["gk_phaser_finisher"][0]),
    "boss_cryo_archon": dict(idle=60, move=40, windup_slam=36, windup_barrage=38,
                             phase_transition=52, **BOSS_REACTIONS, death=56),
    "boss_apex_colossus": dict(idle=64, move=44, windup_slam=38, windup_barrage=40,
                              phase_transition=56, **BOSS_REACTIONS, death=64),
    "debris_cryo_shard": {},
    "debris_reactor_coil": {},
    "pickup_scrap_cell": {},
}

PIN_VIEWMODELS = (
    "player_gauntlets", "char_reaper_claws", "char_volt_tethers", "char_colossus_hammers",
    *STEAM_VIEWMODELS,
)
PIN_VICTIMS = {
    "swarmer": "swarmer",
    "enemy_stalker": "stalker",
    "brute": "brute",
    "volatile_orb": "orb",
    "enemy_siphon": "siphon",
    "enemy_shieldbearer": "shield",
    "enemy_mortar": "mortar",
}


def pin_timings(asset):
    if asset in PIN_VIEWMODELS:
        return PIN_CLIPS
    if asset not in PIN_VICTIMS:
        return {}
    prefix = f"pin_{PIN_VICTIMS[asset]}_"
    return {name: timing for name, timing in PIN_CLIPS.items() if name.startswith(prefix)}
