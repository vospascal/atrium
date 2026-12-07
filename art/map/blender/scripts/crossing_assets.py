"""Build the crossing assets in 32_PROPS: the pieces that sit where a path crosses a border.

Every asset is a plain mesh with its origin on the ground, at the centre of the crossing.
Local X runs along the border (for the bridge: along the path), and the path crosses along
local Y. Placed copies share the mesh, so editing an asset here updates every crossing.

- prop_gate_posts  two gate posts 3.0 m apart (x = -1.5 and +1.5)
- prop_gate_leaf   a five-bar gate 2.8 m long, hinged at its origin, closed along +X
- prop_stile       a wooden step stile for a 1.6 m gap in a stone wall
- prop_bridge_plank a plank footbridge 5.6 m long along X, 1.5 m wide
"""
import bpy, bmesh, math
from mathutils import Vector, Matrix

props=bpy.data.collections["32_PROPS"]
wood=bpy.data.materials["mat_wood_fence"]

def box(bm, centre, size, tilt=None):
    m=Matrix.Translation(Vector(centre))
    if tilt is not None: m=m@Matrix.Rotation(tilt,4,'Y')
    m=m@Matrix.Diagonal((size[0],size[1],size[2],1))
    bmesh.ops.create_cube(bm,size=1.0,matrix=m)

def asset(name, bm, location):
    me=bpy.data.meshes.get(name)
    if me is None: me=bpy.data.meshes.new(name)
    me.materials.clear(); me.materials.append(wood)   # before to_mesh, see camp_assets.py
    bm.to_mesh(me); bm.free()
    for p in me.polygons: p.use_smooth=False
    o=bpy.data.objects.get(name)
    if o is None:
        o=bpy.data.objects.new(name,me); props.objects.link(o)
    o.data=me; o.location=location
    return o

# gate posts
bm=bmesh.new()
for x in (-1.5,1.5): box(bm,(x,0,0.78),(0.2,0.2,1.56))
asset("prop_gate_posts",bm,(-20,-50,0))

# five-bar gate leaf, hinge at the origin
L=2.8
bm=bmesh.new()
for h in (0.3,0.52,0.74,0.96,1.18): box(bm,(0.1+L/2,0,h),(L,0.07,0.1))
for x in (0.1,0.1+L): box(bm,(x,0,0.74),(0.09,0.07,0.98))
box(bm,(0.1+L/2,0,0.74),(math.hypot(L,0.88),0.05,0.07),tilt=-math.atan2(0.88,L))
asset("prop_gate_leaf",bm,(-20,-47,0))

# step stile: posts at the gap ends, two rails, a step board on each side
bm=bmesh.new()
for x in (-0.8,0.8): box(bm,(x,0,0.6),(0.16,0.16,1.2))
for h in (0.55,1.0): box(bm,(0,0,h),(1.6,0.08,0.1))
for y in (-0.42,0.42):
    box(bm,(0,y,0.38),(1.2,0.3,0.06))
    for x in (-0.5,0.5): box(bm,(x,y,0.18),(0.1,0.1,0.38))
asset("prop_stile",bm,(-12,-50,0))

# plank footbridge: arched deck, two stringers, posts and handrails
LEN=5.6; W=1.5; DECK=0.38
bm=bmesh.new()
n=int(LEN/0.32)
for k in range(n):
    t=-LEN/2+0.16+k*0.32
    box(bm,(t,0,DECK+0.12*math.cos(math.pi*t/LEN)),(0.27,W,0.07))
for s in (-1,1):
    box(bm,(0,s*(W/2-0.12),DECK-0.1),(LEN,0.14,0.16))
    for t in (-LEN/2+0.2,-LEN/6,LEN/6,LEN/2-0.2): box(bm,(t,s*(W/2-0.05),DECK+0.45),(0.11,0.11,0.95))
    box(bm,(0,s*(W/2-0.05),DECK+0.92),(LEN-0.3,0.08,0.08))
asset("prop_bridge_plank",bm,(-3,-50,0))

result={"assets":[o.name for o in props.objects if o.name in ("prop_gate_posts","prop_gate_leaf","prop_stile","prop_bridge_plank")]}
