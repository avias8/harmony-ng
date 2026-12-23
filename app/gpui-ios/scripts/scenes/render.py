"""Draws one scene of an activity as a portrait picture. See README.md.

python render.py SCENE WORK_DIR OUT.png [WIDTH] [HEIGHT] [SAMPLES]
"""
import bpy, random, sys, math
from math import radians as R, sin, cos, pi
from mathutils import Vector
kind, work, out = sys.argv[1:4]
W, H, samples = [int(v) for v in sys.argv[4:7]] or [900, 1286, 140]

bpy.ops.wm.read_factory_settings(use_empty=True)
S = bpy.context.scene
C = bpy.context.collection

def lin(h):
    def f(c):
        c /= 255
        return c/12.92 if c <= .04045 else ((c+.055)/1.055)**2.4
    return (f(h >> 16 & 255), f(h >> 8 & 255), f(h & 255), 1)

def mat(name, colour, rough=.35, metal=0., coat=0., emit=0., **kw):
    m = bpy.data.materials.new(name); m.use_nodes = True
    b = m.node_tree.nodes['Principled BSDF']
    b.inputs['Base Color'].default_value = lin(colour)
    b.inputs['Roughness'].default_value = rough
    b.inputs['Metallic'].default_value = metal
    b.inputs['Coat Weight'].default_value = coat
    b.inputs['Coat Roughness'].default_value = .08
    if emit:
        b.inputs['Emission Color'].default_value = lin(colour)
        b.inputs['Emission Strength'].default_value = emit
    return m

root = bpy.data.objects.new('root', None); C.objects.link(root)

def put(o, m, smooth=True):
    o.parent = root
    if m: o.data.materials.clear(); o.data.materials.append(m)
    if smooth and o.type == 'MESH':
        for p in o.data.polygons: p.use_smooth = True
    return o

def box(w, h, d, at, m, r=.06, seg=8, rot=(0, 0, 0)):
    """w: x, h: z (up), d: y (depth)."""
    bpy.ops.mesh.primitive_cube_add(size=1, location=at, rotation=rot)
    o = bpy.context.object; o.scale = (w, d, h)
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    b = o.modifiers.new('b', 'BEVEL'); b.width = min(r, w*.499, h*.499, d*.499); b.segments = seg; b.limit_method = 'NONE'
    o.modifiers.new('n', 'WEIGHTED_NORMAL')
    return put(o, m)

def slab(w, h, d, r, at, m, bevel=.02):
    """A rounded rectangle facing -y, with round corners of r and a small edge bevel."""
    c = bpy.data.curves.new('s', 'CURVE'); c.dimensions = '2D'; c.fill_mode = 'BOTH'
    s = c.splines.new('POLY'); pts = []
    for cx, cz, a in ((w/2-r, h/2-r, 0), (-w/2+r, h/2-r, 90), (-w/2+r, -h/2+r, 180), (w/2-r, -h/2+r, 270)):
        for i in range(17):
            t = R(a + 90*i/16); pts.append((cx+r*cos(t), cz+r*sin(t)))
    s.points.add(len(pts)-1)
    for p, (x, z) in zip(s.points, pts): p.co = (x, z, 0, 1)
    s.use_cyclic_u = True
    c.offset = -bevel; c.extrude = d/2-bevel; c.bevel_depth = bevel; c.bevel_resolution = 5
    o = bpy.data.objects.new('slab', c); C.objects.link(o)
    o.location = at; o.rotation_euler = (R(90), 0, 0)
    return put(o, m)

def cyl(r, d, at, m, bevel=.02, verts=160, axis='y'):
    bpy.ops.mesh.primitive_cylinder_add(radius=r, depth=d, vertices=verts, location=at,
        rotation=(R(90), 0, 0) if axis == 'y' else (0, 0, 0))
    o = bpy.context.object
    b = o.modifiers.new('b', 'BEVEL'); b.width = bevel; b.segments = 6; b.angle_limit = R(40)
    o.modifiers.new('n', 'WEIGHTED_NORMAL')
    return put(o, m)

def lathe(profile, at, m, steps=192):
    """Turns (radius, depth) points around the y axis; depth towards the viewer."""
    vs, fs = [], []
    n = len(profile)
    for i in range(steps):
        t = 2*pi*i/steps
        vs += [(r*cos(t), -d, r*sin(t)) for r, d in profile]
    for i in range(steps):
        for j in range(n-1):
            a, b = i*n+j, ((i+1) % steps)*n+j
            fs.append((a, b, b+1, a+1))
    me = bpy.data.meshes.new('l'); me.from_pydata(vs, [], fs); me.update()
    o = bpy.data.objects.new('lathe', me); C.objects.link(o); o.location = at
    bpy.context.view_layer.objects.active = o
    o = put(o, m)
    e = o.modifiers.new('e', 'EDGE_SPLIT'); e.split_angle = R(50)
    return o

def torus(R1, r2, at, m):
    bpy.ops.mesh.primitive_torus_add(major_radius=R1, minor_radius=r2, major_segments=160, minor_segments=24,
        location=at, rotation=(R(90), 0, 0))
    return put(bpy.context.object, m)

