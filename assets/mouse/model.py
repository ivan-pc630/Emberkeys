"""Modello 3D del mouse per la scheda Mouse di Emberkeys (disegno originale).

Uso: Blender --background --factory-startup --python model.py -- CARTELLA [campioni]
Produce mouse.blend, base.png (il mouse a luci spente) e light.png (solo la luce, come
trasparenza): l'app colora light.png con il colore vero del mouse.
"""
import bpy, bmesh, math, sys, os
import numpy as np
from mathutils import Vector

out, *rest = sys.argv[sys.argv.index("--") + 1:]
samples = int(rest[0]) if rest else 64
os.makedirs(out, exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene

# ---------- forma: x = lunghezza (fronte a -x), y < 0 = lato del pollice, 1 unità = 1 cm ----------
L, BASE = 6.2, 0.22

def smooth(a, b, t):
    t = min(1, max(0, (t - a) / (b - a)))
    return t * t * (3 - 2 * t)

def S(u, a):
    """Punto della superficie: u in [-1, 1] dal fronte al retro, a da 0 (destra) a pi (pollice)."""
    u = max(-0.9999, min(0.9999, u))
    end = (1 - abs(u) ** 3.6) ** (1 / 2.6) if u < 0 else (1 - abs(u) ** 2.5) ** (1 / 2.2)
    w = (3.25 + 0.35 * smooth(0.0, 0.9, u) + 0.12 * smooth(-0.2, -1, u)) * end
    h = (2.35 + 1.85 * smooth(-1.05, 0.25, u) - 0.35 * smooth(0.3, 1, u)) * end ** 0.8
    c, s = math.cos(a), math.sin(a)
    y = w * math.copysign(abs(c) ** 0.80, c)
    z = h * abs(s) ** 0.86
    if c < 0:  # incavo per il pollice
        y += 0.42 * math.exp(-((u + 0.05) / 0.55) ** 2) * math.exp(-((z - 1.0) / 1.0) ** 2) * end
    y += 0.22 * (z / 4.0) ** 2  # leggera inclinazione ergonomica
    return Vector((u * L, y, BASE + z))

def N(u, a):
    e = 2e-3
    du = S(u + e, a) - S(u - e, a)
    da = S(u, a + e) - S(u, a - e)
    n = du.cross(da).normalized()
    c = S(u, a) - Vector((u * L * 0.8, 0, 1.2))
    return n if n.dot(c) > 0 else -n

def mesh(name, verts, faces, mat=None, shade=True):
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(v) for v in verts], [], faces)
    bm = bmesh.new(); bm.from_mesh(me)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me); bm.free()
    ob = bpy.data.objects.new(name, me)
    scene.collection.objects.link(ob)
    if shade:
        me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    if mat:
        me.materials.append(mat)
    return ob

def modifier(ob, kind, **kw):
    m = ob.modifiers.new(kind, kind)
    for k, v in kw.items():
        setattr(m, k, v)
    return m

# ---------- materiali ----------
def plastic(name, color, rough, bump=0.0, coat=0.0):
    m = bpy.data.materials.new(name); m.use_nodes = True
    nt = m.node_tree; b = nt.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Coat Weight"].default_value = coat
    if bump:
        n = nt.nodes.new("ShaderNodeTexNoise"); n.inputs["Scale"].default_value = 55
        n.inputs["Detail"].default_value = 3
        g = nt.nodes.new("ShaderNodeTexCoord")
        k = nt.nodes.new("ShaderNodeBump"); k.inputs["Strength"].default_value = bump
        k.inputs["Distance"].default_value = 0.01
        nt.links.new(g.outputs["Object"], n.inputs["Vector"])
        nt.links.new(n.outputs["Fac"], k.inputs["Height"])
        nt.links.new(k.outputs["Normal"], b.inputs["Normal"])
    return m

def emitter(name, strength):
    m = bpy.data.materials.new(name); m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (0.05, 0.05, 0.055, 1)
    b.inputs["Roughness"].default_value = 0.35
    b.inputs["Emission Color"].default_value = (1, 1, 1, 1)
    b.inputs["Emission Strength"].default_value = 0
    m["strength"] = strength
    return m

