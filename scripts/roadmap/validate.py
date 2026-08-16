"""Validate the exported roadmap assets and rebuild their integration manifest."""

import argparse
import json
from math import dist, isclose, isfinite
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(ROOT / "scripts/milestone"))

from glb import duration, hierarchy, nodes_by_name, read_glb


def require(condition, message):
    if not condition:
        raise ValueError(message)


def exists(out, relative):
    path = out / relative
    require(path.is_file() and path.stat().st_size > 0, f"Missing artifact {path}")
    return path


def check_glb(path):
    doc, binary = read_glb(path)
    nodes = doc.get("nodes",())
    for node in nodes:
        require(all(0 <= x < len(nodes) for x in node.get("children",())), f"{path}: invalid child node")
        for key in ("translation","rotation","scale","matrix"):
            require(all(isfinite(v) for v in node.get(key,())), f"{path}: invalid {key}")
    for view in doc.get("bufferViews", ()):
        require(view["buffer"] == 0 and view.get("byteOffset",0) + view["byteLength"] <= len(binary),
                f"{path}: invalid buffer view")
    for image in doc.get("images", ()):
        require(0 <= image.get("bufferView",-1) < len(doc.get("bufferViews", ())),
                f"{path}: image is not embedded")
    for texture in doc.get("textures", ()):
        require(0 <= texture.get("source",-1) < len(doc.get("images", ())), f"{path}: missing image")
    triangles = 0
    for mesh in doc.get("meshes", ()):
        for primitive in mesh["primitives"]:
            attributes = primitive["attributes"]
            require("POSITION" in attributes and "NORMAL" in attributes, f"{path}: missing oriented geometry")
            if "material" in primitive:
                require(0 <= primitive["material"] < len(doc["materials"]), f"{path}: missing material")
                require("TEXCOORD_0" in attributes, f"{path}: material missing UV0")
            triangles += doc["accessors"][primitive["indices"]]["count"]//3
    require(triangles > 0, f"{path}: contains no mesh geometry")
    return doc, triangles


def check_collision(out,item,nodes):
    shapes = item["collision"]
    require(len({s["id"] for s in shapes}) == len(shapes), "Duplicate collider ID")
    for shape in shapes:
        require(all(0 < d < 100 for d in shape["size_m"]), f"Invalid collider size: {shape['id']}")
        if shape.get("follows"):
            require(shape["follows"] in nodes, f"Unknown moving joint: {shape['follows']}")
    if item.get("collision_file"):
        doc,triangles = check_glb(exists(out,item["collision_file"]))
        colliders = nodes_by_name(doc)
        physical = {shape["id"] for shape in shapes if shape.get("proxy_mesh",shape["role"] != "hazard")}
        require(physical <= colliders.keys(), f"Missing collider meshes: {physical - colliders.keys()}")
        require(not any("material" in p for mesh in doc["meshes"] for p in mesh["primitives"]),
                "Collision geometry contains render materials")
        return triangles
    return 0