def screen(stops_a, stops_b, strength, rot=0.6):
    """An emissive picture: two colour ramps mixed by soft waves."""
    m = bpy.data.materials.new('screen'); m.use_nodes = True; t = m.node_tree; n = t.nodes; n.clear()
    co = n.new('ShaderNodeTexCoord'); mp = n.new('ShaderNodeMapping'); mp.inputs['Rotation'].default_value = (0, 0, rot)
    t.links.new(co.outputs['Object'], mp.inputs['Vector'])
    w = n.new('ShaderNodeTexWave'); w.inputs['Scale'].default_value = .32; w.inputs['Distortion'].default_value = 3.2
    w.inputs['Detail'].default_value = 0; w.inputs['Detail Scale'].default_value = .7; w.bands_direction = 'Y'
    t.links.new(mp.outputs['Vector'], w.inputs['Vector'])
    def ramp(stops, src):
        r = n.new('ShaderNodeValToRGB'); e = r.color_ramp.elements; r.color_ramp.interpolation = 'EASE'
        while len(e) < len(stops): e.new(.5)
        for el, (p, c) in zip(e, stops): el.position = p; el.color = lin(c)
        t.links.new(src, r.inputs[0]); return r
    a = ramp(stops_a, w.outputs['Fac'])
    g = n.new('ShaderNodeSeparateXYZ'); t.links.new(co.outputs['Object'], g.inputs[0])
    mr = n.new('ShaderNodeMapRange'); mr.inputs['From Min'].default_value = -1.7; mr.inputs['From Max'].default_value = 1.7
    t.links.new(g.outputs['X'], mr.inputs[0])
    b = ramp(stops_b, mr.outputs[0])
    mx = n.new('ShaderNodeMix'); mx.data_type = 'RGBA'; mx.blend_type = 'SCREEN'; mx.inputs[0].default_value = .8
    t.links.new(a.outputs[0], mx.inputs[6]); t.links.new(b.outputs[0], mx.inputs[7])
    em = n.new('ShaderNodeEmission'); em.inputs[1].default_value = strength
    t.links.new(mx.outputs[2], em.inputs[0])
    gl = n.new('ShaderNodeBsdfGlossy'); gl.inputs['Roughness'].default_value = .12
    lw = n.new('ShaderNodeLayerWeight'); lw.inputs[0].default_value = .12
    ms = n.new('ShaderNodeMixShader'); t.links.new(lw.outputs['Fresnel'], ms.inputs[0])
    t.links.new(em.outputs[0], ms.inputs[1]); t.links.new(gl.outputs[0], ms.inputs[2])
    o = n.new('ShaderNodeOutputMaterial'); t.links.new(ms.outputs[0], o.inputs[0])
    return m

def grad(stops, strength, axis='Y', lo=-1.1, hi=1.1, rot=0):
    """An emissive picture of one gradient, with a little gloss."""
    m = bpy.data.materials.new('grad'); m.use_nodes = True; t = m.node_tree; n = t.nodes; n.clear()
    co = n.new('ShaderNodeTexCoord'); mp = n.new('ShaderNodeMapping'); mp.inputs['Rotation'].default_value = (0, 0, rot)
    t.links.new(co.outputs['Object'], mp.inputs['Vector'])
    g = n.new('ShaderNodeSeparateXYZ'); t.links.new(mp.outputs[0], g.inputs[0])
    mr = n.new('ShaderNodeMapRange'); mr.inputs['From Min'].default_value = lo; mr.inputs['From Max'].default_value = hi
    t.links.new(g.outputs[axis], mr.inputs[0])
    r = n.new('ShaderNodeValToRGB'); e = r.color_ramp.elements; r.color_ramp.interpolation = 'EASE'
    while len(e) < len(stops): e.new(.5)
    for el, (p, c) in zip(e, stops): el.position = p; el.color = lin(c)
    t.links.new(mr.outputs[0], r.inputs[0])
    em = n.new('ShaderNodeEmission'); em.inputs[1].default_value = strength; t.links.new(r.outputs[0], em.inputs[0])
    gl = n.new('ShaderNodeBsdfGlossy'); gl.inputs['Roughness'].default_value = .14
    ms = n.new('ShaderNodeMixShader'); ms.inputs[0].default_value = .05
    t.links.new(em.outputs[0], ms.inputs[1]); t.links.new(gl.outputs[0], ms.inputs[2])
    o = n.new('ShaderNodeOutputMaterial'); t.links.new(ms.outputs[0], o.inputs[0])
    return m
def area(at, to, colour, power, s, s2=None):
    l = bpy.data.lights.new('a', 'AREA'); l.energy = power; l.color = lin(colour)[:3]; l.size = s
    if s2: l.shape = 'RECTANGLE'; l.size_y = s2
    o = bpy.data.objects.new('a', l); C.objects.link(o); o.location = at
    o.rotation_euler = (Vector(to)-Vector(at)).to_track_quat('-Z', 'Y').to_euler()
    o.visible_camera = False
def world(c,s):
    w=bpy.data.worlds.new('w'); S.world=w; w.use_nodes=True; b=w.node_tree.nodes['Background']; b.inputs[0].default_value=lin(c); b.inputs[1].default_value=s
