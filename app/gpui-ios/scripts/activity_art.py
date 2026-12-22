"""Renders the activity artwork in assets/activities. Every object is modelled here.

pip install bpy (5.3.1 needs Python 3.13), then:
  python activity_art.py KIND OUT.png [SIZE] [SAMPLES]   KIND: tv stream movie game vinyl speaker
The files in the app are 720 px renders with 160 samples, trimmed, as WebP:
  convert OUT.png -trim +repage -quality 90 assets/activities/KIND.webp
"""
import bpy, sys, math
from math import radians as R, sin, cos, pi
from mathutils import Vector
kind, out = sys.argv[1:3]
size = int(sys.argv[3]) if len(sys.argv) > 3 else 420
samples = int(sys.argv[4]) if len(sys.argv) > 4 else 48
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

def shape(pts, y, m, at=(0, 0, 0)):
    """A flat polygon facing the viewer."""
    me = bpy.data.meshes.new('s'); me.from_pydata([(x, z, 0) for x, z in pts], [], [tuple(range(len(pts)))])
    o = bpy.data.objects.new('s', me); C.objects.link(o); o.location = (at[0], y, at[2]); o.rotation_euler = (R(90), 0, 0)
    return put(o, m, False)

def area(at, to, colour, power, s, s2=None):
    l = bpy.data.lights.new('a', 'AREA'); l.energy = power; l.color = lin(colour)[:3]; l.size = s
    if s2: l.shape = 'RECTANGLE'; l.size_y = s2
    o = bpy.data.objects.new('a', l); C.objects.link(o); o.location = at
    o.rotation_euler = (Vector(to)-Vector(at)).to_track_quat('-Z', 'Y').to_euler()
    o.visible_camera = False

def tv_body():
    frame = mat('frame', 0x20242e, .3, .85)
    slab(3.9, 2.26, .13, .12, (0, 0, .28), frame, .03)
    for x in (-1.05, 1.05):
        box(.09, .34, .09, (x, .02, -1.0), frame, .03)
        box(.13, .07, .95, (x, 0, -1.17), frame, .03)

key, rim, fill = 0xffffff, 0x7fc4ff, 0x3b6cff
rot = (0, 0, R(-24)); fit = 4.7; aim = (0, 0, 0)
if kind == 'tv':
    tv_body()
    slab(3.76, 2.12, .02, .07, (0, -.066, .28),
         grad([(0, 0x0a1658), (.2, 0x0a1658), (.26, 0xffb36b), (.47, 0xff6f91), (.68, 0x7a4ff0), (1, 0x1238a8)], 1.0, 'Y', -1.1, 1.06), .008)
    shape([(.62+.3*cos(2*pi*i/64), .02+.3*sin(2*pi*i/64)) for i in range(64)], -.079, grad([(0, 0xffe2a8), (1, 0xfff8e8)], 1.15), (0, 0, .28))
    def hills(f, y, m):
        n = 96; w = 1.86
        shape([(-w+2*w*i/n, f(-w+2*w*i/n)) for i in range(n+1)]+[(w, -.98), (1.8, -1.045), (-1.8, -1.045), (-w, -.98)], y, m, (0, 0, .28))
    hills(lambda x: -.12+.2*sin(1.9*x+.6)+.1*sin(4.3*x), -.081, grad([(0, 0x5b3fd0), (1, 0xb35ae0)], .8, 'Y', -.6, .2))
    hills(lambda x: -.42+.17*sin(1.5*x-1.2)+.06*sin(5.1*x+1), -.083, grad([(0, 0x2b2fae), (1, 0x5a4be0)], .8, 'Y', -.9, -.2))
    hills(lambda x: -.74+.12*sin(2.1*x+2.4)+.03*sin(6*x), -.085, grad([(0, 0x0a1658), (1, 0x2440b8)], .85, 'Y', -1.05, -.6))
