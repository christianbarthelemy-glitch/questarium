extends Node3D
# Le pays autour du héros : des carrés de plus en plus grands avec la distance, demandés à la partie.

const N := 32 # mailles par côté
const M := N + 1
const PETIT := 64.0
const Modeles := preload("res://modeles.gd")

var reseau
var etendue := 5600.0
# Plus ce nombre est grand, plus les détails vont loin.
var finesse := 1.5
var densite := 1.0
var portee_herbe := 42.0
var ombres := true

var carres := {} # Vector3i(i, j, cote) -> Carre
var voulus := {}
var montres := {}
var demandes := {} # numéro -> [carré, ce qu'on attend]
var pelouses := {} # Vector2i -> Node3D
var demandes_herbe := {}
var batisses := {} # lieu -> Node3D
var demandes_batisses := {}
var murs: Array = [] # [x, z, rayon]
var recus: Array = []
var modeles := {}
var indices := PackedInt32Array()
var matiere_sol := ShaderMaterial.new()
var matiere_eau := ShaderMaterial.new()
var matiere_pousse := ShaderMaterial.new()
var matiere_herbe := ShaderMaterial.new()
var complet := false
var attente := 0.0

class Carre:
	var cle: Vector3i
	var x: float
	var z: float
	var cote: float
	var noeud: Node3D
	var pos: PackedVector3Array
	var eau: PackedFloat32Array
	var manque := 0
	var troncs := PackedVector3Array()

func preparer(touches: Texture2D) -> void:
	for d in [[matiere_sol, "sol"], [matiere_eau, "eau"], [matiere_pousse, "pousse"], [matiere_herbe, "herbe"]]:
		d[0].shader = load("res://%s.gdshader" % d[1])
		if d[1] != "herbe":
			d[0].set_shader_parameter("touches", touches)
	for j in N:
		for i in N:
			var k := j * M + i
			indices.append_array([k, k + 1, k + M, k + 1, k + M + 1, k + M])
	# La jupe, dans l'ordre où le noyau la donne.
	var tour: Array[int] = []
	for k in N: tour.append(k)
	for k in N: tour.append(k * M + N)
	for k in N: tour.append(N * M + N - k)
	for k in N: tour.append((N - k) * M)
	for p in 4 * N:
		var a := tour[p]
		var b := tour[(p + 1) % (4 * N)]
		var sa := M * M + p
		var sb := M * M + (p + 1) % (4 * N)
		indices.append_array([b, a, sa, b, sa, sb])

func oublier() -> void:
	for c in carres.values():
		if c.noeud: c.noeud.queue_free()
	for p in pelouses.values():
		if p: p.queue_free()
	for b in batisses.values():
		if b: b.queue_free()
	for d in [carres, voulus, montres, demandes, pelouses, demandes_herbe, batisses, demandes_batisses]:
		d.clear()
	murs.clear()
	recus.clear()
	complet = false

func modele(sorte: int, loin: bool) -> ArrayMesh:
	var k := sorte * 2 + int(loin)
	if not modeles.has(k):
		modeles[k] = Modeles.new().modele(sorte, loin)
	return modeles[k]

# ------------------------------------------------------------------ choisir

func _choisir(x: float, z: float, cote: float, h: Vector3, l: Dictionary) -> void:
	var dx := maxf(maxf(x - h.x, h.x - x - cote), 0.0)
	var dz := maxf(maxf(z - h.z, h.z - z - cote), 0.0)
	if cote > PETIT and maxf(dx, dz) < cote * finesse:
		var c := cote / 2.0
		for q in 4:
			_choisir(x + c * (q & 1), z + c * (q >> 1), c, h, l)
	elif x < etendue + 4600.0 and z < etendue + 4600.0 and x + cote > -4600.0 and z + cote > -4600.0:
		l[Vector3i(roundi(x / cote), roundi(z / cote), int(cote))] = true

func suivre(h: Vector3, delta: float) -> void:
	_recevoir()
	attente -= delta
	if voulus.is_empty() and attente <= 0.0:
		attente = 0.2
		var l := {}
		var grand := 4096.0
		var bord := ceili((etendue + 4600.0) / grand)
		for j in range(-1, bord):
			for i in range(-1, bord):
				_choisir(i * grand, j * grand, grand, h, l)
		var change := l.size() != montres.size()
		if not change:
			for k in l:
				if not montres.has(k):
					change = true
					break
		if change:
			voulus = l
			var manquants := []
			for k in l:
				if not carres.has(k):
					manquants.append(k)
			# Le plus proche d'abord.
			manquants.sort_custom(func(a, b): return _loin(a, h) < _loin(b, h))
			for k in manquants:
				_demander(k)
	if not voulus.is_empty():
		_essayer_de_montrer()
	_herbes(h)

func _loin(k: Vector3i, h: Vector3) -> float:
	return Vector2((k.x + 0.5) * k.z - h.x, (k.y + 0.5) * k.z - h.z).length() - k.z * 0.5