def cam(at,to,lens,focus=None,f=2.8,shift=(0,0)):
    c=bpy.data.cameras.new('c'); o=bpy.data.objects.new('c',c); C.objects.link(o); o.location=at
    o.rotation_euler=(Vector(to)-Vector(at)).to_track_quat('-Z','Y').to_euler(); c.lens=lens; c.sensor_fit='HORIZONTAL'
    c.shift_x,c.shift_y=shift; S.camera=o
    if focus: c.dof.use_dof=True; c.dof.focus_distance=(Vector(focus)-Vector(at)).length; c.dof.aperture_fstop=f
def picture(path,w,h,at,strength,rot=(R(90),0,0)):
    bpy.ops.mesh.primitive_plane_add(size=1,location=at,rotation=rot); o=bpy.context.object; o.scale=(w,h,1)
    m=bpy.data.materials.new('p'); m.use_nodes=True; t=m.node_tree; n=t.nodes; n.clear()
    i=n.new('ShaderNodeTexImage'); i.image=bpy.data.images.load(path); e=n.new('ShaderNodeEmission'); e.inputs[1].default_value=strength
    q=n.new('ShaderNodeOutputMaterial'); t.links.new(i.outputs[0],e.inputs[0]); t.links.new(e.outputs[0],q.inputs[0]); o.data.materials.append(m); return o
def model(name,at,rot=0,scale=1):
    old=set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=f'{work}/{name}/{name}.gltf')
    new=[o for o in bpy.data.objects if o not in old]; e=bpy.data.objects.new(name,None); C.objects.link(e)
    for o in new:
        if o.parent is None: o.parent=e
    e.location=at; e.rotation_euler=(0,0,R(rot)); e.scale=(scale,)*3; return e
def haze(size,at,density,colour=0xffffff,an=.5):
    bpy.ops.mesh.primitive_cube_add(size=1,location=at); o=bpy.context.object; o.scale=size
    m=bpy.data.materials.new('h'); m.use_nodes=True; t=m.node_tree; n=t.nodes; n.clear()
    v=n.new('ShaderNodeVolumePrincipled'); v.inputs['Color'].default_value=lin(colour); v.inputs['Density'].default_value=density; v.inputs['Anisotropy'].default_value=an
    q=n.new('ShaderNodeOutputMaterial'); t.links.new(v.outputs[0],q.inputs['Volume']); o.data.materials.append(m)
def noisy(m,scale,strength,rough=None):
    t=m.node_tree; n=t.nodes; b=n['Principled BSDF']; k=n.new('ShaderNodeTexNoise'); k.inputs['Scale'].default_value=scale; k.inputs['Detail'].default_value=6
    co=n.new('ShaderNodeTexCoord'); t.links.new(co.outputs['Object'],k.inputs['Vector'])
    u=n.new('ShaderNodeBump'); u.inputs['Strength'].default_value=strength; u.inputs['Distance'].default_value=.01; t.links.new(k.outputs[0],u.inputs['Height']); t.links.new(u.outputs[0],b.inputs['Normal'])
    if rough:
        r=n.new('ShaderNodeMapRange'); r.inputs[3].default_value,r.inputs[4].default_value=rough; t.links.new(k.outputs[0],r.inputs[0]); t.links.new(r.outputs[0],b.inputs['Roughness'])
    return m
if kind=='cinema':
    world(0x0a0c18,.03)
    picture(f'{work}/view-cinema.jpg',9.2,4.18,(0,14,3.55),2.1)
    blk=mat('b',0x050506,.8); box(11,6.4,.2,(0,14.2,3.6),blk)
    red=noisy(mat('velvet',0xa0121c,.8),60,.25); b=red.node_tree.nodes['Principled BSDF']; b.inputs['Sheen Weight'].default_value=.8; b.inputs['Sheen Tint'].default_value=lin(0xff8a7a)
    arm=mat('arm',0x0b0a0c,.35)
    for r in range(7):
        y=1.7+r*1.35; z=.62-r*.17
        for i in range(-7,8):
            x=i*.66+(.33 if r%2 else 0); yy=y+.012*x*x
            box(.57,.86,.17,(x,yy,z),red,.085,6,(R(-9),0,-x*.02)); box(.44,.27,.15,(x,yy-.02,z+.44),red,.07,6,(R(-9),0,-x*.02))
            box(.07,.09,.5,(x+.33,yy+.2,z-.05),arm,.03,4)
    wall=noisy(mat('wall',0x2a0c12,.8),8,.2); floor=mat('fl',0x0c0a0c,.6)
    for s in (-1,1):
        for i in range(9): box(.35,7,1.25,(s*6.1,2+i*1.42,2.4),wall,.05,3,(0,0,s*R(12)))
        for i in range(3):
            y=4.4+i*2.84; cyl(.07,.3,(s*5.75,y,3.0),mat(f'l{s}{i}',0xffa050,.4,emit=14),.01,axis='z'); area((s*5.6,y,3.2),(s*6.2,y,5),0xff9a48,9,.2)
    box(14,.1,20,(0,7,-1.6),floor,.01); box(14,.1,20,(0,7,6.9),wall,.01)
    haze((13,16,8.4),(0,7.5,2.6),.004,0xffd0b0)
    sp=bpy.data.lights.new('sp','SPOT'); sp.energy=2600; sp.color=(1,.82,.6); sp.spot_size=R(34); sp.spot_blend=.25; sp.shadow_soft_size=.02; so=bpy.data.objects.new('sp',sp); C.objects.link(so); so.location=(.6,-.3,5.2); so.rotation_euler=(Vector((0,14,3.55))-Vector(so.location)).to_track_quat('-Z','Y').to_euler()
    area((0,3,6.6),(0,4,0),0x6a4cff,60,6,6)
    area((0,13.6,3.6),(0,0,.6),0xff7a48,700,8,3.6)
    cam((-1.0,.1,1.75),(-.15,14,2.55),43,(0,5.2,.8),1.0,(0,-.27))
