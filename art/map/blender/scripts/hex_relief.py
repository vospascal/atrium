"""Give the hex test height: a dike across the map that curves around the scour pond
("wiel"), and water that lies a little below the land.

The dike is a curve, `hex_dike`. Its cross-section is a flat crest and smooth grassy slopes.
Where the dike meets water it stops within about a metre, which makes the steep bank of the
wiel. Water (ponds and streams, from `water_rel`) sinks to a flat level below the land.

The height is applied late in the stack (after `paint`, before the plant layers), so every
mask is still worked out on the flat map and the plants grow on the raised surface.
"""
import bpy
from mathutils import Vector

ground=bpy.data.objects["hex_ground"]
coll=bpy.data.collections["60_HEX_TEST"]

# west edge of the map, along the north rim of the wiel, then north between heath and meadow
DIKE=[(-65,-3),(-52,-5),(-40,-4),(-31,-1.2),(-22,-1.2),(-15,3),(-12,12),(-11,24),(-13,41)]
HEIGHT=3.5          # crest above the land, metres (a real river dike is about 4)
CREST_HALF=1.75     # half the crest width
SLOPE_RUN=8.0       # horizontal run of each slope (about 1:2.3)
WATER_LEVEL=-0.4    # water surface below the land

old=bpy.data.objects.get("hex_dike")
if old: bpy.data.objects.remove(old,do_unlink=True)
cu=bpy.data.curves.new("hex_dike",'CURVE'); cu.dimensions='3D'
sp=cu.splines.new('BEZIER'); sp.bezier_points.add(len(DIKE)-1)
for bp,(x,y) in zip(sp.bezier_points,DIKE):
    bp.co=(x,y,0); bp.handle_left_type='AUTO'; bp.handle_right_type='AUTO'
dike=bpy.data.objects.new("hex_dike",cu); coll.objects.link(dike); dike.location=ground.location.copy()
dike.hide_render=True

g=bpy.data.node_groups.get("hex_relief") or bpy.data.node_groups.new("hex_relief",'GeometryNodeTree')
g.nodes.clear(); g.interface.clear()
g.interface.new_socket("Geometry",in_out='INPUT',socket_type='NodeSocketGeometry')
g.interface.new_socket("Geometry",in_out='OUTPUT',socket_type='NodeSocketGeometry')
s_d=g.interface.new_socket("Dike",in_out='INPUT',socket_type='NodeSocketObject')
s_w=g.interface.new_socket("Water",in_out='INPUT',socket_type='NodeSocketFloat'); s_w.default_value=1.0
N=g.nodes; L=g.links
gi=N.new("NodeGroupInput"); go=N.new("NodeGroupOutput")
def M(op,a,b=None):
    m=N.new("ShaderNodeMath"); m.operation=op
    for i,v in enumerate((a,b)):
        if v is None: continue
        if isinstance(v,(int,float)): m.inputs[i].default_value=v
        else: L.new(v,m.inputs[i])
    return m.outputs[0]
def SS(v,a,b):
    r=N.new("ShaderNodeMapRange"); r.interpolation_type='SMOOTHSTEP'; r.inputs["From Min"].default_value=a; r.inputs["From Max"].default_value=b; L.new(v,r.inputs["Value"]); return r.outputs[0]
def A(nm):
    a=N.new("GeometryNodeInputNamedAttribute"); a.data_type='FLOAT'; a.inputs["Name"].default_value=nm; return a.outputs["Attribute"]
