"""Lay out the actual render frames for review."""
import argparse
import json
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT=Path(__file__).resolve().parents[2]


def sheet(out,name,title,rows,*,width=360,height=225,columns=4):
    if not rows:
        return
    margin=22
    gap=11
    row_height=height+39
    header=62
    canvas=Image.new("RGB",(margin*2+columns*width+(columns-1)*gap,
                           margin+header+len(rows)*row_height),"#11151d")
    typography=ImageDraw.Draw(canvas)
    typography.text((margin,14),title,fill="#f0eee9",font=ImageFont.load_default(size=26))
    for i,(label,paths) in enumerate(rows):
        y=header+i*row_height
        typography.text((margin,y),label,fill="#bdc8d8",font=ImageFont.load_default(size=16))
        for j,path in enumerate(paths):
            with Image.open(out/path) as image:
                frame=image.convert("RGB")
                frame.thumbnail((width,height),Image.Resampling.LANCZOS)
            x=margin+j*(width+gap)+(width-frame.width)//2
            canvas.paste(frame,(x,y+26+(height-frame.height)//2))
    canvas.save(out/"previews"/f"{name}.jpg",quality=91,optimize=True)


def grouped(paths):
    groups={}
    for p in paths:
        label=Path(p).stem.rsplit("_",1)[0].split("_rc_",1)[-1].replace("_"," ")
        groups.setdefault(label,[]).append(p)
    return list(groups.items())


def make_sheets(out):
    data=json.loads((out/"manifest.json").read_text())
    maps=[(m["title"],m["previews"]) for m in data["maps"] if m["previews"]]
    sheet(out,"maps","Project Ricochet   /   Arena studies",maps,width=632,height=395,columns=2)
    modules=[(m["id"].replace("_"," ").title(),m["previews"][0])
             for m in data["modules"] if m.get("previews")]
    if modules:
        side=230
        kit=Image.new("RGB",(5*side+20,60+((len(modules)+4)//5)*(side+28)),"#11151d")
        label=ImageDraw.Draw(kit)
        label.text((20,12),"Environment modules",fill="#f0eee9",font=ImageFont.load_default(size=26))
        for i,(name,path) in enumerate(modules):
            x,y=10+(i%5)*side,52+(i//5)*(side+28)
            with Image.open(out/path) as image:
                frame=image.convert("RGB")
                frame.thumbnail((side-12,side-12),Image.Resampling.LANCZOS)
            kit.paste(frame,(x,y))
            label.text((x,y+side-6),name,fill="#bdc8d8",font=ImageFont.load_default(size=16))
        kit.save(out/"previews/module_catalog.jpg",quality=91,optimize=True)
    actors=data["characters"]
    for a in actors:
        if a["type"]=="viewmodel" and a["previews"]:
            sheet(out,a["id"],a["id"].replace("_"," ").title(),grouped(a["previews"]))
    enemies=[a for a in actors if a["type"]=="enemy" and a["previews"]]
    for i in range(0,len(enemies),5):
        rows=[]
        for a in enemies[i:i+5]:
            frames=a["previews"]
            run=sorted(p for p in frames if "_run_" in p)
            attack=sorted(p for p in frames if "_strike_" in p)
            ready=[p for p in frames if "_glory_ready_" in p]
            rows.append((a["id"].replace("_"," ").title()+"   /   Run / Strike / Glory-ready",
                         run+attack+ready))
        sheet(out,f"enemies_{i//5+1}","Enemy animation   /   Key poses",rows,
              width=290,height=195,columns=5)
    executions=[a for a in data["executions"] if a["previews"]]
    for i in range(0,len(executions),5):
        rows=[(p["victim_asset"].replace("_"," ").title()+"   /   "+p["variant"],p["previews"])
              for p in executions[i:i+5]]
        sheet(out,f"executions_{i//5+1}","Glory kills   /   Approach / Contact / Impact / Release",rows)


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out",type=Path,default=ROOT/"assets/milestone")
    make_sheets(parser.parse_args().out)