elif kind == 'stream':
    rim, fill = 0xb49bff, 0x5a35ff
    tv_body()
    slab(3.76, 2.12, .02, .07, (0, -.066, .28),
         grad([(0, 0x120a3c), (1, 0x3a24a8)], .7), .008)
    cols = [0xff4d6d, 0xffa63d, 0x2fd3a5, 0x38a8ff, 0xc05cff, 0xffd84a, 0xff6ec4, 0x4be0ff]
    slab(3.42, .94, .04, .07, (0, -.09, .74),
         grad([(0, 0xff8a4a), (.35, 0xff4d8d), (.7, 0x8a4dff), (1, 0x2fb8ff)], 1.0, 'X', -1.7, 1.7, .25), .01)
    a = .16
    shape([(-.11, a), (-.11, -a), (.17, 0)], -.115, mat('pl', 0xffffff, .3, emit=1.1), (-1.38, 0, .5))
    for i in range(4):
        x = -1.29+i*.86
        slab(.78, .46, .04, .07, (x, -.09, -.02), mat(f't{i}', cols[i], .3, emit=.75), .01)
        slab(.78, .16, .04, .05, (x, -.09, -.46), mat(f'u{i}', cols[i+4], .3, emit=.75), .01)
elif kind == 'movie':
    rim, fill = 0xd9b0ff, 0x7a35ff; rot = (R(-6), 0, R(-26)); fit = 4.3; aim = (0, 0, .15)
    body = mat('body', 0x5a3fb0, .32, .1, .5); white = mat('w', 0xf4efff, .3, 0, .5); dark = mat('d', 0x2c1c5a, .3, 0, .5)
    slab(3.1, 1.95, .3, .16, (0, 0, -.45), body, .05)
    def bar(z, rotz, lean):
        e = bpy.data.objects.new('bar', None); C.objects.link(e); e.parent = root
        e.location = (-1.5, 0, z); e.rotation_euler = (0, R(rotz), 0)
        n = 6; w = 3.1/n
        base = slab(3.1, .42, .32, .1, (1.5, 0, 0), dark, .04); base.parent = e
        for i in range(n):
            if i % 2: continue
            x0 = i*w
            me = bpy.data.meshes.new('p'); y = -.166
            k = .2*lean
            q = [(x0+.1-k, y, -.205), (x0+w+.1-k, y, -.205), (x0+w+.1+k, y, .205), (x0+.1+k, y, .205)]
            q = [(min(max(a, .02), 3.0), b, c) for a, b, c in q]
            me.from_pydata(q, [], [(0, 1, 2, 3)]); o = bpy.data.objects.new('p', me); C.objects.link(o)
            sd = o.modifiers.new('s', 'SOLIDIFY'); sd.thickness = .02; sd.offset = 0
            put(o, white); o.parent = e
    bar(.76, 0, 1); bar(1.13, -16, -1)
    line = mat('l', 0xb79bff, .35, emit=.7)
    slab(2.5, .035, .02, .015, (0, -.155, -.08), line, .004)
    slab(2.5, .035, .02, .015, (0, -.155, -.62), line, .004)
    for x in (-.42, .42): slab(.035, .52, .02, .015, (x, -.155, -.35), line, .004)
    c = cyl(.1, .06, (-1.32, -.17, .76), mat('m', 0xd8cfff, .2, 1), .015)
    # A play triangle in the middle.
    me = bpy.data.meshes.new('t'); a = .17
    me.from_pydata([(-.1, -.16, -.35+a), (-.1, -.16, -.35-a), (.19, -.16, -.35)], [], [(0, 1, 2)])
    o = bpy.data.objects.new('t', me); C.objects.link(o); put(o, mat('p', 0xffffff, .3, emit=1.2))
    sd = o.modifiers.new('s', 'SOLIDIFY'); sd.thickness = .03; sd.offset = 0
