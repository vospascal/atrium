"""Build the camp assets in 32_PROPS. Same rules as crossing_assets.py: plain meshes, metres,
origin on the ground, placed copies share the mesh.

- prop_tent        a ridge tent 2.4 m long (local Y), door facing -Y
- prop_fire_ring   a ring of stones, charcoal and a teepee of logs
- prop_flames      a flame stand-in (crossed cards); the engine draws real flames
- prop_log_seat    a log to sit on, 1.5 m along X
- prop_woodpile    a small stack of split logs
"""
import bpy, bmesh, math, random
from mathutils import Vector, Matrix

props=bpy.data.collections["32_PROPS"]

def toon_copy(source, name, colours):
    """A copy of a toon prop material with its colour ramp set to new colours (dark to light)."""
    m=bpy.data.materials.get(name)
    if m is None:
        m=bpy.data.materials[source].copy(); m.name=name
    ramp=[n for n in m.node_tree.nodes if n.bl_idname=="ShaderNodeValToRGB"][0].color_ramp
    for e,c in zip(ramp.elements,colours): e.color=(*c,1)
    return m

def flat(name, colour):
    m=bpy.data.materials.get(name) or bpy.data.materials.new(name)
    m.use_nodes=True; nt=m.node_tree; nt.nodes.clear()
    em=nt.nodes.new("ShaderNodeEmission"); em.inputs["Color"].default_value=(*colour,1)
    out=nt.nodes.new("ShaderNodeOutputMaterial"); nt.links.new(em.outputs[0],out.inputs["Surface"])
    return m

wood=bpy.data.materials["mat_wood_fence"]; stone=bpy.data.materials["mat_stone_wall"]
canvas=toon_copy("mat_wood_fence","mat_tent_canvas",[(0.30,0.20,0.10),(0.55,0.36,0.17),(0.78,0.55,0.30)])
# one roof slope is painted darker so the ridge reads from above, whatever way the tent turns
canvas_shade=toon_copy("mat_wood_fence","mat_tent_canvas_shade",[(0.22,0.14,0.07),(0.40,0.26,0.12),(0.56,0.38,0.20)])
door=flat("mat_tent_door",(0.08,0.06,0.04))
charcoal=flat("mat_charcoal",(0.07,0.06,0.05))
flame_outer=flat("mat_flame_outer",(1.0,0.42,0.08))
flame_inner=flat("mat_flame_inner",(1.0,0.82,0.32))

def asset(name, bm, materials, location):
    me=bpy.data.meshes.get(name) or bpy.data.meshes.new(name)
    me.materials.clear()   # before to_mesh: clearing slots afterwards resets every face to slot 0
    for m in materials: me.materials.append(m)
    bm.to_mesh(me); bm.free()
    for p in me.polygons: p.use_smooth=False
    o=bpy.data.objects.get(name)
    if o is None: o=bpy.data.objects.new(name,me); props.objects.link(o)
    o.data=me; o.location=location
    return o

def log(bm, a, b, radius, material_index=0):
    d=b-a; length=d.length
    rot=d.to_track_quat('Z','Y').to_matrix().to_4x4()
    m=Matrix.Translation((a+b)/2)@rot
    r=bmesh.ops.create_cone(bm,cap_ends=True,segments=7,radius1=radius,radius2=radius,depth=length,matrix=m)
    for f in {f for v in r["verts"] for f in v.link_faces}: f.material_index=material_index

# tent: a ridge tent, canvas roof and back, a dark door in the front gable
bm=bmesh.new()
W=1.0; L=1.2; H=1.35
v=[bm.verts.new(p) for p in ((-W,-L,0),(W,-L,0),(W,L,0),(-W,L,0),(0,-L-0.1,H),(0,L+0.1,H))]
shade_face=bm.faces.new((v[0],v[3],v[5],v[4])); shade_face.material_index=2; bm.faces.new((v[1],v[4],v[5],v[2]))
bm.faces.new((v[2],v[5],v[3]))
front=bm.faces.new((v[0],v[4],v[1]))
dv=[bm.verts.new(p) for p in ((-0.45,-L-0.01,0),(0.45,-L-0.01,0),(0,-L-0.06,H*0.78))]
door_face=bm.faces.new(dv); door_face.material_index=1
for x in (-W-0.35,W+0.35):
    for y in (-L+0.2,L-0.2): log(bm,Vector((x,y,0.02)),Vector((x*0.75,y,0.35)),0.015)
for f in bm.faces:   # an open shell: point every face away from the tent's middle
    if f.normal.dot(f.calc_center_median()-Vector((0,0,0.45)))<0: f.normal_flip()
asset("prop_tent",bm,[canvas,door,canvas_shade],(-28,-50,0))

# fire ring: stones, charcoal, a teepee of logs
random.seed(7)
bm=bmesh.new()
for k in range(10):
    a=k/10*2*math.pi+random.uniform(-0.1,0.1); r=0.62
    m=Matrix.Translation((r*math.cos(a),r*math.sin(a),0.07))@Matrix.Rotation(a,4,'Z')@Matrix.Diagonal((random.uniform(0.13,0.17),random.uniform(0.17,0.22),random.uniform(0.09,0.13),1))
    bmesh.ops.create_icosphere(bm,subdivisions=1,radius=1.0,matrix=m)
disc=bmesh.ops.create_circle(bm,cap_ends=True,segments=14,radius=0.48,matrix=Matrix.Translation((0,0,0.015)))
for f in {f for vv in disc["verts"] for f in vv.link_faces}: f.material_index=1
for k in range(5):
    a=k/5*2*math.pi+0.3
    log(bm,Vector((0.42*math.cos(a),0.42*math.sin(a),0.03)),Vector((0.04*math.cos(a),0.04*math.sin(a),0.5)),0.045,2)
asset("prop_fire_ring",bm,[stone,charcoal,wood],(-28,-46,0))

# flames: crossed cards, an outer orange and an inner yellow tongue
def tongue(bm, height, width, angle, offset, material_index):
    outline=[(0,0),(width*0.5,0.18),(width*0.42,0.45),(width*0.18,0.75),(0,1.0),(-width*0.2,0.7),(-width*0.45,0.42),(-width*0.5,0.16)]
    rot=Matrix.Rotation(angle,4,'Z')
    vs=[bm.verts.new(rot@Vector((x,offset,z*height+0.05))) for x,z in outline]
    f=bm.faces.new(vs); f.material_index=material_index
bm=bmesh.new()
for k in range(3):
    tongue(bm,0.85,0.55,k*math.pi/3,0.0,0)
    tongue(bm,0.55,0.32,k*math.pi/3+0.4,0.01,1)
asset("prop_flames",bm,[flame_outer,flame_inner],(-28,-43,0))

# log seat
bm=bmesh.new(); log(bm,Vector((-0.75,0,0.2)),Vector((0.75,0,0.2)),0.2)
asset("prop_log_seat",bm,[wood],(-24,-50,0))

# woodpile: three layers of split logs
bm=bmesh.new()
for layer,count in enumerate((4,3,2)):
    for k in range(count):
        y=(k-(count-1)/2)*0.16; z=0.08+layer*0.14
        log(bm,Vector((-0.45,y,z)),Vector((0.45,y,z)),0.075)
asset("prop_woodpile",bm,[wood],(-24,-46,0))

result={"assets":["prop_tent","prop_fire_ring","prop_flames","prop_log_seat","prop_woodpile"]}
