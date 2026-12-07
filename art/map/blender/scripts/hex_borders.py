import bpy
w=bpy.data.node_groups["hex_weights"]
ts='RELATIVE'
g=bpy.data.node_groups.get("hex_borders") or bpy.data.node_groups.new("hex_borders",'GeometryNodeTree')
g.nodes.clear(); g.interface.clear()
I=g.interface
I.new_socket("Geometry",in_out='INPUT',socket_type='NodeSocketGeometry'); I.new_socket("Geometry",in_out='OUTPUT',socket_type='NodeSocketGeometry')
s_c=I.new_socket("Centres",in_out='INPUT',socket_type='NodeSocketObject')
s_w=I.new_socket("Warp",in_out='INPUT',socket_type='NodeSocketFloat'); s_w.default_value=5.0
N=g.nodes; L=g.links
gi=N.new("NodeGroupInput"); go=N.new("NodeGroupOutput")
def link(a,b): L.new(a,b)
def M(op,a,b=None,clamp=False):
    m=N.new("ShaderNodeMath"); m.operation=op; m.use_clamp=clamp
    for i,v in enumerate((a,b)):
        if v is None: continue
        if isinstance(v,(int,float)): m.inputs[i].default_value=v
        else: link(v,m.inputs[i])
    return m.outputs[0]
def V(op,a,b=None):
    m=N.new("ShaderNodeVectorMath"); m.operation=op
    for i,v in enumerate((a,b)):
        if v is None: continue
        if isinstance(v,(tuple,list)): m.inputs[i].default_value=v
        else: link(v,m.inputs[i])
    return m.outputs["Value"] if op in ('LENGTH','DOT_PRODUCT','DISTANCE') else m.outputs["Vector"]
def SAMPLE(geo,val,idx,dtype):
    s=N.new("GeometryNodeSampleIndex"); s.data_type=dtype; s.domain='POINT'
    link(geo,s.inputs["Geometry"]); link(val,s.inputs["Value"]); link(idx,s.inputs["Index"]); return s.outputs[0]
def CMP_I(a,b):
    c=N.new("FunctionNodeCompare"); c.data_type='INT'; c.operation='EQUAL'
    for i,v in enumerate((a,b)):
        if isinstance(v,int): c.inputs[i].default_value=v
        else: link(v,c.inputs[i])
    return c.outputs[0]
def BOOL(op,a,b=None):
    x=N.new("FunctionNodeBooleanMath"); x.operation=op; link(a,x.inputs[0])
    if b is not None: link(b,x.inputs[1])
    return x.outputs[0]
def SWF(cond,false,true):
    s=N.new("GeometryNodeSwitch"); s.input_type='FLOAT'; link(cond,s.inputs["Switch"])
    for nm,v in (("False",false),("True",true)):
        if isinstance(v,(int,float)): s.inputs[nm].default_value=v
        else: link(v,s.inputs[nm])
    return s.outputs[0]
def B2F(b): return SWF(b,0.0,1.0)
def CLS(k):
    ix=N.new("GeometryNodeIndexSwitch"); ix.data_type='INT'
    while len(ix.index_switch_items)<7: ix.index_switch_items.new()
    for i,v in enumerate([0,1,1,3,2,4,0]): ix.inputs[i+1].default_value=v
    link(k,ix.inputs["Index"]); return ix.outputs[0]
def SMOOTH01(v,a,b):
    r=N.new("ShaderNodeMapRange"); r.interpolation_type='SMOOTHSTEP'; link(v,r.inputs["Value"])
    for nm,x in (("From Min",a),("From Max",b)):
        if isinstance(x,(int,float)): r.inputs[nm].default_value=x
        else: link(x,r.inputs[nm])
    r.inputs["To Min"].default_value=1.0; r.inputs["To Max"].default_value=0.0; return r.outputs[0]