SHELL = plastic("guscio", (0.020, 0.021, 0.024), 0.46, 0.10)
PANEL = plastic("pannello", (0.010, 0.010, 0.012), 0.62, 0.25)
KEY = plastic("tasto", (0.034, 0.035, 0.040), 0.38, 0.05, 0.15)
RUBBER = plastic("gomma", (0.008, 0.008, 0.009), 0.75)
GLOSS = plastic("lucido", (0.012, 0.012, 0.014), 0.18, 0, 0.4)
LIGHT = emitter("luce", 7.0)
LIGHT_KEYS = emitter("luce tasti", 0.9)
PRINT = plastic("stampa", (0.50, 0.50, 0.53), 0.5)

# ---------- corpo ----------
NU, NA = 150, 110
us = [-math.cos(math.pi * i / NU) for i in range(NU + 1)]
verts = [S(u, math.pi * j / NA) for u in us for j in range(NA + 1)]
faces = [(i * (NA + 1) + j, i * (NA + 1) + j + 1, (i + 1) * (NA + 1) + j + 1, (i + 1) * (NA + 1) + j) for i in range(NU) for j in range(NA)]
faces += [(i * (NA + 1), (i + 1) * (NA + 1), (i + 1) * (NA + 1) + NA, i * (NA + 1) + NA) for i in range(NU)]
body = mesh("corpo", verts, faces, SHELL)
body.data.materials.append(GLOSS)

def groove(path, width, depth, name="taglio"):
    """Solido che segue la superficie, da sottrarre al corpo."""
    P = [S(*p) for p in path]; Q = [N(*p) for p in path]; vs = []
    for i, (p, n) in enumerate(zip(P, Q)):
        t = (P[min(i + 1, len(P) - 1)] - P[max(i - 1, 0)]).normalized()
        s = t.cross(n).normalized() * width / 2
        vs += [p - s + n * 0.25, p + s + n * 0.25, p + s - n * depth, p - s - n * depth]
    k = len(P)
    fs = [(4 * i + j, 4 * i + (j + 1) % 4, 4 * i + 4 + (j + 1) % 4, 4 * i + 4 + j) for i in range(k - 1) for j in range(4)]
    return mesh(name, vs, fs + [(0, 1, 2, 3), (4 * k - 4, 4 * k - 3, 4 * k - 2, 4 * k - 1)], GLOSS, False)

def line(p, q, n=40):
    return [(p[0] + (q[0] - p[0]) * i / n, p[1] + (q[1] - p[1]) * i / n) for i in range(n + 1)]

def subtract(cutter):
    m = modifier(body, "BOOLEAN", operation="DIFFERENCE", solver="EXACT", object=cutter)
    bpy.context.view_layer.objects.active = body
    bpy.ops.object.modifier_apply(modifier=m.name)
    bpy.data.objects.remove(cutter)

MID = math.pi / 2
subtract(groove(line((-0.985, MID), (-0.03, MID)), 0.07, 0.20))                  # tra i due pulsanti
subtract(groove(line((-0.03, MID - 0.72), (-0.03, MID + 0.56), 50), 0.06, 0.16))  # dietro i pulsanti
subtract(groove(line((-0.95, MID + 0.78), (0.80, MID + 0.50), 80), 0.06, 0.14))   # sopra il pannello del pollice
subtract(groove(line((-0.95, MID - 0.86), (0.80, MID - 0.66), 80), 0.06, 0.14))