elif kind == 'game':
    rim, fill = 0x9affdc, 0x00c08a; rot = (R(-52), R(-14), R(0)); fit = 4.75; aim = (.05, 0, -.1)
    half = [(0, .92), (.62, .95), (1.12, .98), (1.62, .7), (1.88, .02), (2.02, -.72), (1.86, -1.22), (1.4, -1.2),
            (.98, -.66), (.6, -.42), (0, -.4)]
    pts = half + [(-x, z) for x, z in half[-2:0:-1]]
    cu = bpy.data.curves.new('g', 'CURVE'); cu.dimensions = '2D'; cu.fill_mode = 'BOTH'; cu.resolution_u = 24
    s = cu.splines.new('BEZIER'); s.bezier_points.add(len(pts)-1); s.use_cyclic_u = True
    for p, (x, z) in zip(s.bezier_points, pts):
        p.co = (x, z, 0); p.handle_left_type = p.handle_right_type = 'AUTO'
    cu.offset = -.3; cu.extrude = .06; cu.bevel_depth = .3; cu.bevel_resolution = 10
    o = bpy.data.objects.new('g', cu); C.objects.link(o); bpy.context.view_layer.objects.active = o; o.select_set(True)
    bpy.ops.object.convert(target='MESH'); o = bpy.context.object
    rm = o.modifiers.new('r', 'REMESH'); rm.mode = 'VOXEL'; rm.voxel_size = .025; rm.use_smooth_shade = True
    sm = o.modifiers.new('s', 'SMOOTH'); sm.factor = .5; sm.iterations = 14
    o.rotation_euler = (R(90), 0, 0)
    put(o, mat('shell', 0xe9fff6, .32, 0, .4))
    dark = mat('dk', 0x12251f, .35, 0, .3); top = -.35
    def stick(x, z):
        torus(.33, .035, (x, top+.0, z), mat('ring', 0x31d6a0, .3, .2, emit=.5))
        cyl(.31, .05, (x, top+.01, z), dark, .01)
        cyl(.13, .22, (x, top-.1, z), dark, .02)
        lathe([(0, .2), (.12, .2), (.2, .235), (.245, .235), (.27, .2), (.27, .14), (.2, .1), (0, .1)], (x, top-.04, z), dark)
    stick(-1.12, .38); stick(.58, -.16)
    slab(.5, .17, .12, .05, (-.58, top-.02, -.16), dark, .025); slab(.17, .5, .12, .05, (-.58, top-.021, -.16), dark, .025)
    for dx, dz, c in ((0, .25, 0xffd24a), (.25, 0, 0xff5c74), (-.25, 0, 0x3fa9ff), (0, -.25, 0x37d99a)):
        cyl(.112, .14, (1.16+dx, top-.02, .4+dz), mat(f'b{c}', c, .2, 0, 1, emit=.35), .045)
    cyl(.16, .06, (0, top, .52), mat('hb', 0x9affdc, .3, emit=1.6), .02)
    for x in (-.32, .32): slab(.15, .07, .06, .034, (x, top, .2), dark, .012)
elif kind == 'vinyl':
    rim, fill = 0xffc98a, 0xff5a2a; rot = (R(-20), R(0), R(-30)); fit = 4.4
    # The sleeve behind, the record sliding out of it.
    slab(2.9, 2.9, .07, .05, (-.45, .12, 0), grad([(0, 0xff3f5e), (.5, 0xff7a3c), (1, 0xffc65a)], .8, 'Y', -1.45, 1.45, .5), .015)
    for i, (q, c) in enumerate(((1.12, 0xffd98a), (.86, 0xff9a4a), (.6, 0xf2503c), (.34, 0x7c1540))):
        shape([(q*cos(2*pi*k/96), q*sin(2*pi*k/96)) for k in range(96)], .08-.002*i, mat(f'o{i}', c, .4, emit=.45), (-.75, 0, 0))
    prof = [(0, .03)]; r = .5
    prof += [(.49, .03), (.5, .024)]
    i = 0
    while r < 1.36:
        band = any(abs(r-g) < .012 for g in (.74, .98, 1.2))
        prof.append((r, .026 if (i % 2 or band) else .02)); r += .011; i += 1
    prof += [(1.38, .026), (1.41, .018), (1.41, -.018), (1.38, -.026), (0, -.026)]
    lathe(prof, (.62, -.1, 0), mat('rec', 0x0c0a10, .2, .25, .6), 256)
    cyl(.49, .02, (.62, -.13, 0), mat('lab', 0xff8a3c, .4, 0, .2, emit=.35), .004)
    torus(.38, .012, (.62, -.142, 0), mat('l2', 0xfff0d8, .4, emit=.5))
    cyl(.05, .03, (.62, -.14, 0), mat('hole', 0x1a0c08, .5), .004)
