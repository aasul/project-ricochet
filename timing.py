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