# ---------- pezzi che seguono la superficie ----------
def patch(name, u0, u1, a0, a1, lift, mat, n=28, power=5.0, sink=0.10, edge=14, shape=None):
    vs = []
    for i in range(n + 1):
        for j in range(n + 1):
            s, t = 2 * i / n - 1, 2 * j / n - 1
            # griglia più fitta ai bordi, per uno smusso morbido
            s, t = math.sin(s * math.pi / 2), math.sin(t * math.pi / 2)
            m = max(abs(s), abs(t))
            if m > 1e-6:
                k = m / (abs(s) ** power + abs(t) ** power) ** (1 / power)
                s, t = s * k, t * k
            if shape:
                s, t = shape(s, t)
            u, a = (u0 + u1) / 2 + s * (u1 - u0) / 2, (a0 + a1) / 2 + t * (a1 - a0) / 2
            vs.append(S(u, a) + N(u, a) * (-sink + (lift + sink) * (1 - m ** edge)))
    fs = [(i * (n + 1) + j, i * (n + 1) + j + 1, (i + 1) * (n + 1) + j + 1, (i + 1) * (n + 1) + j) for i in range(n) for j in range(n)]
    return mesh(name, vs, fs, mat)

# pannello del pollice con 2 x 4 tasti retroilluminati
A0, A1 = math.pi - 0.36, math.pi - 0.93   # dal basso all'alto
U0, U1 = -0.46, 0.42
patch("pannello", U0 - 0.045, U1 + 0.045, A0 + 0.055, A1 - 0.055, 0.035, PANEL, 48, 9)
patch("luce tasti", U0 - 0.010, U1 + 0.010, A0 + 0.014, A1 - 0.014, 0.045, LIGHT_KEYS, 48, 9)
font = None
for r in range(2):
    for c in range(4):
        du, da = (U1 - U0) / 4, (A1 - A0) / 2
        u0, a0 = U0 + du * c, A0 + da * (1 - r)
        gu, ga = 0.0050, -0.0085
        patch(f"tasto {r * 4 + c + 1}", u0 + gu, u0 + du - gu, a0 + ga, a0 + da - ga, 0.21, KEY, 30, 7, edge=14)
        u, a = u0 + du / 2, a0 + da / 2
        cu = bpy.data.curves.new("numero", "FONT"); cu.body = str(r * 4 + c + 1)
        cu.size, cu.extrude, cu.align_x, cu.align_y = 0.50, 0.004, "CENTER", "CENTER"
        cu.materials.append(PRINT)
        ob = bpy.data.objects.new("numero", cu); scene.collection.objects.link(ob)
        n = N(u, a); x = (S(u + .01, a) - S(u - .01, a)).normalized(); y = n.cross(x)
        from mathutils import Matrix
        ob.matrix_world = Matrix.Translation(S(u, a) + n * 0.213) @ Matrix((x, y, n)).transposed().to_4x4()

# striscia di luce lungo la base
def band(name, zlo, zhi, u0, u1, side, lift, mat, n=160):
    """Fascia tra due altezze sul lato scelto (-1 = pollice)."""
    def at(u, z):
        lo, hi = (math.pi / 2, math.pi) if side < 0 else (0, math.pi / 2)
        for _ in range(40):
            mid = (lo + hi) / 2
            up = S(u, mid).z > z
            if side < 0: lo, hi = (mid, hi) if up else (lo, mid)
            else: lo, hi = (lo, mid) if up else (mid, hi)
        return (lo + hi) / 2
    vs, k = [], 7
    for i in range(n + 1):
        u = u0 + (u1 - u0) * i / n
        taper = min(1, (1 - abs(2 * i / n - 1)) * 9) ** 0.6
        zm = (zlo + zhi) / 2
        for j in range(k):
            q = j / (k - 1) * 2 - 1
            a = at(u, zm + q * (zhi - zlo) / 2 * max(taper, 0.02))
            vs.append(S(u, a) + N(u, a) * (lift * (1 - q ** 4) - 0.02))
    fs = [(i * k + j, i * k + j + 1, (i + 1) * k + j + 1, (i + 1) * k + j) for i in range(n) for j in range(k - 1)]
    return mesh(name, vs, fs, mat)

for side in (-1, 1):
    band("base", 0.30, 0.86, -0.965, 0.975, side, 0.030, GLOSS)
    band("striscia", 0.46, 0.70, -0.94, 0.955, side, 0.055, LIGHT)

