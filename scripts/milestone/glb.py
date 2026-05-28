"""Binary glTF checks and append-only animation packaging."""
from copy import deepcopy
import json
from pathlib import Path
import struct


def read_glb(path):
    content = Path(path).read_bytes()
    magic,version,length,chunk_len,tag = struct.unpack_from("<4sIII4s",content)
    if (magic,version,length,tag) != (b"glTF",2,len(content),b"JSON"):
        raise ValueError(f"{path}: malformed GLB header")
    doc = json.loads(content[20:20+chunk_len])
    rest = content[20+chunk_len:]
    if not rest:
        return doc,b""
    size,tag = struct.unpack_from("<I4s",rest)
    if tag != b"BIN\0" or len(rest)!=size+8:
        raise ValueError(f"{path}: malformed BIN chunk")
    return doc,rest[8:]


def write_glb(path, doc, payload):
    document = json.dumps(doc,separators=(",",":"),ensure_ascii=False).encode()
    document += b" " * (-len(document)%4)
    payload += b"\0" * (-len(payload)%4)
    total = 28+len(document)+len(payload)
    path.write_bytes(struct.pack("<4sIII4s",b"glTF",2,total,len(document),b"JSON")
                     +document+struct.pack("<I4s",len(payload),b"BIN\0")+payload)


def duration(doc,clip):
    return round(max(doc["accessors"][s["input"]]["max"][0] for s in clip["samplers"]),6)


def nodes_by_name(doc):
    nodes = doc["nodes"]
    return {node["name"]: i for i,node in enumerate(nodes) if "name" in node}


def hierarchy(doc):
    nodes=doc["nodes"]
    parents={child: p for p,node in enumerate(nodes) for child in node.get("children",())}
    return {node["name"]: nodes[parents[i]]["name"] if i in parents else None
            for i,node in enumerate(nodes) if "mesh" not in node}


def append_clips(original, donor, output, metadata, sockets=()):
    base,payload = read_glb(original)
    source,binary = read_glb(donor)
    base_nodes,source_nodes = nodes_by_name(base),nodes_by_name(source)
    base_parents,source_parents = hierarchy(base),hierarchy(source)
    animations = base["animations"]
    existing = {a["name"] for a in animations}
    binary_out = bytearray(payload)
    accessor_indices={}
    buffer_indices={}

    def copy_accessor(index):
        if index not in accessor_indices:
            accessor=deepcopy(source["accessors"][index])
            v=accessor["bufferView"]
            if v not in buffer_indices:
                view=deepcopy(source["bufferViews"][v])
                start=view.get("byteOffset",0)
                view["byteOffset"]=len(binary_out)
                binary_out.extend(binary[start:start+view["byteLength"]])
                binary_out.extend(b"\0"*(-len(binary_out)%4))
                buffer_indices[v]=len(base["bufferViews"])
                base["bufferViews"].append(view)
            accessor["bufferView"]=buffer_indices[v]
            accessor_indices[index]=len(base["accessors"])
            base["accessors"].append(accessor)
        return accessor_indices[index]

    def check_node(name):
        if name not in base_nodes or base_parents.get(name)!=source_parents.get(name):
            raise ValueError(f"{original.stem}: incompatible path for animation joint {name}")
        a,b=base["nodes"][base_nodes[name]],source["nodes"][source_nodes[name]]
        for key,default in (("translation",(0,0,0)),("rotation",(0,0,0,1)),("scale",(1,1,1))):
            x,y=a.get(key,default),b.get(key,default)
            if key=="rotation" and sum(i*j for i,j in zip(x,y))<0:
                y=[-i for i in y]
            if any(abs(i-j)>2e-4 for i,j in zip(x,y)):
                raise ValueError(f"{original.stem}/{name}: changed rest {key}: {x}, {y}")

    matched=set()
    for anim in source["animations"]:
        name=anim["name"]
        if name not in metadata:
            continue
        if name in existing:
            raise ValueError(f"Duplicate clip {name}")
        clip=deepcopy(anim)
        for channel in clip["channels"]:
            target=channel["target"]
            joint=source["nodes"][target["node"]]["name"]
            check_node(joint)
            target["node"]=base_nodes[joint]
        for sampler in clip["samplers"]:
            sampler["input"]=copy_accessor(sampler["input"])
            sampler["output"]=copy_accessor(sampler["output"])
        clip["extras"]=metadata[name]
        animations.append(clip)
        matched.add(name)
    if matched != metadata.keys():
        raise ValueError(f"Missing exported clips: {metadata.keys()-matched}")
    for socket in sockets:
        parent=base["nodes"][base_nodes[socket["bone"]]]
        parent.setdefault("children",[]).append(len(base["nodes"]))
        base["nodes"].append(dict(name=socket["id"],translation=socket["translation"],
                                  extras={"socket":socket["kind"],"radius_m":socket["radius_m"]}))
    base["buffers"][0]["byteLength"]=len(binary_out)
    output.parent.mkdir(exist_ok=True,parents=True)
    write_glb(output,base,bytes(binary_out))
    return base


def clip_records(doc):
    return [dict(id=a["name"],duration_s=duration(doc,a),**a.get("extras",{}))
            for a in doc["animations"]]