elif kind=='living':
    world(0x0a0f24,.05)
    wall=noisy(mat('wall',0x39405a,.9),30,.12); box(9,5,.1,(0,3.1,2),wall,.01)
    wood=noisy(mat('floor',0x3a2a22,.35),5,.05,(.25,.5)); box(9,.1,9,(0,0,-.05),wood,.01)
    model('modern_wooden_cabinet',(0,2.7,0),0,1.12)
    blk=mat('blk',0x060608,.25,.3); slab(2.06,1.2,.04,.025,(0,2.62,1.5),blk,.006); picture(f'{work}/view-living.jpg',2.02,1.136,(0,2.594,1.505),2.4)
    area((0,2.9,1.5),(0,3.2,1.5),0x7a4cff,150,2.0,1.1)
    for x in (-1.15,1.15): area((x,2.95,1.5),(x*1.2,3.2,1.5),0x8a4dff,30,.1,1.4)
    model('potted_plant_01',(1.32,2.55,0),30,1.0); model('brass_vase_03',(-.85,2.66,.55),0,.8)
    model('modern_coffee_table_01',(.1,.75,0),4,1.0)
    model('potted_plant_04',(.42,.8,.42),0,1.0)
    lampm=mat('lamp',0xffb066,.5,emit=9); 
    bpy.ops.mesh.primitive_uv_sphere_add(radius=.13,location=(-1.3,2.62,.72)); put(bpy.context.object,lampm); area((-1.3,2.4,.8),(-1.3,3.1,1.1),0xffa050,22,.25)
    area((-2.6,.4,2.3),(0,1.6,.4),0x5a6cff,40,1.6); area((2.6,-.6,2.2),(.2,1.4,.3),0xff7ab0,16,1.4)
    model('sofa_02',(-.2,-1.55,-.12),180,1.0)
    area((0,2.4,1.5),(0,-1,.4),0xc890ff,26,1.9,1.0)
    cam((.75,-2.35,1.3),(0.0,2.6,1.13),58,(0,2.6,1.5),1.0,(0,-.17))
elif kind=='record':
    world(0x140a08,.05)
    # Up is z. The record lies flat; its grooves are rings that catch the light.
    m=mat('rec',0x050505,.24); t=m.node_tree; n=t.nodes; b=n['Principled BSDF']; b.inputs['Anisotropic'].default_value=.75
    tg=n.new('ShaderNodeTangent'); tg.direction_type='RADIAL'; tg.axis='Z'; t.links.new(tg.outputs[0],b.inputs['Tangent'])
    co=n.new('ShaderNodeTexCoord'); ln=n.new('ShaderNodeVectorMath'); ln.operation='LENGTH'; t.links.new(co.outputs['Object'],ln.inputs[0])
    nz=n.new('ShaderNodeTexNoise'); nz.noise_dimensions='1D'; nz.inputs['Scale'].default_value=130; nz.inputs['Detail'].default_value=5; t.links.new(ln.outputs['Value'],nz.inputs['W'])
    bp=n.new('ShaderNodeBump'); bp.inputs['Strength'].default_value=.55; bp.inputs['Distance'].default_value=.004; t.links.new(nz.outputs[0],bp.inputs['Height']); t.links.new(bp.outputs[0],b.inputs['Normal'])
    rr=n.new('ShaderNodeMapRange'); rr.inputs[3].default_value=.12; rr.inputs[4].default_value=.42; t.links.new(nz.outputs[0],rr.inputs[0]); t.links.new(rr.outputs[0],b.inputs['Roughness'])
    cyl(1.5,.02,(0,0,0),m,.006,256,'z')
    lead=mat('lead',0x060606,.08,coat=.5)
    for q in (.82,1.07,1.29): 
        bpy.ops.mesh.primitive_torus_add(major_radius=q,minor_radius=.007,major_segments=256,minor_segments=8,location=(0,0,.0085)); o=bpy.context.object; o.scale=(1,1,.3); put(o,lead)
    cyl(.5,.004,(0,0,.012),mat('label',0xd9551e,.55),.001,128,'z'); cyl(.36,.002,(0,0,.0155),mat('label2',0xf4d9a8,.6),.0005,128,'z'); cyl(.31,.002,(0,0,.0165),mat('label3',0xd9551e,.55),.0005,128,'z')
    st=mat('steel',0xd8d4d0,.18,1); cyl(.036,.12,(0,0,.06),st,.02,64,'z')
    cyl(1.62,.08,(0,0,-.052),mat('pl',0x1a1a1c,.3,.8),.01,256,'z')
    wd=noisy(mat('plinth',0x2a140a,.4),4,.05,(.2,.5)); box(5,.3,4,(0,0,-.35),wd,.05)
    # The arm: a tube, its headshell and the cartridge on the groove.
    p=Vector((.16,-1.0,.03)); d=Vector((1.0,.72,0)).normalized(); ang=math.atan2(d.y,d.x)
    e=bpy.data.objects.new('arm',None); C.objects.link(e); e.location=p; e.rotation_euler=(0,R(-5),ang)
    def on(o): o.parent=e; return o
    dk=mat('dk',0x0d0d10,.3,.2,.4)
    on(box(.2,.09,.11,(.05,0,.10),dk,.012)); on(box(.09,.03,.05,(.0,0,.045),mat('sty',0xe06a24,.25,0,.6),.008)); on(cyl(.008,.05,(-.015,0,.02),st,.002,24,'z'))
    on(box(.36,.018,.13,(.12,0,.165),dk,.008)); on(box(.13,.012,.02,(-.09,.05,.17),st,.005))
    o=on(cyl(.028,3,(1.75,0,.19),st,.004,48,'z')); o.rotation_euler=(0,R(90),0); o=on(cyl(.045,.12,(.32,0,.18),st,.01,48,'z')); o.rotation_euler=(0,R(90),0)
    for x in (.03,.1): on(cyl(.014,.02,(x,0,.18),st,.004,24,'z'))
    area((-1.6,2.6,1.1),(0,0,0),0xff8a3c,130,.5,1.6); area((2.4,1.4,1.6),(.3,-.8,0),0xffd6a8,28,.35,.8); area((-2.4,-1.2,.7),(0,-.8,0),0xc02a5a,60,.4,1.2)
    for i,(x,y,z,c) in enumerate(((-1.6,5,1.3,0xff9a4a),(-.5,5.6,1.0,0xffb870),(.8,5.2,1.55,0xff6a3a),(1.9,5.7,.9,0xffa860),(.2,6.2,2.0,0xff4a5a),(-2.3,6,2.1,0xff8038))):
        bpy.ops.mesh.primitive_uv_sphere_add(radius=.05,location=(x,y,z)); put(bpy.context.object,mat(f'k{i}',c,.5,emit=60))
    cam((-.42,-2.25,.86),(.12,-.35,-.05),50,(.16,-1.0,.05),1.1*.35,(.03,-.13))