# emblema: una piccola brace, il segno di Emberkeys
def ember(s, t):
    r, f = math.hypot(s, t), math.atan2(t, s)
    up = max(0, math.cos(f - math.pi))            # punta verso l'alto del mouse (fronte)
    return (r * math.cos(f) * (0.75 + 0.55 * up ** 3), r * math.sin(f) * (0.80 - 0.42 * up ** 1.5))
patch("emblema", 0.44, 0.70, MID + 0.02, MID + 0.42, 0.020, LIGHT, 44, 2.0, 0.03, 30, ember)

# ---------- rotella e pulsanti DPI ----------
def box(name, loc, size, rot, mat, bevel):
    bpy.ops.mesh.primitive_cube_add(size=1, location=loc, rotation=rot)
    ob = bpy.context.object; ob.name = name; ob.scale = size
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    modifier(ob, "BEVEL", width=bevel, segments=6)
    ob.data.materials.append(mat)
    for p in ob.data.polygons: p.use_smooth = True
    return ob

WU = -0.60
wp, wn = S(WU, MID), N(WU, MID)
tilt = math.atan2(wn.x, wn.z)
slot = box("vano", wp, (2.5, 0.86, 1.9), (0, tilt, 0), GLOSS, 0.28)
bpy.context.view_layer.objects.active = slot
bpy.ops.object.modifier_apply(modifier=slot.modifiers[0].name)
subtract(slot)
wc = wp - wn * 0.62
def ring(name, r, depth, y, mat, bevel, seg=96):
    bpy.ops.mesh.primitive_cylinder_add(vertices=seg, radius=r, depth=depth, location=(wc.x, wc.y + y, wc.z), rotation=(math.pi / 2, 0, 0))
    ob = bpy.context.object; ob.name = name
    modifier(ob, "BEVEL", width=bevel, segments=4, limit_method="ANGLE")
    ob.data.materials.append(mat)
    for p in ob.data.polygons: p.use_smooth = len(p.vertices) == 4
    return ob
ring("rotella", 1.06, 0.50, 0, RUBBER, 0.07)
for y in (-0.275, 0.275):
    ring("anello", 1.075, 0.055, y, LIGHT, 0.015)
ring("mozzo", 0.90, 0.63, 0, GLOSS, 0.03)
for k in range(36):  # zigrinatura
    f = 2 * math.pi * k / 36
    box("dente", (wc.x + 1.06 * math.cos(f), wc.y, wc.z + 1.06 * math.sin(f)), (0.075, 0.44, 0.09), (0, -f + math.pi / 2, 0), RUBBER, 0.02)
for u0 in (-0.315, -0.175):
    patch("dpi", u0, u0 + 0.115, MID - 0.085, MID + 0.085, 0.13, KEY, 24, 4.5, edge=8)

# cavo
cu = bpy.data.curves.new("cavo", "CURVE"); cu.dimensions = "3D"; cu.bevel_depth, cu.bevel_resolution = 0.17, 8
sp = cu.splines.new("BEZIER"); sp.bezier_points.add(2)
for p, co in zip(sp.bezier_points, [(-L * 0.97, 0.05, 0.95), (-L - 2.2, 0.5, 0.40), (-L - 6.5, 3.4, 0.20)]):
    p.co = co; p.handle_left_type = p.handle_right_type = "AUTO"
cu.materials.append(RUBBER)
scene.collection.objects.link(bpy.data.objects.new("cavo", cu))
bpy.ops.mesh.primitive_cone_add(vertices=48, radius1=0.34, radius2=0.20, depth=1.0, location=(-L - 0.35, 0.10, 0.80), rotation=(0, -math.pi / 2 - 0.24, 0))
bpy.context.object.data.materials.append(RUBBER)
for p in bpy.context.object.data.polygons: p.use_smooth = len(p.vertices) == 4

# piano, visibile solo nel passaggio della luce: raccoglie il riflesso
bpy.ops.mesh.primitive_plane_add(size=120, location=(0, 0, 0))
floor = bpy.context.object; floor.name = "piano"
floor.data.materials.append(plastic("piano", (0.16, 0.16, 0.16), 0.55))

