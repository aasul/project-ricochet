from utils.geometry import Parts


def armor_plate():
    part = Parts()
    part.box((0, 0, 0), (0.29, 0.18, 0.046), "plate", chamfer=0.027)
    part.box((-0.048, -0.012, -0.021), (0.17, 0.118, 0.035), "iron", chamfer=0.014)
    part.box((0.073, 0.026, 0.025), (0.11, 0.107, 0.016), "hazard", chamfer=0.009)
    for x in (-0.09, 0.08):
        part.beam((x, -0.055, 0.017), (x, -0.055, 0.039), 0.014, "steel", sides=6)
    part.mesh("debris_armor_plate", origin=None)


def rusted_cube():
    part = Parts()
    part.box((0, 0, 0), (0.165, 0.148, 0.141), "rust", chamfer=0.015)
    part.box((-0.067, -0.038, 0.045), (0.058, 0.076, 0.043), "steel", chamfer=0.006)
    part.box((0.034, 0.038, 0.063), (0.056, 0.053, 0.059), "rust", chamfer=0.004)
    part.box((0.057, -0.058, -0.05), (0.062, 0.059, 0.066), "iron", chamfer=0.008)
    part.mesh("debris_rusted_cube", origin=None)


def core_shard():
    part = Parts()
    part.blade([(-0.074, -0.063), (0.044, -0.087), (0.073, -0.030), (0.032, 0.102),
                (-0.047, 0.048)], 0.048, -0.023, "iron")
    part.blade([(-0.052, -0.049), (0.031, -0.069), (0.051, -0.026), (0.025, 0.083),
                (-0.033, 0.038)], -0.019, -0.051, "amber")
    part.box((0.027, 0.01, -0.068), (0.116, 0.093, 0.034), "rust", chamfer=0.009)
    part.mesh("debris_core_shard", origin=None)


def piston():
    part = Parts()
    part.beam((0, 0, -0.128), (0, 0, 0.015), 0.051, "steel", sides=6)
    part.beam((0, 0, -0.131), (0, 0, -0.103), 0.057, "iron", sides=6)
    part.beam((0, 0, 0.008), (0, 0, 0.035), 0.057, "rust", sides=6)
    part.beam((0, 0, 0.028), (0, 0, 0.127), 0.022, "plate", sides=6)
    part.box((0.018, 0, 0.126), (0.086, 0.062, 0.039), "iron", chamfer=0.013)
    part.mesh("debris_piston", origin=None)


def vent():
    part = Parts()
    part.box((0, 0, -0.018), (0.242, 0.141, 0.042), "iron", chamfer=0.02)
    part.box((-0.079, 0, 0.013), (0.032, 0.140, 0.043), "rust", chamfer=0.006)
    for x in (-0.043, 0.005, 0.053, 0.101):
        part.box((x, 0, 0.018), (0.021, 0.112, 0.038), "steel", rotation=(0, 0.34, 0))
    part.mesh("debris_vent", origin=None)


def spike_cluster():
    part = Parts()
    part.box((-0.012, 0, -0.03), (0.167, 0.114, 0.091), "steel", chamfer=0.014)
    part.box((0.058, 0.027, -0.037), (0.086, 0.101, 0.074), "rust", chamfer=0.009)
    part.beam((-0.05, -0.009, 0.006), (-0.076, -0.038, 0.137), 0.044,
              "plate", tip=0.005, sides=4)
    part.beam((0.045, 0.017, 0.005), (0.108, 0.037, 0.096), 0.041,
              "steel", tip=0.005, sides=4)
    part.mesh("debris_spike_cluster", origin=None)


ASSETS = {
    "debris_armor_plate": armor_plate,
    "debris_rusted_cube": rusted_cube,
    "debris_core_shard": core_shard,
    "debris_piston": piston,
    "debris_vent": vent,
    "debris_spike_cluster": spike_cluster,
}
