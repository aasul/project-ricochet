"""Steel, tubular, reactor and braced platform supports with authored state swaps."""

from math import cos, sin, tau

from kit import Form
from production import Asset, xyz
from structures import STATES


FAMILIES = {
    "steel_column": (1.03,1.06,3.62,610,"i_section"),
    "reactor_support": (1.43,1.43,3.62,980,"round_reactor"),
    "cylindrical_support": (1.16,1.16,3.25,560,"round"),
    "reinforced_beam": (1.17,.95,3.75,640,"i_section"),
    "platform_brace": (1.71,1.30,3.63,740,"brace"),
}


def flange(form,z,w,d,depth=.18):
    form.box((0,0,z+depth/2),(w,d,depth),"tread",chamfer=.10)
    for x in (-w*.37,w*.37):
        for y in (-d*.38,d*.38):
            form.beam((x,y,z+depth),(x,y,z+depth+.044),.063,"steel",sides=6)


def tube(form,w,h,index,reactor):
    radius=w*.43
    for i in range(16):
        a,b=i*tau/16,(i+1)*tau/16
        if index>=2 and i in (8,9,10):
            top=(h-.05,1.84,1.23,1.12,.76)[index]
        elif index>=3:
            top=.94 if index==3 else .57
        else:
            top=h-.18
        seam=.006 if index==0 else .02
        poly=[(r*cos(t),r*sin(t),z) for z in (.18,top) for r,t in
              ((radius-.119,a+seam),(radius,a+seam),(radius,b-seam),(radius-.119,b-seam))]
        if index>=2 and i in (8,9,10):
            for j in (5,6):
                x,y,z=poly[j]
                poly[j]=(1.24*x,1.24*y,z+.14*(i-8))
        form._add(poly,[(0,3,2,1),(0,1,5,4),(1,2,6,5),(2,3,7,6),(3,0,4,7)],"oxide")
        form._add(poly,[(4,5,6,7)],"steel")
    ring_heights=(.35,.74,1.79,h-.36) if index<2 else (.35,.74) if index<4 else (.35,)
    for z in ring_heights:
        # Hollow bands leave the inner conduits visible after a shell swap.
        for i in range(16):
            a,b=i*tau/16,(i+1)*tau/16
            loops=[(r*cos(t),r*sin(t),zz) for zz in (z-.044,z+.052) for r,t in
                   ((radius-.02,a),(radius+.077,a),(radius+.077,b),(radius-.02,b))]
            form._add(loops,[(0,3,2,1),(0,1,5,4),(1,2,6,5),(2,3,7,6),(3,0,4,7),(4,5,6,7)],"iron")
    if index>=2 or reactor:
        for x in (-radius*.41,radius*.41):
            for y in (-radius*.41,radius*.41):
                end=h*.87 if index<3 else h*.42 if index==3 else h*.26
                style="cyan" if reactor else "steel"
                form.pipe([(x,y,.19),(x,y,end*.70),(x+.14*index,y+.028*index,end)],.051,style,False)
    if reactor and index<3:
        for x in (-radius*.65,radius*.65):
            form.panel(x,-radius*.92,h*.61,.16,.89,.16,"iron",.043)
            form.panel(x,-radius*.92-.102,h*.61,.065,.66,.071,"cyan",.024)


def web(form,w,d,h,index,reinforced):
    for s in (-1,1):
        y=s*d*.359
        shift=.10 if index==1 else .26 if index>=2 else 0
        top=h-.19 if index<=2 else h*.49 if index==3 else .73
        points=[(0,y,.18),(shift*s,y-.06*s,min(top*.62,1.77)),(s*shift*.45,y,top)]
        for a,b in zip(points,points[1:]):
            ax,ay,az=a
            bx,by,bz=b
            form.blade([(ax-w*.43,az),(ax+w*.43,az),(bx+w*.36,bz),(bx-w*.36,bz)],
                       (ay+by)/2+.065,(ay+by)/2-.065,"steel")
        for z in (.37,min(top-.09,.91),min(top-.03,2.45)):
            form.box((0,y,z),(w*.72,.24,.105),"oxide",chamfer=.034)
    left=[(-.09,.18),(.10,.18),(.12,top),(-.074,top-.05)]
    form.blade(left,d*.368,-d*.368,"iron")
    if reinforced and index<3:
        for y in (-d*.42,d*.42):
            for z in (.52,.97,1.42,1.87,2.32,2.77,3.22):
                form.beam((-w*.43,y-.012,z),(w*.43,y-.012,z),.042,"steel",sides=8)


