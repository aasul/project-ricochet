"""Articulated traversal-only gloves for the stock first-person gauntlets."""
import bpy
from mathutils import Vector

from utils.geometry import Parts
from utils.rigging import mount


def articulate(rig):
    names={}
    by_side={}
    for side,sign in (("L",1),("R",-1)):
        wrist=f"wrist_{side}"
        p=rig.data.bones[wrist].head_local.copy()
        obj=next(o for o in rig.children if o.parent_bone==wrist and o.type=="MESH")
        bpy.data.objects.remove(obj,do_unlink=True)
        by_side[side]=(sign,p,wrist)
        for i,(spread,length) in enumerate(zip((-.065,-.022,.022,.063),(.073,.087,.082,.067))):
            base=p+Vector((sign*spread,-.106,.001))
            hinge=base+Vector((0,-length*.53,0))
            tip=base+Vector((0,-length,0))
            primary=f"PK_Finger_{side}_{i}"
            names[primary]=(base,hinge,wrist)
            names[primary+"_tip"]=(hinge,tip,primary)
        base=p+Vector((-sign*.078,-.042,-.021))
        hinge=base+Vector((-sign*.052,-.024,-.016))
        names[f"PK_Thumb_{side}"]=(base,hinge,wrist)
        names[f"PK_Thumb_{side}_tip"]=(hinge,hinge+Vector((sign*.008,-.036,-.009)),
                                      f"PK_Thumb_{side}")
    bpy.context.view_layer.objects.active=rig
    rig.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")
    for name,(a,b,parent) in names.items():
        joint=rig.data.edit_bones.new(name)
        joint.head,joint.tail=a,b
        joint.parent=rig.data.edit_bones[parent]
        joint.use_deform=False
    bpy.ops.object.mode_set(mode="OBJECT")
    rig.select_set(False)
    for side,(sign,p,wrist) in by_side.items():
        palm=Parts()
        palm.box(p+Vector((0,-.053,.011)),(.182,.127,.098),"steel",chamfer=.025)
        palm.box(p+Vector((0,-.062,-.026)),(.160,.117,.045),"iron",chamfer=.018)
        palm.box(p+Vector((0,-.066,.063)),(.159,.082,.021),"hazard",chamfer=.012)
        palm.box(p+Vector((sign*.069,-.014,.054)),(.059,.051,.028),"rust",chamfer=.008)
        mount(rig,wrist,palm)
    for name,(a,b,_) in names.items():
        part=Parts()
        distal=name.endswith("_tip")
        part.beam(a,b,.019 if not distal else .016,"steel" if not distal else "iron",
                  tip=.014,sides=6)
        part.box(a.lerp(b,.47)+Vector((0,0,.011)),(.032,(b-a).length*.71,.016),
                 "plate" if not distal else "steel",chamfer=.005)
        mount(rig,name,part)
