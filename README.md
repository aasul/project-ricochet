# Project Ricochet

Procedural low-poly FPS assets built with Blender 4.x and its bundled glTF exporter. The project includes the generators and 12 ready-to-import GLBs.

## Build

Run the build from the directory containing `build_all.py`.

```sh
blender --background --python build_all.py
```

The build starts with an empty scene for each model and writes to `exports/` beside the script. It replaces the corresponding GLB on each run. Blender’s bundled glTF exporter is the only dependency, and the build generates its textures in memory.