elif kind=='game':
    world(0x0a0820,.04)
    half=[(0,.92),(.62,.95),(1.12,.98),(1.62,.7),(1.88,.02),(2.02,-.72),(1.86,-1.22),(1.4,-1.2),(.98,-.66),(.6,-.42),(0,-.4)]
    pts=half+[(-x,z) for x,z in half[-2:0:-1]]
    cu=bpy.data.curves.new('g','CURVE'); cu.dimensions='2D'; cu.fill_mode='BOTH'; cu.resolution_u=24
    s=cu.splines.new('BEZIER'); s.bezier_points.add(len(pts)-1); s.use_cyclic_u=True
    for p,(x,z) in zip(s.bezier_points,pts): p.co=(x,z,0); p.handle_left_type=p.handle_right_type='AUTO'
    cu.offset=-.3; cu.extrude=.06; cu.bevel_depth=.3; cu.bevel_resolution=10
    o=bpy.data.objects.new('g',cu); C.objects.link(o); bpy.context.view_layer.objects.active=o; o.select_set(True)
    bpy.ops.object.convert(target='MESH'); o=bpy.context.object
    rm=o.modifiers.new('r','REMESH'); rm.mode='VOXEL'; rm.voxel_size=.02; rm.use_smooth_shade=True
    sm=o.modifiers.new('s','SMOOTH'); sm.factor=.5; sm.iterations=16
    o.rotation_euler=(R(90),0,0); put(o,noisy(mat('shell',0x3a3b46,.38),220,.12))
    dark=mat('dk',0x08080a,.5); gloss=mat('gl',0x0a0a0e,.16,0,1); rub=noisy(mat('rub',0x0a0a0c,.6),160,.2); top=-.35
    def stick(x,z,c):
        torus(.33,.03,(x,top,z),mat('ring'+c,int(c,16),.3,emit=6)); cyl(.31,.05,(x,top+.01,z),dark,.01); cyl(.13,.22,(x,top-.1,z),dark,.02)
        lathe([(0,.2),(.12,.2),(.17,.21),(.21,.24),(.245,.24),(.27,.2),(.27,.14),(.2,.1),(0,.1)],(x,top-.04,z),rub)
    stick(-1.12,.38,'22d3ff'); stick(.58,-.16,'ff2fa0')
    slab(.5,.17,.12,.05,(-.58,top-.02,-.16),gloss,.025); slab(.17,.5,.12,.05,(-.58,top-.021,-.16),gloss,.025)
    for dx,dz in ((0,.25),(.25,0),(-.25,0),(0,-.25)): cyl(.112,.14,(1.16+dx,top-.02,.4+dz),gloss,.045); torus(.05,.009,(1.16+dx,top-.095,.4+dz),mat(f'w{dx}{dz}',0xcfd4ff,.4,emit=2.2))
    cyl(.13,.05,(0,top,.52),gloss,.02)
    for x in (-.32,.32): slab(.15,.07,.06,.034,(x,top,.2),gloss,.012)
    root.rotation_euler=(R(-62),0,R(-22)); root.location=(0,0,1.0)
    root=bpy.data.objects.new('r2',None); C.objects.link(root)
    tb=noisy(mat('table',0x08080c,.14),12,.02,(.08,.22)); box(16,.1,16,(0,3,-.06),tb,.01)
    area((-3.6,2.2,1.5),(0,0,.4),0x12b8ff,170,.5,2.6); area((3.6,2.4,1.4),(0,0,.4),0xff1f8a,190,.5,2.6); area((0,-1,4.5),(0,0,.3),0xa9a0ff,150,2.6); [o for o in bpy.data.objects if o.type=='LIGHT'][-1].visible_glossy=False; area((-2.6,-3.2,2.6),(-.3,0,1),0x2aa8ff,55,1.6); area((2.8,-3.0,2.0),(.6,0,1),0xff3f9a,45,1.4)
    for i,(x,z,c,l) in enumerate(((-2.7,1.6,0x18c8ff,3.0),(2.9,1.7,0xff2f9a,3.2))): box(.07,l,.07,(x,6.4,z),mat(f'n{i}',c,.4,emit=26),.03)
    rnd=random.Random(5)
    for i in range(22):
        bpy.ops.mesh.primitive_uv_sphere_add(radius=.09,location=(rnd.uniform(-4,4),rnd.uniform(9,15),rnd.uniform(.6,6))); put(bpy.context.object,mat(f'q{i}',rnd.choice((0x18c8ff,0xff2f9a,0x7a4cff,0xff7ac0)),.4,emit=rnd.uniform(5,16)))
    cam((-.75,-5.6,3.6),(0.0,.35,.62),46,(.3,-.5,1.2),.2,(0,-.17))
