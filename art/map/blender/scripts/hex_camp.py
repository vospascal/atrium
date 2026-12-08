"""Place the camp by the forest pond: copies of the camp assets (camp_assets.py) and a sound
point for the campfire. FIRE must match FIRE in hex_path.py, which clears and marks the
ground around it."""
import bpy, math
from mathutils import Vector, Matrix
coll=bpy.data.collections["60_HEX_TEST"]
ground=bpy.data.objects["hex_ground"]
FIRE=Vector((4.5,31.5,0))
from mathutils import kdtree
_ev=ground.evaluated_get(bpy.context.evaluated_depsgraph_get()); _me=_ev.to_mesh()
_KD=kdtree.KDTree(len(_me.vertices))
for _v in _me.vertices: _KD.insert(Vector((_v.co.x,_v.co.y,0)),_v.index)
_KD.balance(); _Z=[_v.co.z for _v in _me.vertices]; _ev.to_mesh_clear()

for o in [o for o in coll.objects if o.name.startswith(("camp_","snd_"))]: bpy.data.objects.remove(o,do_unlink=True)

def place(asset, name, position, rotation=0.0):
    _,index,_=_KD.find(Vector((position.x,position.y,0)))
    o=bpy.data.objects.new(name,bpy.data.objects[asset].data); coll.objects.link(o)
    o.matrix_world=ground.matrix_world@Matrix.Translation(Vector((position.x,position.y,_Z[index])))@Matrix.Rotation(rotation,4,'Z')
    return o

def facing_fire(position):
    """Rotation that turns an asset's -Y side (a tent door, a seat's front) toward the fire."""
    d=FIRE-position
    return math.atan2(d.y,d.x)+math.pi/2

place("prop_fire_ring","camp_fire_ring",FIRE)
place("prop_flames","camp_flames",FIRE,0.4)
tent=FIRE+Vector((2.7,1.9,0)); place("prop_tent","camp_tent",tent,facing_fire(tent))
for k,offset in enumerate((Vector((-1.5,-0.5,0)),Vector((0.4,-1.6,0)))):
    p=FIRE+offset; place("prop_log_seat","camp_seat_%d"%k,p,facing_fire(p))
pile=FIRE+Vector((4.4,0.2,0)); place("prop_woodpile","camp_woodpile",pile,facing_fire(pile)+math.pi/2)

# the sound: a point at the fire naming the Atrium source it plays
snd=bpy.data.objects.new("snd_campfire",None); coll.objects.link(snd)
snd.empty_display_type='SPHERE'; snd.empty_display_size=0.5
snd.matrix_world=ground.matrix_world@Matrix.Translation(FIRE+Vector((0,0,0.4)))
snd["atrium_source"]="sources/fire/campfire.yaml"
snd.hide_render=True
result={"camp":[o.name for o in coll.objects if o.name.startswith(("camp_","snd_"))]}