def brace(form,w,d,h,index):
    for x in (-w*.35,w*.35):
        for y in (-d*.35,d*.35):
            top=h-.19 if index<=2 else h*.48 if index==3 else h*.21
            form.pipe([(x,y,.18),(x,y,top*.54),(x+.11*index,y-.034*index,top)],.101,"tread",False)
    for s in (-1,1):
        y=s*d*.35
        form.beam((-w*.35,y,.30),(w*.35,y,top-.12),.076,"steel",sides=8)
        if index<=1:
            form.beam((w*.35,y,.30),(-w*.35,y,top-.12),.080,"oxide",sides=8)
    for z in (.39,top*.76):
        form.box((0,0,z),(w*.91,d*.86,.14),"iron",chamfer=.054)


def state_asset(out,key,state):
    width,depth,h,mass,kind=FAMILIES[key]
    index=STATES.index(state)
    asset=Asset(out,f"{key}_{state}",key,state)
    form=Form()
    flange(form,0,width*1.16,depth*1.12)
    if index<=2:
        flange(form,h-.18,width*1.13,depth*1.09)
    if kind.startswith("round"):
        tube(form,width,h,index,kind=="round_reactor")
    elif kind=="i_section":
        web(form,width,depth,h,index,key=="reinforced_beam")
    else:
        brace(form,width,depth,h,index)
    asset.piece("support_assembly",form)
    effective_height=h if index<=2 else h*.50 if index==3 else h*.23
    asset.box("support",(0,0,effective_height/2),(width,depth,effective_height))
    asset.socket("damage_core",(0,-depth*.42,h*.49),"damage_region",normal=(0,-1,0))
    if index<=2:
        asset.socket("support_top",(0,0,h),"structural_support",normal=(0,0,1))
    if key=="reinforced_beam" and index<=1:
        asset.record["traversal"]=[dict(id="beam_rungs",modes=["climb"],normal=[0,0,1],
           boundary=[xyz(p) for p in ((-.5,-depth*.45,.52),(.5,-depth*.45,.52),(.5,-depth*.45,3.22),(-.5,-depth*.45,3.22))],
           invalidate_on=["heavy_damage","failure","destroyed"])]
    asset.record.update(mass_kg=round(mass*(effective_height/h)),center_of_mass=xyz((0,0,effective_height*.41)),
                        detached=[f"{key}_shear_fragment"],
                        supports_load=index<=2,traversal_invalid_on=["failure","destroyed"])
    return asset.finish()


def fragment(out,key):
    asset=Asset(out,f"{key}_shear_fragment",key,"detached")
    f=Form()
    if "support" in key and key in ("reactor_support","cylindrical_support"):
        f.blade([(-.43,-.25),(.21,-.29),(.42,.10),(.17,.38),(-.28,.21)],.084,-.078,"oxide")
        f.beam((-.36,-.097,-.035),(.28,-.139,.083),.045,"steel",sides=6)
    else:
        f.blade([(-.49,-.20),(.06,-.26),(.47,-.14),(.28,.31),(-.34,.23)],.107,-.109,"steel")
        f.box((0,-.125,.018),(.49,.17,.152),"iron",chamfer=.048)
    asset.piece("sheared_support_fragment",f)
    asset.box("fragment",(0,0,0),(.79,.20,.47))
    asset.record.update(mass_kg=round(FAMILIES[key][3]*.063),center_of_mass=[0,0,0])
    return asset.finish()


def build(out):
    records=[state_asset(out,key,state) for key in FAMILIES for state in STATES]
    records.extend(fragment(out,key) for key in FAMILIES)
    return records