elif kind=='evening':
    world(0x0a1418,.06)
    wall=noisy(mat('wall',0x4e5a72,.9),30,.12); box(9,5,.1,(0,3.1,2),wall,.01); box(.1,5,9,(-2.75,0,2),wall,.01)
    wood=noisy(mat('floor',0x5a3c28,.35),5,.05,(.25,.5)); box(9,.1,9,(0,0,-.05),wood,.01)
    model('modern_wooden_cabinet',(.25,2.7,0),0,1.05)
    slab(1.9,1.1,.04,.025,(.25,2.62,1.42),mat('blk',0x060608,.25,.3),.006); picture(f'{work}/view-evening.jpg',1.86,1.046,(.25,2.594,1.425),2.0)
    area((.25,2.3,1.42),(.25,-1,.4),0x9ad8ff,34,1.8,1.0)
    st=mat('st',0x1a1a1c,.3,.8); cyl(.014,1.75,(-1.35,2.45,.87),st,.003,24,'z'); cyl(.15,.02,(-1.35,2.45,.01),st,.005,48,'z')
    sh=mat('shade',0xffc27a,.8,emit=3.2); cyl(.2,.3,(-1.35,2.45,1.82),sh,.01,96,'z'); area((-1.35,2.25,1.7),(-1.2,1.5,0),0xffa050,45,.35); area((-1.35,2.5,2.0),(-1.35,3.1,2.8),0xffa050,26,.3)
    model('potted_plant_01',(1.55,2.5,0),70,1.05); model('mid_century_lounge_chair',(-.72,.95,0),150,1.0)
    area((2.6,-1,2.4),(-.4,1,.5),0xffb070,34,1.4); area((-2.4,-.8,2.2),(-.5,1,.6),0x3ab0c0,22,1.2)
    cam((1.15,-2.3,1.38),(-.02,2.6,1.05),50,(.1,2.4,1.4),1.6,(0,-.15))