def check_clips(item,doc,nodes):
    clips = doc.get("animations", ())
    named = {a["name"]:a for a in clips}
    require(len(clips) == len(named), "Duplicate GLB clip name")
    authored = {c["id"]:c for c in item["clips"]}
    require(set(named) == {*authored, *item.get("inherited_clips",())},"Unexpected GLB clip set")
    if item.get("skeleton"):
        require(item["skeleton"] in nodes, "Missing rig root")
        parents = hierarchy(doc)
        for joint,parent in item["joints"].items():
            require(parents.get(joint) == (parent or item["skeleton"]), f"Incorrect joint parent: {joint}")
    if item.get("base"):
        original,_ = read_glb(ROOT / "assets" / item["base"])
        originals = [a["name"] for a in original.get("animations",())]
        require(originals == list(named)[:len(originals)], "Original clip indexes changed")
        require(set(nodes_by_name(original)).issubset(nodes), "Original actor nodes missing")
    for name,clip in authored.items():
        action = named[name]
        require(clip["skeleton"] == item["skeleton"], f"Unknown rig for {name}")
        require(action.get("extras",{}).get("events_seconds") == clip["events"], f"Export lost events for {name}")
        require(isclose(duration(doc,action),clip["duration_s"],abs_tol=2e-6), f"Incorrect duration: {name}")
        for event,frame in clip["event_frames"].items():
            require(0 <= frame <= clip["frames"] and isclose(clip["events"][event],frame/clip["fps"],abs_tol=1e-6),
                    f"Invalid event: {name}/{event}")
        for start,end in clip["interruptible_frames"]:
            require(0 <= start <= end <= clip["frames"], f"Invalid interrupt window: {name}")
        for transition in clip["compatible_transitions"]:
            require(authored[transition]["entry_pose"] == clip["exit_pose"], f"Incompatible transition from {name}")
        for sample in action["samplers"]:
            require(sample.get("interpolation","LINEAR") in ("LINEAR","STEP","CUBICSPLINE"),
                    f"Invalid interpolation: {name}")


def check_host_contacts(item):
    profiles = item.get("host_contact_profiles", ())
    if not profiles:
        return
    eligible = item["host"]["eligible"]
    require(sorted(row["host"] for row in profiles) == sorted(eligible), "Incomplete host contact profiles")
    clips = {clip["id"]: clip for clip in item["clips"]}
    pad_count = sum(socket["kind"] == "host_contact" for socket in item["sockets"])
    stages = {"attach": ("grip",), "attached_idle": ()}
    if item["host"]["host_state"] == "defeated":
        stages["reanimate"] = ("reanimation_start", "host_controls_live")
    else:
        stages["strengthen_host"] = ("host_boost",)
    for profile in profiles:
        host = profile["host"]
        donor, _ = read_glb(ROOT / "assets" / "vertical" / "actors" / f"{host}.glb")
        indices = nodes_by_name(donor)
        pair = {indices[profile["mesh"]], indices[profile["socket"]]}
        require(profile["socket"] == item["host"]["socket"] and
                any(pair <= set(node.get("children", ())) for node in donor["nodes"]),
                f"{host}: contact geometry and mount must share a joint")
        points = profile["contact_points_in_mount_m"]
        require(len(points) == pad_count and all(len(p) == 3 and all(map(isfinite, p)) for p in points),
                f"{host}: invalid clamp targets")
        require(profile["clips"].keys() == stages.keys(), f"{host}: incomplete fitted take set")
        for stage, events in stages.items():
            fit = profile["clips"][stage]
            gap = fit["max_locked_gap_m"]
            require(isfinite(gap) and gap >= 0, f"{host}: invalid sampled gap for {stage}")
            clip = clips[fit["id"]]
            require(all(event in clip["events"] for event in events), f"{host}: missing cue for {stage}")


def check_assembly(room, records):
    instances = {p["id"]:p for p in room["instances"]}
    require(len(instances) == len(room["instances"]), f"Duplicate instances in {room['id']}")
    for p in instances.values():
        require(p["asset"] in records, f"Unknown instance asset: {p['asset']}")
    for support in room["supports"]:
        source,dest = (instances[support[k]] for k in ("provider","dependent"))
        socket,bearing = (next(s for s in records[inst["asset"]]["sockets"] if s["id"] == support[key])
                          for inst,key in ((source,"socket"),(dest,"bearing")))
        a = [x+y for x,y in zip(source["origin"],socket["position"])]
        b = [x+y for x,y in zip(dest["origin"],bearing["position"])]
        require(dist(a,b) < .001, f"Structural bearing mismatch: {a} vs {b}")
    support_ids = {s["id"] for s in room["supports"]}
    for route in room["routes"]:
        require(len(route["waypoints"]) >= 2 and set(route.get("depends_on",())).issubset(support_ids),
                f"Incomplete route: {route['id']}")
        require(not (route["required"] and route.get("depends_on")),
                f"Required route depends on destructible supports: {route['id']}")


