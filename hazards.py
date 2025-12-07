from utils.geometry import Parts


def spike_pillar():
    part = Parts()
    part.box((0, 0, 0.103), (0.934, 0.934, 0.206), "steel", chamfer=0.085)
    part.box((0, 0, 1.443), (0.654, 0.654, 2.578), "concrete", chamfer=0.054)
    for z, height in ((0.278, 0.168), (1.254, 0.209), (2.646, 0.254)):
        part.box((0, 0, z), (0.758, 0.758, height), "steel", chamfer=0.063)
    part.box((0, 0, 2.818), (0.656, 0.656, 0.094), "iron", chamfer=0.061)
    part.beam((0, 0, 2.836), (0, 0, 3), 0.251, "plate", tip=0.055, sides=4)
    for sign in (1, -1):
        part.box((0, sign * 0.336, 0.58), (0.528, 0.071, 0.217), "hazard", chamfer=0.011)
        part.box((sign * 0.336, 0, 0.58), (0.071, 0.528, 0.217), "hazard", chamfer=0.011)
        for z in (1.254, 1.824, 2.51):
            base = 0.323 if z != 1.254 else 0.370
            part.beam((0, sign * base, z), (0, sign * 0.642, z + 0.125), 0.136,
                      "plate", tip=0.009, sides=4)
            part.beam((sign * base, 0, z), (sign * 0.642, 0, z + 0.125), 0.136,
                      "steel", tip=0.009, sides=4)
    part.mesh("spike_pillar")


def explosive_barrel():
    part = Parts()
    part.shell((0, 0, 0), ((0, 0.267), (0.064, 0.337), (0.165, 0.347), (0.99, 0.347),
                          (1.078, 0.323), (1.108, 0.278)), "rust")
    part.shell((0, 0, 0), ((0.116, 0.347), (0.149, 0.374), (0.212, 0.374),
                          (0.24, 0.348)), "steel")
    part.shell((0, 0, 0), ((0.756, 0.349), (0.777, 0.361), (0.952, 0.361),
                          (0.978, 0.349)), "hazard")
    part.shell((0, 0, 0), ((1.016, 0.345), (1.065, 0.366), (1.112, 0.359),
                          (1.127, 0.296)), "steel")
    part.shell((0, 0, 0), ((1.121, 0.198), (1.161, 0.180), (1.192, 0.126)), "iron")
    part.shell((0, 0, 0), ((1.188, 0.113), (1.2, 0.103)), "amber")
    part.box((0, -0.324, 0.494), (0.246, 0.043, 0.189), "iron", chamfer=0.015)
    part.box((0, -0.348, 0.514), (0.157, 0.015, 0.062), "red", chamfer=0.005)
    for x in (-0.159, 0.159):
        part.box((x, -0.299, 1.033), (0.062, 0.095, 0.082), "iron", chamfer=0.01)
    part.mesh("explosive_barrel")


ASSETS = {"spike_pillar": spike_pillar, "explosive_barrel": explosive_barrel}
