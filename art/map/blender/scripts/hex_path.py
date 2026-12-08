import bpy
from mathutils import Vector
coll=bpy.data.collections["60_HEX_TEST"]
ground=bpy.data.objects["hex_ground"]
POND=(-4.0,33.5); POND_R=4.5
# the camp beside the forest pond: its clearing centre and the fire
CAMP=(5.5,32.3); FIRE=(4.5,31.5)
# ---- path curve
old=bpy.data.objects.get("hex_path")
if old: bpy.data.objects.remove(old,do_unlink=True)
# the main walk (wheat, fence, bridge, hedge, forest pond) and a branch over the hay wall
PATHS=[[(-18,-57),(-11,-43),(-5,-28),(-3,-14),(1,-4),(4,5),(2,15),(-1,22),(-3,28.6)],
       [(4,5),(10,7.5),(18,10),(30,10),(44,7.5),(57,3.5),(66.5,1.5)]]
# and a path along the dike crest, when hex_relief.py has drawn the dike
_dike=bpy.data.objects.get("hex_dike")
if _dike: PATHS=PATHS+[[(p.co.x,p.co.y) for p in _dike.data.splines[0].bezier_points]]
cu=bpy.data.curves.new("hex_path",'CURVE'); cu.dimensions='3D'
for pts in PATHS:
    sp=cu.splines.new('BEZIER'); sp.bezier_points.add(len(pts)-1)
    for bp,(x,y) in zip(sp.bezier_points,pts):
        bp.co=(x,y,0); bp.handle_left_type='AUTO'; bp.handle_right_type='AUTO'
path=bpy.data.objects.new("hex_path",cu); coll.objects.link(path); path.location=ground.location.copy()

def newgroup(name):
    g=bpy.data.node_groups.get(name) or bpy.data.node_groups.new(name,'GeometryNodeTree')
    g.nodes.clear(); g.interface.clear()
    g.interface.new_socket("Geometry",in_out='INPUT',socket_type='NodeSocketGeometry'); g.interface.new_socket("Geometry",in_out='OUTPUT',socket_type='NodeSocketGeometry')
    return g
class B:
    def __init__(s,g): s.g=g; s.N=g.nodes; s.L=g.links; s.gi=s.N.new("NodeGroupInput"); s.go=s.N.new("NodeGroupOutput"); s.geo=s.gi.outputs["Geometry"]
    def M(s,op,a,b=None,clamp=False):
        m=s.N.new("ShaderNodeMath"); m.operation=op; m.use_clamp=clamp
        for i,v in enumerate((a,b)):
            if v is None: continue
            if isinstance(v,(int,float)): m.inputs[i].default_value=v
            else: s.L.new(v,m.inputs[i])
        return m.outputs[0]
    def A(s,nm):
        a=s.N.new("GeometryNodeInputNamedAttribute"); a.data_type='FLOAT'; a.inputs["Name"].default_value=nm; return a.outputs["Attribute"]
    def SS(s,v,a,b):  # 0 at a, 1 at b
        r=s.N.new("ShaderNodeMapRange"); r.interpolation_type='SMOOTHSTEP'; r.inputs["From Min"].default_value=a; r.inputs["From Max"].default_value=b; s.L.new(v,r.inputs["Value"]); return r.outputs[0]
    def INV(s,v): return s.M('SUBTRACT',1.0,v)
    def store(s,nm,val):
        st=s.N.new("GeometryNodeStoreNamedAttribute"); st.data_type='FLOAT'; st.domain='POINT'; st.inputs["Name"].default_value=nm
        s.L.new(s.geo,st.inputs["Geometry"]); s.L.new(val,[i for i in st.inputs if i.name=="Value" and i.enabled][0]); s.geo=st.outputs[0]
    def done(s): s.L.new(s.geo,s.go.inputs[0])