def check_ports(item,nodes):
    if not item.get("ports"):
        return
    ports = {port["id"]: port for port in item["ports"]}
    require(len(ports) == len(item["ports"]), "Duplicate room port")
    clearance = {shape["id"] for shape in item["collision"] if shape["role"] == "clearance"}
    for port in ports.values():
        require(port["id"] in nodes and port["clearance_id"] in clearance, f"Incomplete port {port['id']}")
        require(isclose(dist((0,0,0),port["forward"]),1,abs_tol=.001),f"Invalid port orientation {port['id']}")
        require(port["width_m"] > 0 and port["height_m"] > 0 and port["compatible_profiles"],
                f"Invalid port profile {port['id']}")
    require(set(item["required_route"]) <= ports.keys(), "Room route references an unknown port")


def check_map_variants(out, records):
    data=json.loads((out/"map_variants.json").read_text(encoding="utf-8"))
    base=json.loads((ROOT/"assets"/data["base_manifest"]).read_text(encoding="utf-8"))
    maps={m["id"]:m for m in base["maps"]}
    seen=set()
    for row in data["configurations"]:
        require(row["id"] not in seen, f"Duplicate map recipe: {row['id']}")
        seen.add(row["id"])
        anchor=maps[row["base_arena"]]
        for part in row["anchor_hint"].split("."):
            anchor=anchor[part]
        require(len(anchor)==3 and row["existing_route_required"], f"Invalid map recipe anchor: {row['id']}")
        refs=row["modules"]+row["devices"]+([row["optional_gate"]] if row["optional_gate"] else [])
        require(set(refs)<=records.keys(),f"Unknown asset referenced by map recipe: {row['id']}")
        for module in row["modules"]:
            record=records[module]
            require(row["condition"] in record["condition_groups"],f"Unknown room condition for {module}")
            require(all(p["profile"]==data["port_profile"] for p in record["ports"]),
                    f"Invalid room port family for {module}")


