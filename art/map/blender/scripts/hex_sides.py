"""Raise the top edge of the tile sides (`hex_sides`) to the ground's height, so the soil
wall follows the dike and the sunken water at the map's rim. Run last."""
import bpy
from mathutils import Vector, kdtree
ground=bpy.data.objects["hex_ground"]; sides=bpy.data.objects["hex_sides"]
dg=bpy.context.evaluated_depsgraph_get(); ev=ground.evaluated_get(dg); me=ev.to_mesh()
kd=kdtree.KDTree(len(me.vertices))
for v in me.vertices: kd.insert(Vector((v.co.x,v.co.y,0)),v.index)
kd.balance()
height=[v.co.z for v in me.vertices]
ev.to_mesh_clear()
moved=0
for v in sides.data.vertices:
    if v.co.z>-1.0:     # a top-edge vertex (the bottom edge sits at -2.2)
        _,i,_=kd.find(Vector((v.co.x,v.co.y,0))); v.co.z=height[i]; moved+=1
sides.data.update()
result={"top_vertices":moved}