# ---- features: path distance, second pond, clearing (before the masks)
g=newgroup("hex_features"); b=B(g)
sp_=g.interface.new_socket("Path",in_out='INPUT',socket_type='NodeSocketObject')
pos=b.N.new("GeometryNodeInputPosition").outputs[0]
oi=b.N.new("GeometryNodeObjectInfo"); oi.transform_space='RELATIVE'; b.L.new(b.gi.outputs["Path"],oi.inputs["Object"])
rs=b.N.new("GeometryNodeResampleCurve"); b.L.new(oi.outputs["Geometry"],rs.inputs["Curve"]); rs.inputs["Count"].default_value=300
c2m=b.N.new("GeometryNodeCurveToMesh"); b.L.new(rs.outputs[0],c2m.inputs["Curve"])
px=b.N.new("GeometryNodeProximity"); px.target_element='EDGES'; b.L.new(c2m.outputs[0],px.inputs["Geometry"]); b.L.new(pos,px.inputs["Sample Position"])
nz=b.N.new("ShaderNodeTexNoise"); nz.inputs["Scale"].default_value=0.35; b.L.new(pos,nz.inputs["Vector"])
pd=b.M('ADD',px.outputs["Distance"],b.M('MULTIPLY',b.M('SUBTRACT',nz.outputs["Fac"],0.5),0.6))
b.store("path_d",pd)
sep=b.N.new("ShaderNodeSeparateXYZ"); b.L.new(pos,sep.inputs[0])
dx=b.M('SUBTRACT',sep.outputs[0],POND[0]); dy=b.M('SUBTRACT',sep.outputs[1],POND[1])
dp=b.M('SQRT',b.M('ADD',b.M('MULTIPLY',dx,dx),b.M('MULTIPLY',dy,dy)))
n2=b.N.new("ShaderNodeTexNoise"); n2.inputs["Scale"].default_value=0.22; b.L.new(pos,n2.inputs["Vector"])
prel=b.M('SUBTRACT',dp,b.M('MULTIPLY',POND_R,b.M('ADD',0.75,b.M('MULTIPLY',n2.outputs["Fac"],0.5))))
b.store("water_rel",b.M('MINIMUM',b.A("water_rel"),prel))
def dist(cx,cy):
    x=b.M('SUBTRACT',sep.outputs[0],cx); y=b.M('SUBTRACT',sep.outputs[1],cy)
    return b.M('SQRT',b.M('ADD',b.M('MULTIPLY',x,x),b.M('MULTIPLY',y,y)))
wobble=b.M('MULTIPLY',b.M('SUBTRACT',nz.outputs["Fac"],0.5),4.0)
dc=dist(*CAMP)
clear=b.M('MAXIMUM',b.INV(b.SS(b.M('ADD',dp,wobble),POND_R+1.5,POND_R+4.5)),b.INV(b.SS(b.M('ADD',dc,wobble),8.0,11.0)))
b.store("clearing",clear)
b.store("camp_trodden",b.INV(b.SS(b.M('ADD',dc,b.M('MULTIPLY',wobble,0.5)),2.6,5.2)))
b.store("camp_burnt",b.INV(b.SS(dist(*FIRE),0.55,0.95)))
ww=b.A("w_wood")
b.store("w_meadow",b.M('ADD',b.A("w_meadow"),b.M('MULTIPLY',ww,clear)))
b.store("w_wood",b.M('MULTIPLY',ww,b.INV(clear)))
b.done()

# ---- path cut: thin the plants on the path (after the masks)
g2=newgroup("hex_path_cut"); c=B(g2)
d=c.A("path_d")
core=c.INV(c.SS(d,0.45,0.9)); edge=c.M('MAXIMUM',c.INV(c.SS(d,0.9,1.8)),c.A("camp_trodden")); wide=c.INV(c.SS(d,2.0,3.4))
dry=c.SS(c.A("water_rel"),0.4,1.2)
c.store("camp_burnt",c.M('MULTIPLY',c.A("camp_burnt"),dry))
c.store("path_core",c.M('MULTIPLY',core,dry)); c.store("path_edge",c.M('MULTIPLY',edge,dry))
cut=c.INV(c.M('MAXIMUM',core,edge))
for nm in ["m_flowers","m_wheat","m_poppy","m_stubble","m_straw","m_tussock","m_heather","m_reeds"]:
    c.store(nm,c.M('MULTIPLY',c.A(nm),cut))
