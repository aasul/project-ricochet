"""Make review sheets and H.264 previews from the rendered output frames."""
import argparse
from pathlib import Path
import subprocess

from PIL import Image, ImageDraw, ImageOps


def sheet(root, title, tiles, output, cols):
    width,height,label=346,216,31
    rows=(len(tiles)+cols-1)//cols
    page=Image.new("RGB",(cols*(width+16)+16,rows*(height+label+15)+62),(20,26,35))
    draw=ImageDraw.Draw(page)
    draw.text((17,16),title,fill=(236,242,251),font_size=21)
    for i,(path,caption) in enumerate(tiles):
        x=16+i%cols*(width+16)
        y=53+i//cols*(height+label+15)
        with Image.open(root/path) as image:
            tile=ImageOps.contain(image.convert("RGB"),(width,height),Image.Resampling.LANCZOS)
        page.paste(tile,(x+(width-tile.width)//2,y))
        draw.text((x+4,y+height+7),caption,fill=(222,232,241),font_size=15)
    page.save(root/output,quality=92,subsampling=0)


def video(folder,output):
    frames=sorted(folder.glob("*.png"))
    if len(frames)<8:
        return
    step=int(frames[1].stem)-int(frames[0].stem)
    clock=24/step
    if any(int(p.stem)!=int(frames[0].stem)+step*i for i,p in enumerate(frames)):
        raise ValueError(f"Frames are not consecutive in {folder}")
    subprocess.run(["ffmpeg","-hide_banner","-loglevel","error","-y","-framerate",str(clock),
                    "-pattern_type","glob","-i",str(folder/"*.png"),"-vf","format=yuv420p",
                    "-c:v","libx264","-crf","19","-movflags","+faststart",str(output)],check=True)


def main(out):
    actors=[
        ("climb_up","Alternating wall climb"),("pillar_cylinder","Cylindrical pillar wrap"),
        ("mantle_chest","Chest-height mantle"),("vault_one_handed","One-hand vault"),
        ("wall_run_left","Left wall run"),("wall_kick_front","Frontal wall kick"),
        ("slide_entry","Slide entry"),("climb_to_meteor","Climb release to Meteor Slam"),
        ("air_parry","Airborne parry"),
    ]
    def select(folder):
        frames=sorted((out/folder).glob("*.png"))
        return frames[len(frames)//2].relative_to(out)
    sheet(out,"First-person traversal",[(select(f"previews/player/{name}"),caption)
          for name,caption in actors],"previews/first_person.jpg",3)
    demos=[("pair_brace","Brute supporting a Swarmer"),
           ("platform_pursuit","Platform pursuit"),("pillar_accumulation","Accumulation at pillar"),
           ("layer_transfer","Formation layer transfer"),("pillar_top","Pillar top-out"),
           ("support_displaced","Displaced support"),("collapse_partial","Partial collapse"),
           ("collapse_complete","Complete collapse"),("meteor_impact","Meteor Slam approach")]
    sheet(out,"Enemy formation reference",[(select(f"previews/demos/{name}"),caption)
          for name,caption in demos],"previews/formations.jpg",3)
    maps=[(p.relative_to(out),p.stem.replace("_"," ").title()) for p in sorted((out/"previews/maps").glob("*.png"))]
    sheet(out,"Vertical routes",maps,"previews/maps.jpg",2)
    for folder in ("player/climb_up","player/mantle_chest","demos/pair_brace","demos/collapse_complete"):
        video(out/"previews"/folder,out/"previews"/f"{Path(folder).name}.mp4")


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out",type=Path,default=Path("assets/vertical"))
    main(parser.parse_args().out)
