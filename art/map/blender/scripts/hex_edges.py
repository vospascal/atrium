import bpy
from mathutils import Vector
ground=bpy.data.objects["hex_ground"]
coll=bpy.data.collections["60_HEX_TEST"]
dg=bpy.context.evaluated_depsgraph_get(); ev=ground.evaluated_get(dg); me=ev.to_mesh()
me.calc_loop_triangles()
co=[v.co.copy() for v in me.vertices]

def contour(attr, limit=3.0):
    val=[d.value for d in me.attributes[attr].data]
    point={}   # edge key -> position
    adj={}     # edge key -> set of edge keys
    for tri in me.loop_triangles:
        vs=tri.vertices
        if any(abs(val[i])>limit for i in vs): continue
        hits=[]
        for a,b in ((vs[0],vs[1]),(vs[1],vs[2]),(vs[2],vs[0])):
            va,vb=val[a],val[b]
            if (va<0)!=(vb<0):
                key=(min(a,b),max(a,b))
                if key not in point:
                    t=va/(va-vb); point[key]=co[a].lerp(co[b],t)
                hits.append(key)
        if len(hits)==2:
            adj.setdefault(hits[0],set()).add(hits[1]); adj.setdefault(hits[1],set()).add(hits[0])
    lines=[]; seen=set()
    starts=[k for k in adj if len(adj[k])==1]+list(adj.keys())
    for s in starts:
        if s in seen: continue
        line=[s]; seen.add(s); cur=s
        while True:
            nxt=[k for k in adj[cur] if k not in seen]
            if not nxt: break
            cur=nxt[0]; seen.add(cur); line.append(cur)
        lines.append([point[k] for k in line])
    return lines

def rdp(pts, eps):
    if len(pts)<3: return pts
    a,b=pts[0],pts[-1]; ab=b-a; best=-1; bi=0
    for i in range(1,len(pts)-1):
        p=pts[i]
        d=(p-a).length if ab.length<1e-6 else (ab.cross(p-a)).length/ab.length
        if d>best: best=d; bi=i
    if best>eps: return rdp(pts[:bi+1],eps)[:-1]+rdp(pts[bi:],eps)
    return [a,b]

def length(pts): return sum((pts[i+1]-pts[i]).length for i in range(len(pts)-1))

def make_curve(name, lines):
    old=bpy.data.objects.get(name)
    if old: bpy.data.objects.remove(old,do_unlink=True)
    cu=bpy.data.curves.new(name,'CURVE'); cu.dimensions='3D'
    for pts in lines:
        sp=cu.splines.new('BEZIER'); sp.bezier_points.add(len(pts)-1)
        for bp,p in zip(sp.bezier_points,pts):
            bp.co=p; bp.handle_left_type='AUTO'; bp.handle_right_type='AUTO'
    ob=bpy.data.objects.new(name,cu); coll.objects.link(ob); ob.matrix_world=ground.matrix_world.copy()
    return ob

walls=[rdp(l,0.25) for l in contour("wall_s")]; walls=[l for l in walls if length(l)>4]
hedges=[rdp(l,0.25) for l in contour("hedge_s")]; hedges=[l for l in hedges if length(l)>3]
fences=[rdp(l,0.25) for l in contour("fence_s")]; fences=[l for l in fences if length(l)>3]
ev.to_mesh_clear()

# ---- cut the border lines where the walk path crosses, remember the crossings
GAP=1.7
_pobj=bpy.data.objects.get("hex_path")
PATH=[]
if _pobj:
    _pm=_pobj.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    PATH=[v.co.copy() for v in _pm.vertices]; _pobj.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh_clear()
def _pdist(p):
    return min(((p.x-q.x)**2+(p.y-q.y)**2)**0.5 for q in PATH) if PATH else 99
CROSSINGS=[]
def cut(lines,kind,gap=None):
    gap=GAP if gap is None else gap
    out=[]
    for pts in lines:
        dense=[]
        for i in range(len(pts)-1):
            a,b=pts[i],pts[i+1]; n=max(1,int((b-a).length/0.4))
            for k in range(n): dense.append(a.lerp(b,k/n))
        dense.append(pts[-1])
        run=[]; inside=[]
        for p in dense:
            if _pdist(p)<gap:
                inside.append(p)
                if len(run)>1: out.append(rdp(run,0.25))
                run=[]
            else:
                if inside:
                    a=inside[0]; b=inside[-1]; mid=a.lerp(b,0.5)
                    CROSSINGS.append((kind,mid,(b-a).normalized() if (b-a).length>1e-3 else Vector((1,0,0)),(b-a).length))
                    inside=[]
                run.append(p)
        if len(run)>1: out.append(rdp(run,0.25))
    return [l for l in out if length(l)>1.0]
walls=cut(walls,'wall',0.85); hedges=cut(hedges,'hedge'); fences=cut(fences,'fence')