c.store("m_grass",c.M('MULTIPLY',c.A("m_grass"),c.INV(c.M('MAXIMUM',c.M('MAXIMUM',core,c.M('MULTIPLY',edge,0.55)),c.M('MULTIPLY',c.A("camp_trodden"),0.8)))))
c.store("m_trees",c.M('MULTIPLY',c.A("m_trees"),c.M('MULTIPLY',c.INV(wide),c.INV(c.A("clearing")))))
c.done()

def place(modname,group,after):
    if modname in ground.modifiers: ground.modifiers.remove(ground.modifiers[modname])
    m=ground.modifiers.new(modname,'NODES'); m.node_group=group
    idx=list(ground.modifiers).index(ground.modifiers[after])+1
    with bpy.context.temp_override(object=ground): bpy.ops.object.modifier_move_to_index(modifier=modname,index=idx)
    return m
fm=place("features",g,"borders"); getattr(fm.properties.inputs,sp_.identifier).value=path
place("path_cut",g2,"masks")

# ---- paint: pack path into ov_d
pg=bpy.data.node_groups["hex_paint_attrs"]; N=pg.nodes; L=pg.links
for n in [n for n in N if n.bl_idname=="GeometryNodeStoreNamedAttribute" and n.inputs["Name"].default_value=="ov_d"]:
    prev=n.inputs["Geometry"].links[0].from_socket; nxt=[l.to_socket for l in n.outputs[0].links]; N.remove(n)
    for t in nxt: L.new(prev,t)
go=[n for n in N if n.bl_idname=="NodeGroupOutput"][0]
last=go.inputs[0].links[0].from_socket
def NA(nm):
    a=N.new("GeometryNodeInputNamedAttribute"); a.data_type='FLOAT'; a.inputs["Name"].default_value=nm; return a.outputs["Attribute"]
cx=N.new("ShaderNodeCombineXYZ"); L.new(NA("path_core"),cx.inputs[0]); L.new(NA("path_edge"),cx.inputs[1]); L.new(NA("camp_burnt"),cx.inputs[2])
st=N.new("GeometryNodeStoreNamedAttribute"); st.data_type='FLOAT_VECTOR'; st.domain='POINT'; st.inputs["Name"].default_value="ov_d"
L.new(last,st.inputs["Geometry"]); L.new(cx.outputs[0],[i for i in st.inputs if i.name=="Value" and i.enabled][0]); L.new(st.outputs[0],go.inputs[0])

# ---- material: trodden grass, then bare earth
m=bpy.data.materials["mat_hex_ground"]; nt=m.node_tree; n=nt.nodes; l=nt.links
for x in [x for x in n if x.label.startswith("path_")]: n.remove(x)
em=[x for x in n if x.bl_idname=="ShaderNodeEmission"][0]
src=em.inputs["Color"].links[0].from_socket if em.inputs["Color"].links else [o for o in n["Mix.008"].outputs if o.identifier=="Result_Color"][0]
at=n.new("ShaderNodeAttribute"); at.attribute_name="ov_d"; at.label="path_attr"
sx=n.new("ShaderNodeSeparateXYZ"); sx.label="path_sep"; l.new(at.outputs["Vector"],sx.inputs[0])
def mix(a,col,f,label):
    x=n.new("ShaderNodeMix"); x.data_type='RGBA'; x.clamp_factor=True; x.label=label
    fa=[i for i in x.inputs if i.identifier=="Factor_Float"][0]; ia=[i for i in x.inputs if i.identifier=="A_Color"][0]; ib=[i for i in x.inputs if i.identifier=="B_Color"][0]
    l.new(f,fa); l.new(a,ia); ib.default_value=(*col,1)
    return [o for o in x.outputs if o.identifier=="Result_Color"][0]
c1=mix(src,(0.40,0.40,0.19),sx.outputs[1],"path_trodden")
c2=mix(c1,(0.40,0.31,0.19),sx.outputs[0],"path_earth")
c2=mix(c2,(0.11,0.09,0.07),sx.outputs[2],"path_burnt")
l.new(c2,em.inputs["Color"])
ground.update_tag(); bpy.context.view_layer.update()
result={"mods":[x.name for x in ground.modifiers][:12],"warn":[str(w.message) for md in ground.modifiers if md.type=='NODES' for w in md.node_warnings]}
