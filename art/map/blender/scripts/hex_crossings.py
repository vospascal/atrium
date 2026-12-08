"""Place copies of the crossing assets (crossing_assets.py) where the walk path crosses a
border or the stream. Needs CROSSINGS from hex_edges.py: run it in the same namespace
right after that script. Copies share the asset's mesh, so they follow edits to the asset."""
import bpy, math
from mathutils import Vector, Matrix, kdtree
coll=bpy.data.collections["60_HEX_TEST"]
ground=bpy.data.objects["hex_ground"]

for o in [o for o in coll.objects if o.name.startswith(("hex_gate","hex_bridge","hex_stile"))]:
    bpy.data.objects.remove(o,do_unlink=True)

def place(asset, name, position, rotation, height=None):
    """A copy of an asset standing on the ground (or at a given height, e.g. a bridge deck)."""
    if height is None:
        _,index,_=KD.find(Vector((position.x,position.y,0))); height=GROUND_Z[index]
    o=bpy.data.objects.new(name,bpy.data.objects[asset].data); coll.objects.link(o)
    o.matrix_world=ground.matrix_world@Matrix.Translation(Vector((position.x,position.y,height)))@Matrix.Rotation(rotation,4,'Z')
    return o

# crop weights, so a gate opens onto the grass side and never into the crop
dg=bpy.context.evaluated_depsgraph_get(); ev=ground.evaluated_get(dg); me=ev.to_mesh()
KD=kdtree.KDTree(len(me.vertices))
for v in me.vertices: KD.insert(Vector((v.co.x,v.co.y,0)),v.index)
KD.balance()
crop=[a.value+b.value for a,b in zip(me.attributes["w_wheat"].data,me.attributes["w_wood"].data)]
GROUND_Z=[v.co.z for v in me.vertices]
ev.to_mesh_clear()

placed=[]
for n,(kind,mid,along,gap) in enumerate(CROSSINGS):
    rot=math.atan2(along.y,along.x)
    if kind=='wall':
        place("prop_stile","hex_stile_%d"%n,mid,rot); placed.append("stile"); continue
    place("prop_gate_posts","hex_gate_posts_%d"%n,mid,rot)
    hinge=mid-along*1.5
    best=None
    for angle in (32,-32):
        swing=rot+math.radians(angle); tip=hinge+Vector((math.cos(swing),math.sin(swing),0))*2.8
        _,index,_=KD.find(Vector((tip.x,tip.y,0)))
        if best is None or crop[index]<best[0]: best=(crop[index],swing)
    place("prop_gate_leaf","hex_gate_leaf_%d"%n,hinge,best[1]); placed.append("gate")

# the bridge: where a path comes closest to the stream
def polyline(o):
    e=o.evaluated_get(bpy.context.evaluated_depsgraph_get()); m=e.to_mesh(); pts=[v.co.copy() for v in m.vertices]; e.to_mesh_clear(); return pts
path=polyline(bpy.data.objects["hex_path"]); stream=polyline(bpy.data.objects["hex_stream"])
best=(99,0)
for i,p in enumerate(path):
    for q in stream:
        d=((p.x-q.x)**2+(p.y-q.y)**2)**0.5
        if d<best[0]: best=(d,i)
i=best[1]
a=path[max(i-2,0)]; b=path[min(i+2,len(path)-1)]
place("prop_bridge_plank","hex_bridge",path[i],math.atan2(b.y-a.y,b.x-a.x),height=0.0); placed.append("bridge")
result={"placed":placed,"crossings":[(k,round(g,2)) for k,_,_,g in CROSSINGS]}