# walls: the props' stone-wall generator on each border line
for o in [o for o in coll.objects if o.name.startswith("hex_wall")]: bpy.data.objects.remove(o,do_unlink=True)
src=bpy.data.objects["prop_fence_wall"].modifiers["fence"]
w=make_curve("hex_walls",walls)
fm=w.modifiers.new("fence",'NODES'); fm.node_group=src.node_group
for d in dir(src.properties.inputs):
    if d.startswith("Socket_") and d!="Socket_0":
        try: getattr(fm.properties.inputs,d).value=getattr(src.properties.inputs,d).value
        except Exception: pass
fm.properties.inputs.Socket_5.value=0.85
fsrc=bpy.data.objects["prop_fence_rails"].modifiers["fence"]
fo=make_curve("hex_fences",fences)
fom=fo.modifiers.new("fence",'NODES'); fom.node_group=fsrc.node_group
for d in dir(fsrc.properties.inputs):
    if d.startswith("Socket_") and d!="Socket_0":
        try: getattr(fom.properties.inputs,d).value=getattr(fsrc.properties.inputs,d).value
        except Exception: pass

# hedges: a row of real bushes along each forest border
hk=bpy.data.collections.get("hex_hedge_kinds") or bpy.data.collections.new("hex_hedge_kinds")
for nm in ("species_bush","species_bush_b"):
    o=bpy.data.objects[nm]
    if o.name not in hk.objects: hk.objects.link(o)
g=bpy.data.node_groups.get("gen_hedge_row") or bpy.data.node_groups.new("gen_hedge_row",'GeometryNodeTree')
g.nodes.clear(); g.interface.clear(); I=g.interface
I.new_socket("Geometry",in_out='INPUT',socket_type='NodeSocketGeometry'); I.new_socket("Geometry",in_out='OUTPUT',socket_type='NodeSocketGeometry')
sk=I.new_socket("Bushes",in_out='INPUT',socket_type='NodeSocketCollection')
ssp=I.new_socket("Spacing",in_out='INPUT',socket_type='NodeSocketFloat'); ssp.default_value=1.9
ssd=I.new_socket("Seed",in_out='INPUT',socket_type='NodeSocketInt'); ssd.default_value=3
N=g.nodes; L=g.links; gi=N.new("NodeGroupInput"); go=N.new("NodeGroupOutput")
rs=N.new("GeometryNodeResampleCurve"); rs.inputs["Mode"].default_value='Length' if hasattr(rs.inputs.get("Mode"),'default_value') else None
try: rs.mode='LENGTH'
except Exception: pass
L.new(gi.outputs["Geometry"],rs.inputs["Curve"]); L.new(gi.outputs["Spacing"],rs.inputs["Length"])
c2p=N.new("GeometryNodeCurveToPoints"); c2p.mode='EVALUATED'; L.new(rs.outputs[0],c2p.inputs["Curve"])
ci=N.new("GeometryNodeCollectionInfo"); ci.transform_space='ORIGINAL'; ci.inputs["Separate Children"].default_value=True; ci.inputs["Reset Children"].default_value=True
L.new(gi.outputs["Bushes"],ci.inputs["Collection"])
def rnd(dtype,lo,hi,sid):
    r=N.new("FunctionNodeRandomValue"); r.data_type=dtype
    r.inputs["Min"].default_value=lo; r.inputs["Max"].default_value=hi
    ad=N.new("ShaderNodeMath"); ad.operation='ADD'; L.new(gi.outputs["Seed"],ad.inputs[0]); ad.inputs[1].default_value=sid
    L.new(ad.outputs[0],r.inputs["Seed"]); return [o for o in r.outputs if o.enabled][0]
off=N.new("GeometryNodeSetPosition"); L.new(c2p.outputs["Points"],off.inputs["Geometry"])
L.new(rnd('FLOAT_VECTOR',(-0.4,-0.4,0),(0.4,0.4,0),1),off.inputs["Offset"])
ip=N.new("GeometryNodeInstanceOnPoints"); L.new(off.outputs[0],ip.inputs["Points"]); L.new(ci.outputs[0],ip.inputs["Instance"])
ip.inputs["Pick Instance"].default_value=True
L.new(rnd('INT',0,1,2),ip.inputs["Instance Index"])
cr=N.new("ShaderNodeCombineXYZ"); L.new(rnd('FLOAT',0,6.283,3),cr.inputs["Z"]); L.new(cr.outputs[0],ip.inputs["Rotation"])
sc=rnd('FLOAT',0.75,1.05,4); L.new(sc,ip.inputs["Scale"])
L.new(ip.outputs[0],go.inputs[0])
h=make_curve("hex_hedges",hedges)
hm=h.modifiers.new("hedge",'NODES'); hm.node_group=g
getattr(hm.properties.inputs,sk.identifier).value=hk
bpy.context.view_layer.update()
result={"fences":[round(length(l),1) for l in fences],"walls":[round(length(l),1) for l in walls],"hedges":[round(length(l),1) for l in hedges],"hedge_warn":[str(x.message) for x in hm.node_warnings],"fence_warn":[str(x.message) for x in fm.node_warnings]}
