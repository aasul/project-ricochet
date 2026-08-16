"""Render sampled Blender animation previews and encode them as MP4 files."""

import argparse
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

import bpy

SEQUENCES = {
    "bay_collapse": (0,38,2),
    "collective_formation": (0,107,4),
    "pursuer_entrance": (0,39,2),
    "meteor_and_ricochet": (0,32,2),
    "leviathan_moving_surface": (0,48,3),
    "synchronized_glory_kill": (0,52,2),
}


def render_motion(out,name):
    start,stop,step=SEQUENCES[name]
    bpy.ops.wm.open_mainfile(filepath=str(out/"source"/"reviews"/f"{name}.blend"))
    scene=bpy.context.scene
    scene.render.resolution_x=640
    scene.render.resolution_y=384
    scene.render.resolution_percentage=100
    scene.render.image_settings.file_format="PNG"
    scene.cycles.samples=5
    scene.cycles.use_denoising=True
    destination=out/"previews"/f"{name}.mp4"
    with TemporaryDirectory(prefix="ricochet-motion-") as temporary:
        directory=Path(temporary)
        for index,frame in enumerate(range(start,stop+1,step)):
            scene.frame_set(frame)
            scene.render.filepath=str(directory/f"{index:04}.png")
            if bpy.ops.render.render(write_still=True)!={"FINISHED"}:
                raise RuntimeError(f"Render failed for {name} frame {frame}")
        staged=directory/"preview.mp4"
        subprocess.run(["ffmpeg","-hide_banner","-loglevel","error","-framerate",str(24/step),
                        "-i",str(directory/"%04d.png"),"-c:v","libx264","-pix_fmt","yuv420p",
                        "-movflags","+faststart",str(staged)],check=True)
        destination.write_bytes(staged.read_bytes())
    print(f"Rendered {destination}")


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out",type=Path,default=Path(__file__).resolve().parents[2]/"assets/roadmap")
    parser.add_argument("scenes",nargs="*",choices=tuple(SEQUENCES))
    args=parser.parse_args(sys.argv[sys.argv.index("--")+1:])
    for scene in args.scenes or SEQUENCES:
        render_motion(args.out.resolve(),scene)