def validate(out, *, include_missing=False):
    assets,reviews = [],[]
    for record in sorted((out / "records").glob("*.json")):
        data = json.loads(record.read_text(encoding="utf-8"))
        if isinstance(data,dict):
            assets.extend(data.get("assets",()))
            reviews.extend(data.get("reviews",()))
        else:
            assets.extend(data)
    records = {a["id"]:a for a in assets}
    require(records and len(records) == len(assets), "Missing or duplicate assets")
    errors,metrics = [],[]
    for item in assets:
        try:
            exists(out,item["source"])
            doc,triangles = check_glb(exists(out,item["file"]))
            nodes = nodes_by_name(doc)
            for socket in item["sockets"]:
                require(socket["id"] in nodes, f"Missing socket {socket['id']}")
                if socket.get("bone"):
                    require(hierarchy(doc).get(socket["id"]) == socket["bone"], f"Invalid socket parent {socket['id']}")
            for key in ("debris","detached"):
                require(set(item.get(key,())) <= records.keys(), f"Unknown {key} asset")
            for key in ("retained_deck","warning_beacon","wreck_asset","damaged_asset"):
                if item.get(key):
                    require(item[key] in records, f"Unknown {key} asset: {item[key]}")
            if item.get("damage_variants"):
                require(set(item["damage_variants"].values()) <= records.keys(), "Unknown damage variant")
            if item.get("replay_mounts"):
                body_nodes = {s["id"] for s in records["replay_player_body"]["sockets"]}
                for mount in item["replay_mounts"]:
                    require(mount["node"] in nodes and mount["body_socket"] in body_nodes,
                            f"Invalid replay equipment mount: {mount}")
            if item.get("instances"):
                check_assembly(item,records)
            check_ports(item,nodes)
            for surface in item.get("moving_surfaces",()):
                require(surface["bone"] in item["joints"] and len(surface["route"]) > 1,
                        f"Invalid moving traversal surface {surface['id']}")
                for target in surface["route"]:
                    require(hierarchy(doc).get(target) == surface["bone"], f"Unparented moving target {target}")
            for surface in item.get("traversal",()):
                require(len(surface["boundary"]) >= 3 and isclose(dist((0,0,0),surface["normal"]),1,abs_tol=.01),
                        f"Invalid traversal boundary {surface['id']}")
            proxy_triangles = check_collision(out,item,nodes)
            check_clips(item,doc,nodes)
            check_host_contacts(item)
            metrics.append(dict(id=item["id"],triangles=triangles,proxy_triangles=proxy_triangles,
                                clips=len(doc.get("animations",())),new_clips=len(item["clips"]),
                                bytes=(out/item["file"]).stat().st_size))
        except (OSError, ValueError, KeyError, StopIteration) as exc:
            errors.append(f"{item['id']}: {exc}")
    for review in reviews:
        for path in [review["source"],*review["previews"]]:
            try:
                exists(out,path)
            except ValueError as exc:
                errors.append(f"{review['id']}: {exc}")

    coverage_path = ROOT / "assets/roadmap/coverage.json"
    coverage = json.loads(coverage_path.read_text(encoding="utf-8"))
    for relative in ("coverage.json","map_variants.json","replay_state.json"):
        source = ROOT/"assets/roadmap"/relative
        target = out/relative
        if target.resolve() != source.resolve():
            target.write_bytes(source.read_bytes())
    missing = []
    for row in coverage:
        unknown = set(row["assets"]) - records.keys()
        if unknown:
            errors.append(f"{row['id']}: missing listed assets {', '.join(sorted(unknown))}")
        if row["status"] != "complete":
            missing.append(row["id"])
    for review in reviews:
        name=review["id"]
        path=out/"previews"/f"{name}.mp4"
        if path.is_file() and path.stat().st_size:
            review["motion_preview"]=str(path.relative_to(out))
        formation=review.get("formation")
        if formation:
            slots={member["id"]:member for member in formation["slots"]}
            if (len(slots)!=len(formation["slots"]) or not
                    all(p["asset"] in records and p["independent"] for p in slots.values())):
                errors.append(f"{name}: invalid independent formation members")
                continue
            for edge in formation["support_edges"]:
                if edge["supporter"] not in slots or edge["supported"] not in slots:
                    errors.append(f"{name}: invalid support relationship {edge}")
                    continue
                source=records[slots[edge["supporter"]]["asset"]]
                if edge["socket"] not in {s["id"] for s in source["sockets"]}:
                    errors.append(f"{name}: missing formation socket {edge['socket']}")
    if include_missing and missing:
        errors.append(f"Unfinished roadmap coverage: {', '.join(missing)}")
    try:
        check_map_variants(out,records)
    except (OSError,ValueError,KeyError) as exc:
        errors.append(f"Map variants: {exc}")
    manifest = dict(schema_version=1,units="meters",fps=24,path_base="manifest directory",
                    basis="right-handed glTF +Y up; Blender (x,y,z) => (x,z,-y)",
                    assets=assets,reviews=reviews,coverage="coverage.json",
                    map_variants="map_variants.json",replay_state="replay_state.json")
    for name,data in (("manifest",manifest), ("validation",dict(validated=len(metrics),errors=errors,
                                                                 unfinished_coverage=missing,assets=metrics))):
        (out / f"{name}.json").write_text(json.dumps(data,indent=2)+"\n",encoding="utf-8")
    print(f"{len(metrics)}/{len(assets)} assets validated, {len(reviews)} review scenes, "
          f"{sum(m['new_clips'] for m in metrics)} new clips, {len(missing)} open coverage rows")
    for error in errors:
        print(error,file=sys.stderr)
    return not errors


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out",type=Path,default=ROOT / "assets/roadmap")
    parser.add_argument("--require-complete",action="store_true")
    args = parser.parse_args()
    sys.exit(0 if validate(args.out,include_missing=args.require_complete) else 1)