func _demander(k: Vector3i) -> void:
	var c := Carre.new()
	c.cle = k
	c.cote = float(k.z)
	c.x = k.x * c.cote
	c.z = k.y * c.cote
	carres[k] = c
	c.manque = 1
	demandes[reseau.demander({"t": "carre", "x": c.x, "z": c.z, "cote": c.cote, "points": N})] = c
	var part := _part(c.cote)
	if part > 0.0:
		c.manque = 2
		demandes[reseau.demander({"t": "pousses", "x": c.x, "z": c.z, "cote": c.cote, "part": part})] = c

# Ce qu'on garde des arbres : au loin, une partie suffit, la couleur du sol fait le reste.
func _part(cote: float) -> float:
	if cote <= 128.0: return 1.0
	if cote <= 256.0: return minf(1.0, 0.8 * densite)
	if cote <= 512.0: return minf(1.0, 0.4 * densite)
	if cote <= 1024.0: return 0.10 * densite if densite >= 1.0 else 0.0
	return 0.0

func _essayer_de_montrer() -> void:
	for k in voulus:
		if not carres.has(k) or carres[k].manque > 0:
			return
	for k in montres:
		if not voulus.has(k) and carres.has(k):
			carres[k].noeud.queue_free()
			carres.erase(k)
	for k in voulus:
		carres[k].noeud.visible = true
	montres = voulus
	voulus = {}
	complet = true

# ----------------------------------------------------------------- recevoir

func donner(sorte: int, numero: int, v: PackedByteArray) -> void:
	recus.append([sorte, numero, v])

func _recevoir() -> void:
	# Quelques carrés par image seulement : la marche ne doit pas hoqueter.
	var fin := Time.get_ticks_usec() + (3500 if complet else 60000)
	while not recus.is_empty() and Time.get_ticks_usec() < fin:
		var r: Array = recus.pop_front()
		if r[0] == 67: # C
			var c: Carre = demandes.get(r[1])
			demandes.erase(r[1])
			if c and carres.get(c.cle) == c: _batir(c, r[2])
		elif r[0] == 80: # P
			if demandes_herbe.has(r[1]):
				var k: Vector2i = demandes_herbe[r[1]]
				demandes_herbe.erase(r[1])
				if pelouses.has(k):
					var n := Node3D.new()
					n.position = Vector3(k.x * 16.0, 0, k.y * 16.0)
					_planter(n, r[2], false, true, null)
					add_child(n)
					pelouses[k] = n
			else:
				var c: Carre = demandes.get(r[1])
				demandes.erase(r[1])
				if c and carres.get(c.cle) == c:
					_racine(c)
					_planter(c.noeud, r[2], c.cote > 64.0, false, c if c.cote <= 64.0 else null)
					c.manque -= 1
		elif r[0] == 66: # B
			var n := Node3D.new()
			_planter(n, r[2], false, false, null, true)
			add_child(n)
			batisses[demandes_batisses.get(r[1], -1)] = n

func _racine(c: Carre) -> void:
	if c.noeud == null:
		c.noeud = Node3D.new()
		c.noeud.position = Vector3(c.x, 0, c.z)
		c.noeud.visible = false
		add_child(c.noeud)

func _batir(c: Carre, v: PackedByteArray) -> void:
	_racine(c)
	var m := v.decode_u32(0)
	var g := m * m
	var s := g + 4 * (m - 1)
	var p := 4
	var a := []
	a.resize(Mesh.ARRAY_MAX)
	var pos := v.slice(p, p + 12 * s).to_vector3_array()
	p += 12 * s
	a[Mesh.ARRAY_VERTEX] = pos
	a[Mesh.ARRAY_NORMAL] = v.slice(p, p + 12 * s).to_vector3_array()
	p += 12 * s
	a[Mesh.ARRAY_COLOR] = v.slice(p, p + 16 * s).to_color_array()
	p += 16 * s
	a[Mesh.ARRAY_INDEX] = indices
	c.pos = pos.slice(0, g)
	c.eau = v.slice(p, p + 4 * g).to_float32_array()
	p += 4 * g
	var sol := ArrayMesh.new()
	sol.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, a)
	sol.surface_set_material(0, matiere_sol)
	_poser(c.noeud, sol, false)
	var n := v.decode_u32(p)
	p += 4
	if n > 0:
		var e := []
		e.resize(Mesh.ARRAY_MAX)
		var surface := PackedVector3Array()
		surface.resize(g)
		for k in g:
			surface[k] = Vector3(pos[k].x, c.eau[k], pos[k].z)
		e[Mesh.ARRAY_VERTEX] = surface
		e[Mesh.ARRAY_TEX_UV] = v.slice(p, p + 8 * g).to_vector2_array()
		p += 8 * g
		e[Mesh.ARRAY_INDEX] = v.slice(p, p + 4 * n).to_int32_array()
		var eau := ArrayMesh.new()
		eau.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, e)
		eau.surface_set_material(0, matiere_eau)
		_poser(c.noeud, eau, false)
	c.manque -= 1

