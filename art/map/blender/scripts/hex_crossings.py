import bpy, bmesh, math
from mathutils import Vector, Matrix
coll=bpy.data.collections["60_HEX_TEST"]
ground=bpy.data.objects["hex_ground"]
wood=bpy.data.materials["mat_wood_fence"]

def box(bm, centre, size, rot=0.0, tilt=None):
    m=Matrix.Translation(centre)@Matrix.Rotation(rot,4,'Z')
    if tilt is not None: m=m@Matrix.Rotation(tilt,4,'Y')
    m=m@Matrix.Diagonal((size[0],size[1],size[2],1))
    bmesh.ops.create_cube(bm,size=1.0,matrix=m)

def obj(name, bm):
    old=bpy.data.objects.get(name)
    if old: bpy.data.objects.remove(old,do_unlink=True)
    me=bpy.data.meshes.new(name); bm.to_mesh(me); bm.free(); me.materials.append(wood)
    o=bpy.data.objects.new(name,me); coll.objects.link(o); o.matrix_world=ground.matrix_world.copy(); return o

for o in [o for o in coll.objects if o.name.startswith(("hex_gate","hex_bridge"))]: bpy.data.objects.remove(o,do_unlink=True)

from mathutils import kdtree
_dg=bpy.context.evaluated_depsgraph_get(); _ev=ground.evaluated_get(_dg); _me=_ev.to_mesh()
KD=kdtree.KDTree(len(_me.vertices))
for v in _me.vertices: KD.insert(Vector((v.co.x,v.co.y,0)),v.index)
KD.balance()
_ww=[d.value for d in _me.attributes["w_wheat"].data]; _wo=[d.value for d in _me.attributes["w_wood"].data]
WCROP=[a+b for a,b in zip(_ww,_wo)]
_ev.to_mesh_clear()
# gates: two posts at the ends of each gap, a five-bar gate swung open
gates=[]
for n,(kind,mid,along,gap) in enumerate(CROSSINGS):
    if kind=='wall': continue
    bm=bmesh.new(); half=max(gap/2,1.4)
    rot=math.atan2(along.y,along.x)
    p0=mid-along*half; p1=mid+along*half
    tall=1.55 if kind=='fence' else 1.7
    for p in (p0,p1): box(bm,Vector((p.x,p.y,tall/2)),(0.2,0.2,tall),rot)
    # leaf hinged at p0, opened 70 degrees away from the path side
    leaf=min(2*half-0.25,3.0)
    best=None
    for ang in (32,-32):
        sw=rot+math.radians(ang); dd=Vector((math.cos(sw),math.sin(sw),0)); tip=p0+dd*leaf
        _,vi,_=KD.find(Vector((tip.x,tip.y,0)))
        score=WCROP[vi]
        if best is None or score<best[0]: best=(score,sw,dd)
    _,swing,d=best
    for h in (0.3,0.52,0.74,0.96,1.18):
        c=p0+d*(0.12+leaf/2); box(bm,Vector((c.x,c.y,h)),(leaf,0.07,0.1),swing)
    for t in (0.12,0.12+leaf):
        c=p0+d*t; box(bm,Vector((c.x,c.y,0.74)),(0.09,0.06,0.96),swing)
    c=p0+d*(0.12+leaf/2)
    m=Matrix.Translation(Vector((c.x,c.y,0.74)))@Matrix.Rotation(swing,4,'Z')@Matrix.Rotation(math.atan2(0.88,leaf),4,'Y')@Matrix.Diagonal((math.hypot(leaf,0.88),0.05,0.07,1))
    bmesh.ops.create_cube(bm,size=1.0,matrix=m)
    obj("hex_gate_%d"%n,bm); gates.append(kind)

# bridge: where the path meets the stream
def poly(o):
    dg=bpy.context.evaluated_depsgraph_get(); e=o.evaluated_get(dg); me=e.to_mesh(); pts=[v.co.copy() for v in me.vertices]; e.to_mesh_clear(); return pts
pp=poly(bpy.data.objects["hex_path"]); st=poly(bpy.data.objects["hex_stream"])
best=(99,None,None)
for i,p in enumerate(pp):
    for q in st:
        d=((p.x-q.x)**2+(p.y-q.y)**2)**0.5
        if d<best[0]: best=(d,i,q)
_,i,q=best
a=pp[max(i-2,0)]; b=pp[min(i+2,len(pp)-1)]; dirv=(b-a); dirv.z=0; dirv.normalize()
rot=math.atan2(dirv.y,dirv.x); side=Vector((-dirv.y,dirv.x,0))
c=pp[i].copy(); c.z=0
L=5.6; W=1.5; deck=0.38
bm=bmesh.new()
nplank=int(L/0.32)
for k in range(nplank):
    t=-L/2+0.16+k*0.32
    pc=c+dirv*t; z=deck+0.12*math.cos(math.pi*t/L)
    box(bm,Vector((pc.x,pc.y,z)),(0.27,W,0.07),rot)
for s_ in (-1,1):
    pc=c+side*s_*(W/2-0.12); box(bm,Vector((pc.x,pc.y,deck-0.1)),(L,0.14,0.16),rot)
    for t in (-L/2+0.2,-L/2+L/3,L/2-L/3,L/2-0.2):
        pp_=c+dirv*t+side*s_*(W/2-0.05); box(bm,Vector((pp_.x,pp_.y,deck+0.45)),(0.11,0.11,0.95),rot)
    pr=c+side*s_*(W/2-0.05); box(bm,Vector((pr.x,pr.y,deck+0.92)),(L-0.3,0.08,0.08),rot)
obj("hex_bridge",bm)
result={"gates":gates,"crossings":[(k,round(g,2)) for k,_,_,g in CROSSINGS],"bridge_at":tuple(round(x,1) for x in c)}