elif kind=='speaker':
    world(0x120814,.05)
    wd=noisy(mat('case',0x2a1420,.28,coat=.6),6,.03,(.2,.4)); tbl=noisy(mat('table',0x0c080c,.2),10,.02,(.12,.3)); box(12,.1,12,(0,2,-.05),tbl,.01)
    rub=mat('rub',0x08080a,.55); al=mat('al',0xd0ccd2,.22,1); 
    cone=mat('cone',0xd9722e,.42,.35); t=cone.node_tree; n=t.nodes; co=n.new('ShaderNodeTexCoord'); wv=[]
    for ax in ('X','Z'):
        w=n.new('ShaderNodeTexWave'); w.bands_direction=ax; w.inputs['Scale'].default_value=9; t.links.new(co.outputs['Object'],w.inputs['Vector']); wv.append(w)
    ad=n.new('ShaderNodeMath'); t.links.new(wv[0].outputs['Fac'],ad.inputs[0]); t.links.new(wv[1].outputs['Fac'],ad.inputs[1])
    bp=n.new('ShaderNodeBump'); bp.inputs['Strength'].default_value=.35; bp.inputs['Distance'].default_value=.006; t.links.new(ad.outputs[0],bp.inputs['Height']); t.links.new(bp.outputs[0],n['Principled BSDF'].inputs['Normal'])
    def unit(x,y,turn):
        global root
        root=bpy.data.objects.new('sp',None); C.objects.link(root)
        b0=box(1.5,2.5,1.6,(0,.8,1.27),wd,.05)
        for z,r in ((.95,.525),(1.98,.3)):
            bpy.ops.mesh.primitive_cylinder_add(radius=r,depth=.9,vertices=160,location=(0,.05,z),rotation=(R(90),0,0)); cc=bpy.context.object; cc.parent=root; cc.hide_render=True
            bo=b0.modifiers.new('h','BOOLEAN'); bo.object=cc; bo.operation='DIFFERENCE'
        cyl(.6,.02,(0,.4,.95),rub,.001); cyl(.33,.02,(0,.4,1.98),rub,.001)
        lathe([(0,-.05),(.0,-.05),(.09,-.06),(.13,-.1),(.15,-.2)],(0,0,.95),al)
        lathe([(.14,-.2),(.25,-.13),(.36,-.05),(.42,-.01)],(0,0,.95),cone)
        lathe([(.42,-.01),(.44,.03),(.475,.045),(.51,.03),(.53,0)],(0,0,.95),rub)
        lathe([(.53,-.02),(.53,.03),(.6,.035),(.62,.02),(.625,-.02)],(0,0,.95),al)
        lathe([(0,.075),(.05,.068),(.09,.045),(.115,.01),(.12,0)],(0,0,1.98),mat('dome',0xff9a50,.25,.6))
        lathe([(.12,0),(.15,-.03),(.27,.03),(.31,.035),(.33,.02),(.335,-.02)],(0,0,1.98),mat('tw',0x111114,.3,.5))
        for q in range(6): cyl(.018,.02,(.575*cos(R(60*q+30)),-.035,.95+.575*sin(R(60*q+30))),rub,.004,24)
        root.location=(x,y,0); root.rotation_euler=(0,0,R(turn))
    unit(-.05,0,-26); unit(1.9,3.4,-18)
    area((-3.0,-1.6,2.8),(0,0,1.2),0xff8a50,210,.9,2.2); area((3,1.2,2.2),(0,0,1.2),0xff2f7a,260,.5,2.6); area((-2.8,2.2,2.4),(0,.4,1.2),0x7a3cff,200,.5,2.6); area((.6,-3.4,3.4),(0,0,1.2),0xffd8c8,170,1.0)
    rnd=random.Random(3)
    for i in range(16):
        bpy.ops.mesh.primitive_uv_sphere_add(radius=.09,location=(rnd.uniform(-4,5),rnd.uniform(9,14),rnd.uniform(.4,5))); put(bpy.context.object,mat(f'k{i}',rnd.choice((0xff5a8a,0xff9a50,0x8a4cff)),.4,emit=rnd.uniform(5,16)))
    cam((-1.5,-4.4,2.0),(.05,0,1.38),56,(-.1,-.1,1.1),.35,(0,-.16))
elif kind=='lamp':
    world(0x080a18,.12)
    wall=noisy(mat('wall',0x2c3358,.9),30,.12); box(9,5,.1,(0,2.4,2),wall,.01); box(9,.1,9,(0,0,-.05),noisy(mat('floor',0x3a281e,.35),5,.05,(.25,.5)),.01)
    model('mid_century_lounge_chair',(-.38,1.35,0),158,1.0); model('side_table_tall_01',(.52,1.55,0),0,.72); model('potted_plant_04',(.52,1.52,.56),40,1.1); model('potted_plant_01',(-1.25,2.0,0),10,1.1)
    st=mat('st',0x141416,.3,.8); cyl(.006,1.6,(.36,1.35,2.62),st,.001,16,'z'); cyl(.05,.05,(.36,1.35,1.81),mat('br',0xb8863a,.25,1),.01,48,'z')
    bpy.ops.mesh.primitive_uv_sphere_add(radius=.2,location=(.36,1.35,1.6),segments=96,ring_count=48); put(bpy.context.object,mat('globe',0xffb765,.4,emit=5.5)); bpy.context.object.visible_shadow=False
    l=bpy.data.lights.new('g','POINT'); l.energy=190; l.color=lin(0xffa65a)[:3]; l.shadow_soft_size=.21; o=bpy.data.objects.new('g',l); C.objects.link(o); o.location=(.36,1.35,1.6)
    area((-2.6,-.6,2.6),(-.4,1.4,.4),0x5a7cff,110,1.6)
    cam((.1,-2.2,1.3),(.04,1.5,1.1),50,(.2,1.4,1.1),1.4,(0,-.17))