func _poser(parent: Node3D, mesh: Mesh, ombre: bool) -> void:
	var i := MeshInstance3D.new()
	i.mesh = mesh
	i.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON if ombre else GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	parent.add_child(i)

func _planter(parent: Node3D, v: PackedByteArray, loin: bool, herbe: bool, carre, batisse := false) -> void:
	var p := 4
	for q in v.decode_u32(0):
		var sorte := v.decode_u32(p)
		var n := v.decode_u32(p + 4)
		p += 8
		var b := v.slice(p, p + 64 * n).to_float32_array()
		p += 64 * n
		var mm := MultiMesh.new()
		mm.transform_format = MultiMesh.TRANSFORM_3D
		mm.use_colors = true
		mm.mesh = modele(sorte, loin)
		mm.instance_count = n
		mm.buffer = b
		var i := MultiMeshInstance3D.new()
		i.multimesh = mm
		i.material_override = matiere_herbe if herbe and sorte != Modeles.CAILLOU else matiere_pousse
		i.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF if loin or herbe or not ombres else GeometryInstance3D.SHADOW_CASTING_SETTING_ON
		parent.add_child(i)
		var r: float = {Modeles.FEUILLU: 0.45, Modeles.SAPIN: 0.4, Modeles.PALMIER: 0.35, Modeles.ACACIA: 0.35, Modeles.BOULEAU: 0.3, Modeles.CACTUS: 0.4, Modeles.ROCHER: 1.2,
			Modeles.MAISON: 4.3, Modeles.CLOCHER: 4.0, Modeles.TOUR: 3.6, Modeles.PUITS: 1.4, Modeles.PIERRE: 0.9}.get(sorte, 0.0)
		if r > 0.0 and (carre or batisse):
			for k in n:
				var o := Vector3(b[16 * k + 3], b[16 * k + 11], r * Vector2(b[16 * k], b[16 * k + 2]).length())
				if carre: carre.troncs.append(o)
				else: murs.append(o)

# ------------------------------------------------------------------ l'herbe

func _herbes(h: Vector3) -> void:
	if not complet: return
	var r := ceili(portee_herbe / 16.0)
	var ici := Vector2i(floori(h.x / 16.0), floori(h.z / 16.0))
	for k in pelouses.keys():
		if maxi(absi(k.x - ici.x), absi(k.y - ici.y)) > r + 1:
			if pelouses[k]: pelouses[k].queue_free()
			pelouses.erase(k)
	if portee_herbe <= 0.0 or demandes_herbe.size() > 6: return
	for j in range(-r, r + 1):
		for i in range(-r, r + 1):
			var k := ici + Vector2i(i, j)
			if not pelouses.has(k):
				pelouses[k] = null
				demandes_herbe[reseau.demander({"t": "pousses", "x": k.x * 16.0, "z": k.y * 16.0, "cote": 16.0, "herbes": true, "part": 1.0})] = k

func batir_lieux(lieux: Array) -> void:
	for l in lieux:
		var id := int(l.id)
		if not batisses.has(id):
			batisses[id] = null
			demandes_batisses[reseau.demander({"t": "batisses", "lieu": id})] = id

# ------------------------------------------------------------------- le sol

# Hauteur du sol et de l'eau sous ce point, d'après le carré le plus fin que l'on voit.
func sol(x: float, z: float) -> Vector2:
	var cote := PETIT
	while cote <= 4096.0:
		var k := Vector3i(floori(x / cote), floori(z / cote), int(cote))
		if montres.has(k):
			var c: Carre = carres[k]
			var fx := (x - c.x) / cote * N
			var fz := (z - c.z) / cote * N
			var i := clampi(int(fx), 0, N - 1)
			var j := clampi(int(fz), 0, N - 1)
			fx -= i
			fz -= j
			var q := j * M + i
			var a := c.pos[q].y
			var b := c.pos[q + 1].y
			var d := c.pos[q + M].y
			var e := c.pos[q + M + 1].y
			var y := a + (b - a) * fx + (d - a) * fz if fx + fz < 1.0 else e + (d - e) * (1.0 - fx) + (b - e) * (1.0 - fz)
			return Vector2(y, c.eau[q if fx + fz < 1.0 else q + M + 1])
		cote *= 2.0
	return Vector2(0, 0)

# Ce que l'on heurte près d'ici : on glisse autour.
func ecarter(p: Vector3, rayon: float) -> Vector3:
	for v in murs:
		p = _pousser(p, v.x, v.y, v.z + rayon)
	var k := Vector3i(floori(p.x / PETIT), floori(p.z / PETIT), int(PETIT))
	if montres.has(k):
		var c: Carre = carres[k]
		for v in c.troncs:
			p = _pousser(p, c.x + v.x, c.z + v.y, v.z + rayon)
	return p

func _pousser(p: Vector3, x: float, z: float, r: float) -> Vector3:
	var dx := p.x - x
	var dz := p.z - z
	var d2 := dx * dx + dz * dz
	if d2 < r * r:
		var d := sqrt(maxf(d2, 0.0001))
		p.x = x + dx / d * r
		p.z = z + dz / d * r
	return p