elif kind == 'speaker':
    rim, fill = 0xffa3c4, 0xff2f6d; rot = (0, 0, R(-28)); fit = 4.0
    box(1.95, 3.1, 1.5, (0, .7, 0), mat('cab', 0xd8306a, .38, 0, .25), .26, 14)
    dark = mat('dk', 0x180a12, .4); cone = mat('cone', 0x2a1420, .5); metal = mat('met', 0xffc7d8, .22, 1)
    def driver(z, r):
        lathe([(r*1.14, -.02), (r*1.14, .05), (r*1.08, .075), (r*1.0, .06), (r*.98, .02)], (0, -.05, z), metal)
        lathe([(r*.99, .02), (r*.93, .075), (r*.86, .07), (r*.8, .01), (r*.3, -.24), (0, -.24)], (0, -.05, z), cone)
        lathe([(r*.36, -.21), (r*.33, -.12), (r*.22, -.05), (r*.1, -.02), (0, -.012)], (0, -.05, z), metal)
        cyl(r*1.1, .02, (0, .2, z), dark, .002)
    # Room in the cabinet for the cones.
    for z, r in ((-.52, .68), (.86, .36)):
        c = cyl(r*.99, .9, (0, .3, z), None, 0); c.hide_render = True
        cab = [o for o in root.children if o.data and o.data.materials and o.data.materials[0].name == 'cab'][0]
        bo = cab.modifiers.new('x', 'BOOLEAN'); bo.object = c; bo.operation = 'DIFFERENCE'; bo.solver = 'EXACT'
        cab.modifiers.new('w', 'WEIGHTED_NORMAL').keep_sharp = True
        driver(z, r)

root.rotation_euler = rot
area((-4.5, -5.5, 5.5), (0, 0, 0), key, 420, 3.5)
area((5.5, 1.5, 2.5), (0, 0, 0), rim, 700, 1.2, 5)
area((-5, 3, 1), (0, 0, 0), fill, 900, 2, 5)
area((1.5, -5, -4), (0, 0, 0), fill, 130, 5)
area((0, -2, 6), (0, 0, 0), key, 160, 5, 1.2)
w = bpy.data.worlds.new('w'); S.world = w; w.use_nodes = True
w.node_tree.nodes['Background'].inputs[0].default_value = lin(fill); w.node_tree.nodes['Background'].inputs[1].default_value = .12
cam = bpy.data.cameras.new('c'); cam.lens = 85; cam.sensor_width = 36
co = bpy.data.objects.new('c', cam); C.objects.link(co); S.camera = co
dist = fit*85/36
co.location = Vector((0, -dist*cos(R(12)), dist*sin(R(12))))+Vector(aim)
co.rotation_euler = (Vector(aim)-co.location).to_track_quat('-Z', 'Y').to_euler()
r = S.render; r.engine = 'CYCLES'; r.resolution_x = r.resolution_y = size; r.film_transparent = True
r.image_settings.file_format = 'PNG'; r.image_settings.color_mode = 'RGBA'; r.filepath = out
S.cycles.samples = samples; S.cycles.use_denoising = True; S.cycles.denoiser = 'OPENIMAGEDENOISE'
S.cycles.max_bounces = 6; S.cycles.device = 'CPU'
S.view_settings.view_transform = 'Standard'
bpy.ops.render.render(write_still=True)