pos=N.new("GeometryNodeInputPosition").outputs[0]
nz=N.new("ShaderNodeTexNoise"); nz.noise_dimensions='3D'; nz.inputs["Scale"].default_value=0.07; nz.inputs["Detail"].default_value=2; nz.inputs["Roughness"].default_value=0.5
link(pos,nz.inputs["Vector"])
warp=V('MULTIPLY',V('SUBTRACT',nz.outputs["Color"],(0.5,0.5,0.5)),(1,1,0))
sc=N.new("ShaderNodeVectorMath"); sc.operation='SCALE'; link(warp,sc.inputs[0]); link(M('MULTIPLY',gi.outputs["Warp"],2.0),sc.inputs["Scale"])
q=V('ADD',pos,sc.outputs["Vector"])
oi=N.new("GeometryNodeObjectInfo"); oi.transform_space=ts; link(gi.outputs["Centres"],oi.inputs["Object"])
cg=oi.outputs["Geometry"]
kind=N.new("GeometryNodeInputNamedAttribute"); kind.data_type='INT'; kind.inputs["Name"].default_value="kind"
cpos=N.new("GeometryNodeInputPosition").outputs[0]
sn=N.new("GeometryNodeSampleNearest"); sn.domain='POINT'; link(cg,sn.inputs["Geometry"]); link(q,sn.inputs["Sample Position"])
i1=sn.outputs["Index"]
c1=SAMPLE(cg,cpos,i1,'FLOAT_VECTOR'); k1=SAMPLE(cg,kind.outputs["Attribute"],i1,'INT')
d1=V('DISTANCE',q,c1)
cl1=CLS(k1)
ds=N.new("GeometryNodeAttributeDomainSize"); ds.component='MESH'
link(cg,ds.inputs["Geometry"])
geo=gi.outputs["Geometry"]
def store(nm,val,dtype='FLOAT',src=None):
    global geo
    st=N.new("GeometryNodeStoreNamedAttribute"); st.data_type=dtype; st.domain='POINT'; st.inputs["Name"].default_value=nm
    link(geo if src is None else src,st.inputs["Geometry"]); link(val,[i for i in st.inputs if i.name=="Value" and i.enabled][0]); geo=st.outputs[0]
    return geo
def A(nm):
    a=N.new("GeometryNodeInputNamedAttribute"); a.data_type='FLOAT'; a.inputs["Name"].default_value=nm; return a.outputs["Attribute"]
names=["s%d"%k for k in range(7)]+["t_wall","t_hedge","t_margin","t_fence"]
for nm in names:
    v=N.new("FunctionNodeInputFloat") if False else None
    st=N.new("GeometryNodeStoreNamedAttribute"); st.data_type='FLOAT'; st.domain='POINT'; st.inputs["Name"].default_value="_"+nm
    link(geo,st.inputs["Geometry"]); [i for i in st.inputs if i.name=="Value" and i.enabled][0].default_value=99.0 if nm.startswith("t_") else 0.0; geo=st.outputs[0]
ri=N.new("GeometryNodeRepeatInput"); ro=N.new("GeometryNodeRepeatOutput"); ri.pair_with_output(ro)
ro.repeat_items.new('INT',"j")
link(ds.outputs["Point Count"],ri.inputs["Iterations"])
link(geo,ri.inputs["Geometry"])
geo=ri.outputs["Geometry"]
j=ri.outputs["j"]
cj=SAMPLE(cg,cpos,j,'FLOAT_VECTOR'); kj=SAMPLE(cg,kind.outputs["Attribute"],j,'INT'); clj=CLS(kj)
dj=V('DISTANCE',q,cj); Lc=M('MAXIMUM',V('DISTANCE',cj,c1),0.001)
tj=M('DIVIDE',M('SUBTRACT',M('MULTIPLY',dj,dj),M('MULTIPLY',d1,d1)),M('MULTIPLY',Lc,2.0))
same=CMP_I(kj,k1)
water=BOOL('OR',CMP_I(cl1,3),CMP_I(clj,3))
forest=BOOL('OR',CMP_I(cl1,4),CMP_I(clj,4))
ara=CMP_I(cl1,1); arb=CMP_I(clj,1)
a_and=BOOL('AND',ara,arb); a_or=BOOL('OR',ara,arb)
wheat_edge=BOOL('AND',BOOL('AND',BOOL('NOT',same),BOOL('NOT',forest)),BOOL('XOR',CMP_I(k1,1),CMP_I(kj,1)))
h=SWF(a_or,5.0,0.35); h=SWF(a_and,h,0.6); h=SWF(forest,h,1.5); h=SWF(water,h,2.0); h=SWF(wheat_edge,h,0.35); h=SWF(same,h,5.0)
bj=SMOOTH01(tj,0.0,h)
nsame=BOOL('NOT',same); nwater=BOOL('NOT',water)
basic=BOOL('AND',nsame,nwater)
wall=BOOL('AND',BOOL('AND',BOOL('AND',basic,BOOL('NOT',forest)),BOOL('XOR',ara,arb)),BOOL('NOT',wheat_edge))
hedge=BOOL('AND',basic,forest)
margin=BOOL('AND',basic,a_and)
for k in range(7):
    store("_s%d"%k,M('ADD',A("_s%d"%k),M('MULTIPLY',bj,B2F(CMP_I(kj,k)))))