# ---------- luci da studio e camera ----------
def area(loc, size, power, color=(1, 1, 1), size_y=None):
    d = bpy.data.lights.new("studio", "AREA"); d.energy, d.size, d.color = power, size, color
    if size_y: d.shape, d.size_y = "RECTANGLE", size_y
    ob = bpy.data.objects.new("studio", d); scene.collection.objects.link(ob); ob.location = loc
    ob.rotation_euler = (Vector((0, 0, 1.8)) - Vector(loc)).to_track_quat("-Z", "Y").to_euler()
    return ob
studio = [
    area((-5, -10, 15), 9, 1500, (1, 0.97, 0.94), 5),
    area((5, 13, 9), 14, 2600, (0.80, 0.88, 1), 3),
    area((17, -4, 6), 6, 900, (0.85, 0.9, 1)),
    area((-13, -14, 3), 8, 480, (1, 0.95, 0.9)),
]
world = bpy.data.worlds.new("mondo"); scene.world = world; world.use_nodes = True
bg = world.node_tree.nodes["Background"]; bg.inputs[0].default_value = (0.55, 0.6, 0.7, 1)
cam = bpy.data.objects.new("camera", bpy.data.cameras.new("camera")); scene.collection.objects.link(cam); scene.camera = cam
cam.data.lens = 78
cam.location = (-12.5, -31, 17.5)
target = Vector((-0.35, 0, 1.35))
cam.rotation_euler = (target - cam.location).to_track_quat("-Z", "Y").to_euler()

# ---------- resa ----------
r = scene.render
r.engine = "CYCLES"; r.resolution_x, r.resolution_y = 1520, 800
r.image_settings.file_format = "PNG"; r.image_settings.color_mode = "RGBA"; r.film_transparent = True
scene.cycles.samples = samples; scene.cycles.use_denoising = True
try:
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "METAL"; prefs.get_devices()
    for d in prefs.devices: d.use = True
    scene.cycles.device = "GPU"
except Exception as e:
    print("GPU non disponibile:", e)

def render(path, lit):
    for m in (LIGHT, LIGHT_KEYS):
        m.node_tree.nodes["Principled BSDF"].inputs["Emission Strength"].default_value = m["strength"] if lit else 0
    for l in studio: l.hide_render = lit
    bg.inputs[1].default_value = 0 if lit else 0.10
    floor.hide_render = not lit
    r.film_transparent = not lit
    scene.view_settings.view_transform = "Standard" if lit else "AgX"
    scene.view_settings.look = "None" if lit else "AgX - Medium High Contrast"
    scene.view_settings.exposure = 0.0 if lit else 0.35
    r.filepath = path; bpy.ops.render.render(write_still=True)

render(os.path.join(out, "base.png"), False)
render(os.path.join(out, "light_raw.png"), True)

# luminosità -> trasparenza: così l'app può usare l'immagine come maschera di colore
img = bpy.data.images.load(os.path.join(out, "light_raw.png"))
px = np.empty(len(img.pixels), np.float32); img.pixels.foreach_get(px); px = px.reshape(-1, 4)
lum = px[:, :3].max(axis=1)
# il riflesso sul piano sfuma a zero prima dei bordi dell'immagine
W, H = img.size
fx = np.clip(np.minimum(np.arange(W), W - 1 - np.arange(W)) / 190, 0, 1)
fy = np.clip(np.minimum(np.arange(H), H - 1 - np.arange(H)) / 110, 0, 1)
fade = (fx * fx * (3 - 2 * fx))[None, :] * (fy * fy * (3 - 2 * fy))[:, None]
px[:, :3] = 1; px[:, 3] = np.clip(lum, 0, 1) * fade.ravel()
new = bpy.data.images.new("light", img.size[0], img.size[1], alpha=True)
new.pixels.foreach_set(px.ravel()); new.filepath_raw = os.path.join(out, "light.png"); new.file_format = "PNG"; new.save()
bpy.ops.wm.save_as_mainfile(filepath=os.path.join(out, "mouse.blend"))
print("FATTO")