pos=N.new("GeometryNodeInputPosition").outputs[0]
oi=N.new("GeometryNodeObjectInfo"); oi.transform_space='RELATIVE'; L.new(gi.outputs["Dike"],oi.inputs["Object"])
rs=N.new("GeometryNodeResampleCurve"); L.new(oi.outputs["Geometry"],rs.inputs["Curve"]); rs.inputs["Count"].default_value=400
c2m=N.new("GeometryNodeCurveToMesh"); L.new(rs.outputs[0],c2m.inputs["Curve"])
px=N.new("GeometryNodeProximity"); px.target_element='EDGES'; L.new(c2m.outputs[0],px.inputs["Geometry"]); L.new(pos,px.inputs["Sample Position"])
dike_h=M('MULTIPLY',M('SUBTRACT',1.0,SS(px.outputs["Distance"],CREST_HALF,CREST_HALF+SLOPE_RUN)),HEIGHT)
# Water 0 ignores water_rel (the shading proxy has none): as if everything were dry land
wr=M('ADD',M('MULTIPLY',A("water_rel"),gi.outputs["Water"]),M('MULTIPLY',M('SUBTRACT',1.0,gi.outputs["Water"]),99.0))
dry=SS(wr,-0.1,0.9)
sink=M('MULTIPLY',M('SUBTRACT',1.0,SS(wr,-0.4,0.5)),WATER_LEVEL)
z=M('ADD',M('MULTIPLY',dike_h,dry),sink)
st=N.new("GeometryNodeStoreNamedAttribute"); st.data_type='FLOAT'; st.domain='POINT'; st.inputs["Name"].default_value="relief"
L.new(gi.outputs["Geometry"],st.inputs["Geometry"]); L.new(z,[i for i in st.inputs if i.name=="Value" and i.enabled][0])
cx=N.new("ShaderNodeCombineXYZ"); L.new(z,cx.inputs["Z"])
sp_=N.new("GeometryNodeSetPosition"); L.new(st.outputs[0],sp_.inputs["Geometry"]); L.new(cx.outputs[0],sp_.inputs["Offset"])
L.new(sp_.outputs[0],go.inputs[0])

if "relief" in ground.modifiers: ground.modifiers.remove(ground.modifiers["relief"])
m=ground.modifiers.new("relief",'NODES'); m.node_group=g
idx=list(ground.modifiers).index(ground.modifiers["paint"])+1
with bpy.context.temp_override(object=ground): bpy.ops.object.modifier_move_to_index(modifier="relief",index=idx)
getattr(m.properties.inputs,s_d.identifier).value=dike

# the shading proxy gets the dike too (without water, which it does not know about), so the
# ground and the plant copies shade the slopes; it cannot read the ground's height directly,
# because the ground's plant layers already read this proxy
proxy=bpy.data.objects["hex_normals"]
if tuple(proxy.scale)!=(1.0,1.0,1.0):
    # distances in the relief group are in object space, so the proxy must not be scaled
    proxy.data.transform(__import__("mathutils").Matrix.Diagonal((*proxy.scale,1.0)))
    proxy.scale=(1.0,1.0,1.0)
if "relief" in proxy.modifiers: proxy.modifiers.remove(proxy.modifiers["relief"])
pm=proxy.modifiers.new("relief",'NODES'); pm.node_group=g
getattr(pm.properties.inputs,s_d.identifier).value=dike
getattr(pm.properties.inputs,s_w.identifier).value=0.0

# the ground shades its own slopes as well: the proxy's soft bumps plus the tilt of the real
# surface (true normal minus straight up), so the dike and the wiel's bank read from above
mat=bpy.data.materials["mat_hex_ground"]; nt=mat.node_tree
for x in [x for x in nt.nodes if x.label.startswith("relief_")]: nt.nodes.remove(x)
paint=[x for x in nt.nodes if x.bl_idname=="ShaderNodeGroup" and x.node_tree.name=="ground_paint"][0]
geo=nt.nodes.new("ShaderNodeNewGeometry"); geo.label="relief_geometry"
tilt=nt.nodes.new("ShaderNodeVectorMath"); tilt.operation='SUBTRACT'; tilt.label="relief_tilt"
nt.links.new(geo.outputs["True Normal"],tilt.inputs[0]); tilt.inputs[1].default_value=(0,0,1)
add=nt.nodes.new("ShaderNodeVectorMath"); add.operation='ADD'; add.label="relief_add"
nt.links.new(geo.outputs["Normal"],add.inputs[0]); nt.links.new(tilt.outputs["Vector"],add.inputs[1])
norm=nt.nodes.new("ShaderNodeVectorMath"); norm.operation='NORMALIZE'; norm.label="relief_normal"
nt.links.new(add.outputs["Vector"],norm.inputs[0])
nt.links.new(norm.outputs["Vector"],paint.inputs["Normal"]); paint.inputs["Normal Override"].default_value=1.0

# the willow stands beside the wiel, as in the sketch
bpy.data.objects["hex_willow"].location=ground.location+Vector((-35.0,-24.0,0))
ground.update_tag(); bpy.context.view_layer.update()
result={"relief":[x.name for x in ground.modifiers].index("relief")}