for nm,cond in (("t_wall",wall),("t_hedge",hedge),("t_margin",margin),("t_fence",wheat_edge)):
    store("_"+nm,M('MINIMUM',A("_"+nm),SWF(cond,99.0,tj)))
link(geo,ro.inputs["Geometry"])
link(M('ADD',j,1.0),ro.inputs["j"])
geo=ro.outputs["Geometry"]
class _RO: pass
ro_=_RO()
tw=A("_t_wall"); th=A("_t_hedge"); tm=A("_t_margin"); tf=A("_t_fence")
verge=M('ADD',M('ADD',M('ADD',SMOOTH01(tw,0.3,1.0),SMOOTH01(tm,0.5,1.4)),SMOOTH01(th,0.9,2.2)),SMOOTH01(tf,0.3,1.0))
s=[A("_s%d"%k) for k in range(7)]
s0=M('ADD',s[0],M('MULTIPLY',verge,6.0))
tot=s0
for k in range(1,7): tot=M('ADD',tot,s[k])
kinds=["meadow","wheat","hay","pond","heath","wood","wet"]
for k in range(7): store("w_"+kinds[k],M('DIVIDE',s0 if k==0 else s[k],tot))
arable1=B2F(CMP_I(cl1,1)); forest1=B2F(CMP_I(cl1,4))
store("wall_s",M('MULTIPLY',tw,M('SUBTRACT',M('MULTIPLY',arable1,2.0),1.0)))
store("hedge_s",M('MULTIPLY',th,M('SUBTRACT',M('MULTIPLY',forest1,2.0),1.0)))
wheat1=B2F(CMP_I(k1,1))
store("fence_s",M('MULTIPLY',tf,M('SUBTRACT',M('MULTIPLY',wheat1,2.0),1.0)))
store("verge",M('MINIMUM',verge,1.0))
link(geo,go.inputs[0])
ground=bpy.data.objects["hex_ground"]
if "borders" in ground.modifiers: ground.modifiers.remove(ground.modifiers["borders"])
bm_=ground.modifiers.new("borders",'NODES'); bm_.node_group=g
idx=list(ground.modifiers).index(ground.modifiers["weights"])+1
with bpy.context.temp_override(object=ground): bpy.ops.object.modifier_move_to_index(modifier="borders",index=idx)
getattr(bm_.properties.inputs,s_c.identifier).value=bpy.data.objects["hex_centres"]
getattr(bm_.properties.inputs,s_w.identifier).value=4.0
dg=bpy.context.evaluated_depsgraph_get(); ground.update_tag(); bpy.context.view_layer.update(); dg=bpy.context.evaluated_depsgraph_get(); dg.update(); ev=ground.evaluated_get(dg); me=ev.to_mesh()
out={}
for nm in ["w_meadow","w_wheat","wall_s","hedge_s","fence_s","verge"]:
    a=me.attributes.get(nm)
    if a is None: out[nm]=None; continue
    v=[d.value for d in a.data]; out[nm]=(round(min(v),2),round(max(v),2),round(sum(v)/len(v),3))
ev.to_mesh_clear()
result={"warnings":[str(x.message) for x in bm_.node_warnings],"stats":out}