elif kind=='desk':
    world(0x080c1c,.06)
    box(9,5,.1,(0,1.5,2),noisy(mat('wall',0x27304e,.9),30,.12),.01); box(3.2,.05,1.3,(0,.45,.72),noisy(mat('desk',0x4a2e1e,.3),5,.04,(.2,.45)),.01)
    blk=mat('blk',0x07070a,.3,.3); slab(1.06,.6,.03,.02,(0,.7,1.2),blk,.005); picture(f'{work}/view-evening.jpg',1.03,.579,(0,.683,1.202),2.0)
    cyl(.022,.3,(0,.76,.9),blk,.004,32,'z'); slab(.3,.2,.012,.04,(0,.7,.752),blk,.004).rotation_euler=(0,0,0)
    area((0,.8,1.2),(0,1.6,1.2),0x2a7cff,34,1.1,.6); area((0,.6,1.2),(0,-1,.6),0xa8ccff,9,1.0,.55)
    box(.62,.022,.2,(-.02,.2,.757),mat('kb',0x101015,.4),.008,4); key=mat('key',0x1a1a22,.5); 
    box(.6,.004,.185,(-.02,.2,.7695),mat('kl',0x7a4cff,.5,emit=3),.001,2)
    for r in range(5):
        for k in range(14): box(.036,.014,.03,(-.02-.279+k*.0429,.2-.074+r*.037,.777),key,.005,3)
    lm=model('desk_lamp_arm_01',(.72,.62,.745),200,.75)
    box(.06,.03,.1,(.42,.2,.762),mat('ms',0x15151b,.35),.014,8); model('potted_plant_04',(-.66,.55,.745),0,.9)
    area((.62,.35,1.35),(.3,.3,.75),0xffa24a,9,.12); area((-1.7,-.7,1.9),(0,.4,.8),0xff4aa0,14,.9); area((1.8,-.4,1.8),(0,.4,.8),0x2a8cff,14,.9)
    cam((.42,-1.15,1.3),(-.0,.62,1.06),48,(0,.6,1.15),1.0,(0,-.17))
elif kind=='morning':
    world(0x9ab8e0,.12)
    wl=noisy(mat('wall',0xb8a898,.9),30,.1)
    for w,h,x,z in ((3,5,-2.45,2),(3,5,2.45,2),(2,1.2,0,.1),(2,1.6,0,3.3)): box(w,h,.16,(x,2.4,z),wl,.01)
    box(9,.1,9,(0,0,-.05),noisy(mat('floor',0x8a6242,.35),5,.05,(.25,.5)),.01)
    picture(f'{work}/view-morning.jpg',4.4,2.5,(0,4.2,1.75),2.6)
    fr=mat('fr',0x2a2220,.5)
    for x in (-.95,0,.95): box(.05,1.85,.08,(x,2.36,1.6),fr,.008,3)
    for z in (.7,2.5): box(1.95,.05,.08,(0,2.36,z),fr,.008,3)
    box(2.1,.04,.3,(0,2.24,.68),mat('sill',0xd8c8b8,.4),.008,3)
    cu=mat('cur',0xffe8d0,.9); b=cu.node_tree.nodes['Principled BSDF']; b.inputs['Transmission Weight'].default_value=0; 
    for s in (-1,1):
        vs=[];fs=[];N=90
        for i in range(N):
            u=i/(N-1); x=s*(1.32-.62*u); y=2.12+.045*sin(u*42)+.02*sin(u*17)
            vs+=[(x,y,.02),(x,y,2.8)]
        for i in range(N-1): fs.append((2*i,2*i+2,2*i+3,2*i+1))
        me=bpy.data.meshes.new('c'); me.from_pydata(vs,[],fs); o=bpy.data.objects.new('c',me); C.objects.link(o)
        m=bpy.data.materials.new('sheer'); m.use_nodes=True; t=m.node_tree; n=t.nodes; n.clear(); a=n.new('ShaderNodeBsdfTranslucent'); a.inputs[0].default_value=lin(0xffe2c4); d=n.new('ShaderNodeBsdfTransparent'); x=n.new('ShaderNodeMixShader'); x.inputs[0].default_value=.35; q=n.new('ShaderNodeOutputMaterial')
        t.links.new(a.outputs[0],x.inputs[1]); t.links.new(d.outputs[0],x.inputs[2]); t.links.new(x.outputs[0],q.inputs[0]); put(o,m)
    sun=bpy.data.lights.new('s','SUN'); sun.energy=9; sun.color=(1,.72,.45); sun.angle=R(1.5); o=bpy.data.objects.new('s',sun); C.objects.link(o); o.rotation_euler=(Vector((.55,-1,-.5))).to_track_quat('-Z','Y').to_euler()
    for ob in bpy.data.objects:
        if ob.name.startswith('Plane'): ob.visible_shadow=False
    area((0,2.7,1.7),(0,0,.8),0xffc48a,60,1.8,1.7)
    model('mid_century_lounge_chair',(.62,1.1,0),215,1.0); model('potted_plant_01',(-.72,1.75,0),30,1.15); model('potted_plant_04',(.3,2.2,.7),0,1.0)
    cam((.15,-2.4,1.35),(0,2.4,1.12),46,(.2,1.6,1.1),1.6,(0,-.16))
S.render.engine='CYCLES'; S.cycles.samples=samples; S.cycles.use_denoising=True; S.cycles.denoiser='OPENIMAGEDENOISE'
S.cycles.use_adaptive_sampling=True; S.cycles.adaptive_threshold=.03; S.cycles.max_bounces=8; S.cycles.sample_clamp_indirect=4
S.render.resolution_x,S.render.resolution_y=W,H; S.render.resolution_percentage=100
S.view_settings.view_transform='AgX'; S.view_settings.look='AgX - Medium High Contrast'
S.render.filepath=out; S.render.image_settings.file_format='PNG'; bpy.ops.render.render(write_still=True)
