import bpy

# Palette values are authored as sRGB bytes, matching the embedded PNGs.
SURFACES = {
    "steel": (32, (54, 64, 71), (23, 29, 33), (103, 118, 119), 0.62, 0.75, 0),
    "iron": (16, (31, 34, 39), (17, 18, 22), (67, 72, 76), 0.72, 0.55, 0),
    "rust": (32, (132, 65, 40), (67, 38, 33), (199, 109, 63), 0.85, 0.38, 0),
    "plate": (32, (149, 159, 148), (78, 89, 88), (218, 220, 187), 0.68, 0.55, 0),
    "concrete": (32, (96, 103, 100), (65, 72, 70), (135, 144, 131), 0.94, 0.0, 0),
    "hazard": (32, (226, 156, 38), (27, 28, 27), (253, 206, 72), 0.79, 0.23, 0),
    "amber": (16, (255, 116, 26), (170, 34, 9), (255, 221, 114), 0.41, 0.1, 3.5),
    "red": (16, (239, 46, 33), (142, 12, 23), (255, 143, 87), 0.42, 0.1, 3.0),
    "crimson": (32, (148, 16, 20), (68, 6, 10), (205, 34, 32), 0.24, 0.08, 0.25),
    "viscera": (32, (112, 18, 24), (48, 8, 12), (176, 42, 46), 0.18, 0.04, 0.15),
    "bone": (32, (214, 202, 178), (138, 122, 102), (242, 236, 220), 0.72, 0.02, 0),
    "obsidian": (32, (32, 29, 42), (15, 13, 22), (70, 65, 86), 0.5, 0.53, 0),
    "cyan": (16, (18, 194, 231), (8, 80, 115), (131, 255, 251), 0.35, 0.28, 3.4),
    "violet": (16, (152, 56, 241), (51, 17, 105), (224, 149, 255), 0.39, 0.17, 3.1),
    "copper": (32, (170, 82, 42), (81, 37, 27), (234, 147, 94), 0.48, 0.82, 0),
    "frost": (32, (180, 218, 228), (87, 130, 155), (235, 250, 253), 0.46, 0.36, 0),
    "magenta": (16, (237, 29, 123), (121, 8, 68), (255, 117, 192), 0.38, 0.13, 3.2),
    "gold": (32, (166, 112, 47), (83, 48, 21), (244, 190, 97), 0.47, 0.74, 0),
}


def _pixels(style, size, base, dark, light):
    for y in range(size):
        for x in range(size):
            speck = ((x * 37) ^ (y * 67) ^ (x * y * 13)) % 97
            edge = min(x, y, size - 1 - x, size - 1 - y)
            if style == "hazard":
                yellow = (x - y) % 16 < 8
                color = (light if speck < 9 else base) if yellow else dark
                if edge == 0 or speck in (29, 71):
                    color = (104, 78, 43)
            elif style in {"amber", "red", "cyan", "violet", "magenta"}:
                if edge <= 1:
                    color = dark
                elif (x // 3 + y // 4) % 3 == 0 or y == size - 4:
                    color = light
                else:
                    color = base
            elif style == "rust" and ((x // 4) * 11 + (y // 3) * 7) % 13 < 4:
                color = dark if speck < 65 else light
            elif style == "concrete":
                color = dark if speck < 12 or (x + 3 * y) % 55 == 3 else base
                if speck > 88:
                    color = light
            elif edge == 0 or speck < 5:
                color = dark
            elif (y == size - 2 and x % 10 < 7) or speck > 88:
                color = light
            else:
                color = base
            yield from (color[0] / 255, color[1] / 255, color[2] / 255, 1.0)


def material(style):
    name = f"ricochet_{style}"
    existing = bpy.data.materials.get(name)
    if existing:
        return existing

    size, base, dark, light, roughness, metallic, emission = SURFACES[style]
    image = bpy.data.images.new(name, width=size, height=size, alpha=False)
    image.colorspace_settings.name = "sRGB"
    image.pixels.foreach_set(tuple(_pixels(style, size, base, dark, light)))
    image.update()
    image.pack()

    mat = bpy.data.materials.new(name)
    mat.diffuse_color = (*[channel / 255 for channel in base], 1.0)
    mat.use_nodes = True
    nodes = mat.node_tree.nodes
    shader = nodes.get("Principled BSDF")
    shader.inputs["Roughness"].default_value = roughness
    shader.inputs["Metallic"].default_value = metallic

    texture = nodes.new("ShaderNodeTexImage")
    texture.image = image
    texture.interpolation = "Closest"
    texture.extension = "EXTEND"
    texture.location = (-320, 40)
    mat.node_tree.links.new(texture.outputs["Color"], shader.inputs["Base Color"])
    if emission:
        mat.node_tree.links.new(texture.outputs["Color"], shader.inputs["Emission Color"])
        shader.inputs["Emission Strength"].default_value = emission
    return mat
