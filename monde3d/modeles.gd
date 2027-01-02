extends RefCounted
# Les arbres, les rochers et les maisons, construits ici plutôt qu'importés. L'ordre des sortes est
# celui du noyau (paysage.rs, `Sorte`).

enum { FEUILLU, SAPIN, PALMIER, ACACIA, BOULEAU, BUISSON, CACTUS, ROCHER, HERBE, FLEUR, ROSEAU, CAILLOU, MAISON, CLOCHER, TOUR, PUITS, PIERRE, ARCHE, FEU }
const OBJET := 0.0
const BOIS := 1.0
const MUR := 2.0
const PIERRE_TAILLEE := 3.0
const OMBRE := 4.0
const TIGE := 5.0
const FLAMME := 6.0

var st: SurfaceTool
var alea := RandomNumberGenerator.new()

func _commencer(graine: int) -> void:
	alea.seed = graine
	st = SurfaceTool.new()
	st.begin(Mesh.PRIMITIVE_TRIANGLES)

func _finir() -> ArrayMesh:
	st.index()
	return st.commit()

func _point(p: Vector3, n: Vector3, sorte: float, clair: float, souple := 0.0) -> void:
	st.set_normal(n)
	st.set_uv(Vector2(sorte, clair))
	st.set_uv2(Vector2(souple, 0.0))
	st.add_vertex(p)

func _tri(a: Vector3, b: Vector3, c: Vector3, sorte: float, clairs: Vector3, souple := 0.0) -> void:
	var n := (c - a).cross(b - a).normalized()
	_point(a, n, sorte, clairs.x, souple)
	_point(b, n, sorte, clairs.y, souple)
	_point(c, n, sorte, clairs.z, souple)

func _face(a: Vector3, b: Vector3, c: Vector3, d: Vector3, sorte: float, bas := 0.8, haut := 1.0) -> void:
	_tri(a, b, c, sorte, Vector3(bas, haut, haut))
	_tri(a, c, d, sorte, Vector3(bas, haut, bas))

# Un tronc de cône, de `a` à `b`, sans fonds.
func _tronc(a: Vector3, b: Vector3, ra: float, rb: float, cotes: int, sorte: float, bas := 0.6, haut := 1.0, souple_bas := 0.0, souple_haut := 0.0) -> void:
	var axe := (b - a).normalized()
	var u := axe.cross(Vector3(0.3, 0.1, 1.0)).normalized()
	var v := axe.cross(u)
	for k in cotes:
		var t0 := TAU * k / cotes
		var t1 := TAU * (k + 1) / cotes
		var d0 := u * cos(t0) + v * sin(t0)
		var d1 := u * cos(t1) + v * sin(t1)
		var p := [a + d0 * ra, a + d1 * ra, b + d1 * rb, b + d0 * rb]
		for q in [[0, d0, bas, souple_bas], [3, d0, haut, souple_haut], [2, d1, haut, souple_haut], [0, d0, bas, souple_bas], [2, d1, haut, souple_haut], [1, d1, bas, souple_bas]]:
			_point(p[q[0]], q[1], sorte, q[2], q[3])

# Une masse de feuillage ou un rocher : une boule bosselée.
func _boule(centre: Vector3, r: Vector3, finesse: int, bosses: float, sorte: float, bas := 0.55, haut := 1.15, souple := 0.0) -> void:
	var t := (1.0 + sqrt(5.0)) / 2.0
	var s: Array[Vector3] = [Vector3(-1, t, 0), Vector3(1, t, 0), Vector3(-1, -t, 0), Vector3(1, -t, 0), Vector3(0, -1, t), Vector3(0, 1, t), Vector3(0, -1, -t), Vector3(0, 1, -t), Vector3(t, 0, -1), Vector3(t, 0, 1), Vector3(-t, 0, -1), Vector3(-t, 0, 1)]
	var f := [0, 11, 5, 0, 5, 1, 0, 1, 7, 0, 7, 10, 0, 10, 11, 1, 5, 9, 5, 11, 4, 11, 10, 2, 10, 7, 6, 7, 1, 8, 3, 9, 4, 3, 4, 2, 3, 2, 6, 3, 6, 8, 3, 8, 9, 4, 9, 5, 2, 4, 11, 6, 2, 10, 8, 6, 7, 9, 8, 1]
	var triangles: Array = []
	for k in range(0, f.size(), 3):
		triangles.append([s[f[k]].normalized(), s[f[k + 1]].normalized(), s[f[k + 2]].normalized()])
	for q in finesse:
		var suite: Array = []
		for w in triangles:
			var ab: Vector3 = (w[0] + w[1]).normalized()
			var bc: Vector3 = (w[1] + w[2]).normalized()
			var ca: Vector3 = (w[2] + w[0]).normalized()
			suite.append_array([[w[0], ab, ca], [w[1], bc, ab], [w[2], ca, bc], [ab, bc, ca]])
		triangles = suite
	var graine := alea.randf() * 50.0
	for w in triangles:
		# L'ordre des sommets de Godot : face visible dans le sens des aiguilles d'une montre.
		for d: Vector3 in [w[0], w[2], w[1]]:
			var b := 1.0 + bosses * (sin(d.x * 5.1 + graine) * sin(d.y * 4.3 + graine * 1.7) + 0.6 * sin(d.z * 7.7 + graine * 0.6))
			var p := centre + d * r * b
			_point(p, (d / r).normalized(), sorte, lerpf(bas, haut, clampf(d.y * 0.5 + 0.5, 0.0, 1.0)), souple)

func _cone(y0: float, y1: float, r: float, cotes: int, bas: float, haut: float, souple: float, incline := 0.0) -> void:
	for k in cotes:
		var t0 := TAU * k / cotes
		var t1 := TAU * (k + 1) / cotes
		var creux := 1.0 - 0.16 * float(k % 2)
		var creux1 := 1.0 - 0.16 * float((k + 1) % 2)
		var a := Vector3(cos(t0) * r * creux, y0 - 0.12 * r * float(k % 2), sin(t0) * r * creux)
		var b := Vector3(cos(t1) * r * creux1, y0 - 0.12 * r * float((k + 1) % 2), sin(t1) * r * creux1)
		var h := Vector3(incline, y1, 0)
		var n0 := Vector3(cos(t0), 0.55, sin(t0)).normalized()
		var n1 := Vector3(cos(t1), 0.55, sin(t1)).normalized()
		_point(a, n0, OBJET, bas, souple * 0.6)
		_point(b, n1, OBJET, bas, souple * 0.6)
		_point(h, (n0 + n1).normalized(), OBJET, haut, souple)
		_point(a, n0, OBJET, bas, souple * 0.6)
		_point(Vector3(0, y0 + 0.1 * r, 0), Vector3(0, -1, 0), OBJET, bas * 0.6, 0.0)
		_point(b, n1, OBJET, bas, souple * 0.6)

func _palme(base: Vector3, tour: float, long: float, chute: float) -> void:
	var d := Vector3(cos(tour), 0, sin(tour))
	var c := Vector3(-d.z, 0, d.x)
	var avant := [base + c * 0.08, base - c * 0.08]
	for k in range(1, 5):
		var t := k / 4.0
		var p := base + d * long * t + Vector3(0, long * (0.34 * t - chute * t * t), 0)
		var l := 0.42 * sin(PI * (0.15 + 0.85 * t) * 0.97) + 0.02
		var ici := [p + c * l, p - c * l]
		_face(avant[0], ici[0], ici[1], avant[1], OBJET, 0.75, 1.05)
		avant = ici

func _boite(x: float, y0: float, y1: float, z: float, sorte: float, centre := Vector3.ZERO) -> void:
	var p := func(i: float, y: float, j: float) -> Vector3: return centre + Vector3(i * x, y, j * z)
	_face(p.call(-1, y0, 1), p.call(-1, y1, 1), p.call(1, y1, 1), p.call(1, y0, 1), sorte)
	_face(p.call(1, y0, -1), p.call(1, y1, -1), p.call(-1, y1, -1), p.call(-1, y0, -1), sorte)
	_face(p.call(1, y0, 1), p.call(1, y1, 1), p.call(1, y1, -1), p.call(1, y0, -1), sorte)
	_face(p.call(-1, y0, -1), p.call(-1, y1, -1), p.call(-1, y1, 1), p.call(-1, y0, 1), sorte)
	_face(p.call(-1, y1, 1), p.call(-1, y1, -1), p.call(1, y1, -1), p.call(1, y1, 1), sorte, 1.0)

func _toit(x: float, y0: float, y1: float, z: float) -> void:
	var a := [Vector3(-x, y0, z), Vector3(x, y0, z), Vector3(x, y0, -z), Vector3(-x, y0, -z), Vector3(-x, y1, 0), Vector3(x, y1, 0)]
	_face(a[0], a[4], a[5], a[1], OBJET, 0.85, 1.1)
	_face(a[2], a[5], a[4], a[3], OBJET, 0.85, 1.1)
	_tri(a[1], a[5], a[2], MUR, Vector3(0.9, 1.0, 0.9))
	_tri(a[3], a[4], a[0], MUR, Vector3(0.9, 1.0, 0.9))

# Le modèle de cette sorte ; `loin` : la version légère, pour les forêts de l'horizon.
func modele(sorte: int, loin: bool) -> ArrayMesh:
	_commencer(sorte * 31 + 7)
	match sorte:
		FEUILLU:
			if loin:
				_tronc(Vector3(0, -0.5, 0), Vector3(0, 2.6, 0), 0.34, 0.25, 3, BOIS, 0.6, 0.8)
				_boule(Vector3(0, 4.9, 0), Vector3(2.9, 3.2, 2.9), 0, 0.14, OBJET)
			else:
				_tronc(Vector3(0, -0.5, 0), Vector3(0.15, 3.4, 0), 0.36, 0.20, 6, BOIS, 0.6, 0.9)
				_tronc(Vector3(0.1, 2.5, 0), Vector3(1.3, 4.3, 0.5), 0.15, 0.06, 4, BOIS)
				_boule(Vector3(0, 5.2, 0), Vector3(2.5, 2.3, 2.4), 1, 0.12, OBJET, 0.5, 1.15, 0.8)
				_boule(Vector3(1.5, 4.2, 0.7), Vector3(1.6, 1.3, 1.5), 0, 0.12, OBJET, 0.45, 1.05, 0.6)
				_boule(Vector3(-1.3, 4.0, -0.8), Vector3(1.7, 1.4, 1.6), 0, 0.12, OBJET, 0.45, 1.05, 0.6)
				_boule(Vector3(-0.3, 6.8, 0.4), Vector3(1.5, 1.3, 1.5), 0, 0.12, OBJET, 0.75, 1.25, 1.0)
		SAPIN:
			if loin:
				_cone(1.0, 5.6, 2.1, 6, 0.55, 0.95, 0.0)
				_cone(4.0, 9.4, 1.5, 5, 0.75, 1.2, 0.0)
			else:
				_tronc(Vector3(0, -0.5, 0), Vector3(0, 3.0, 0), 0.30, 0.22, 6, BOIS, 0.6, 0.8)
				_cone(1.3, 4.6, 2.3, 10, 0.50, 0.85, 0.3)
				_cone(3.0, 6.3, 1.9, 10, 0.60, 0.95, 0.5)
				_cone(4.8, 7.9, 1.45, 8, 0.70, 1.05, 0.7)
				_cone(6.5, 9.6, 0.95, 8, 0.80, 1.25, 1.0, 0.08)
		PALMIER:
			var h := Vector3(0.9, 6.4, 0.2)
			_tronc(Vector3(0, -0.5, 0), Vector3(0.25, 3.0, 0.05), 0.26, 0.19, 5, BOIS, 0.8, 1.0)
			_tronc(Vector3(0.25, 3.0, 0.05), h, 0.19, 0.14, 5, BOIS, 1.0, 1.1)
			for k in (5 if loin else 9):
				_palme(h, TAU * k / (5.0 if loin else 9.0) + 0.2, 2.8 + 0.4 * alea.randf(), 0.62 + 0.25 * alea.randf())
		ACACIA:
			_tronc(Vector3(0, -0.5, 0), Vector3(0.3, 2.8, 0), 0.26, 0.16, 5, BOIS)
			if not loin:
				_tronc(Vector3(0.3, 2.6, 0), Vector3(1.7, 4.4, 0.4), 0.13, 0.06, 4, BOIS)
				_tronc(Vector3(0.3, 2.6, 0), Vector3(-1.4, 4.3, -0.5), 0.13, 0.06, 4, BOIS)
				_boule(Vector3(1.8, 4.5, 0.4), Vector3(2.0, 0.55, 1.8), 1, 0.10, OBJET, 0.6, 1.1, 0.5)
				_boule(Vector3(-1.5, 4.5, -0.5), Vector3(1.9, 0.5, 1.7), 1, 0.10, OBJET, 0.6, 1.1, 0.5)
			_boule(Vector3(0.2, 4.9, 0), Vector3(2.6, 0.65, 2.3), 0 if loin else 1, 0.10, OBJET, 0.6, 1.15, 0.5)
		BOULEAU:
			if not loin:
				_tronc(Vector3(0, -0.5, 0), Vector3(0.2, 5.6, 0), 0.17, 0.08, 5, MUR, 0.8, 1.0)
				_boule(Vector3(0.5, 4.3, 0.2), Vector3(1.0, 1.3, 1.0), 1, 0.14, OBJET, 0.55, 1.1, 0.8)
			_boule(Vector3(0.1, 5.8, 0), Vector3(1.35, 2.3, 1.35), 0 if loin else 1, 0.13, OBJET, 0.6, 1.2, 1.1)
		BUISSON:
			_boule(Vector3(0, 0.55, 0), Vector3(1.0, 0.8, 0.95), 0 if loin else 1, 0.14, OBJET, 0.5, 1.1, 0.2)
			if not loin:
				_boule(Vector3(0.8, 0.35, 0.3), Vector3(0.65, 0.55, 0.6), 0, 0.14, OBJET, 0.5, 1.0, 0.15)
		CACTUS:
			_tronc(Vector3(0, -0.3, 0), Vector3(0, 2.7, 0), 0.27, 0.22, 7, OBJET, 0.7, 1.0)
			_boule(Vector3(0, 2.7, 0), Vector3(0.23, 0.2, 0.23), 0, 0.0, OBJET, 0.9, 1.1)
			if not loin:
				_tronc(Vector3(0, 1.3, 0), Vector3(0.75, 1.5, 0), 0.14, 0.14, 6, OBJET)
				_tronc(Vector3(0.75, 1.45, 0), Vector3(0.78, 2.3, 0), 0.15, 0.12, 6, OBJET)
		ROCHER:
			_boule(Vector3(0, 0.35, 0), Vector3(1.3, 0.95, 1.05), 0 if loin else 1, 0.16, OBJET, 0.55, 1.15)
		CAILLOU:
			_boule(Vector3(0, 0.05, 0), Vector3(0.20, 0.12, 0.16), 0, 0.14, OBJET, 0.6, 1.1)
		HERBE, ROSEAU:
			var grand := 1.5 if sorte == ROSEAU else 0.42
			for k in 5:
				var t := TAU * k / 5.0 + alea.randf()
				var d := Vector3(cos(t), 0, sin(t))
				var c := Vector3(-d.z, 0, d.x) * (0.035 if sorte == ROSEAU else 0.045)
				var p := d * (0.05 + 0.22 * alea.randf())
				var h := grand * (0.65 + 0.6 * alea.randf())
				var bout := p + d * h * 0.35 + Vector3(0, h, 0)
				_point(p - c, Vector3.UP, OBJET, 0.0, 0.0)
				_point(p + c, Vector3.UP, OBJET, 0.0, 0.0)
				_point(bout, Vector3.UP, OBJET, 1.0, 1.0)
		FLEUR:
			for k in 3:
				var p := Vector3(0.3 * alea.randf() - 0.15, 0, 0.3 * alea.randf() - 0.15)
				var h := 0.30 + 0.18 * alea.randf()
				_point(p - Vector3(0.012, 0, 0), Vector3.UP, TIGE, 0.0)
				_point(p + Vector3(0.012, 0, 0), Vector3.UP, TIGE, 0.0)
				_point(p + Vector3(0, h, 0), Vector3.UP, TIGE, 1.0, 0.8)
				for q in 5:
					var t := TAU * q / 5.0
					var o := p + Vector3(0, h, 0)
					_point(o, Vector3.UP, OBJET, 0.6, 0.8)
					_point(o + Vector3(cos(t), 0.25, sin(t)) * 0.062, Vector3.UP, OBJET, 1.0, 0.8)
					_point(o + Vector3(cos(t + 1.1), 0.25, sin(t + 1.1)) * 0.062, Vector3.UP, OBJET, 1.0, 0.8)
		MAISON:
			_boite(3.4, -1.5, 2.7, 2.6, MUR)
			_toit(3.9, 2.55, 5.6, 3.2)
			_boite(0.35, 2.0, 6.1, 0.35, PIERRE_TAILLEE, Vector3(2.0, 0, 0.9))
			_boite(0.55, -0.2, 1.9, 0.06, BOIS, Vector3(-0.6, 0, 2.6))
			for x in [-2.3, 1.5]:
				_boite(0.42, 1.0, 1.9, 0.06, OMBRE, Vector3(x, 0, 2.6))
				_boite(0.42, 1.0, 1.9, 0.06, OMBRE, Vector3(x, 0, -2.6))
			# Les poutres, qui se voient sur la chaux.
			for x in [-3.3, -1.5, 0.4, 3.3]:
				_boite(0.11, -0.2, 2.6, 0.05, BOIS, Vector3(x, 0, 2.6))
				_boite(0.11, -0.2, 2.6, 0.05, BOIS, Vector3(x, 0, -2.6))
		CLOCHER:
			_boite(2.0, -1.5, 9.5, 2.0, PIERRE_TAILLEE)
			_boite(0.5, 6.8, 8.6, 2.05, OMBRE)
			_boite(2.05, 6.8, 8.6, 0.5, OMBRE)
			_boite(3.2, -1.5, 4.4, 5.0, PIERRE_TAILLEE, Vector3(0, 0, 6.5))
			_cone(9.3, 16.5, 2.9, 8, 0.8, 1.1, 0.0)
		TOUR:
			_tronc(Vector3(0, -2, 0), Vector3(0, 9.0, 0), 3.2, 2.8, 12, PIERRE_TAILLEE, 0.65, 1.0)
			_tronc(Vector3(0, 9.0, 0), Vector3(0, 10.2, 0), 3.3, 3.3, 12, PIERRE_TAILLEE, 0.9, 1.05)
			for k in 6:
				_boite(0.55, 10.1, 11.0, 0.55, PIERRE_TAILLEE, Vector3(cos(TAU * k / 6.0), 0, sin(TAU * k / 6.0)) * 2.8)
			_tronc(Vector3(0, 9.9, 0), Vector3(0, 10.0, 0), 3.2, 0.05, 12, PIERRE_TAILLEE, 0.6, 0.6)
		PUITS:
			_tronc(Vector3(0, -0.4, 0), Vector3(0, 0.9, 0), 1.1, 1.05, 10, PIERRE_TAILLEE)
			_tronc(Vector3(0, 0.6, 0), Vector3(0, 0.61, 0), 1.0, 0.02, 10, OMBRE)
			for x in [-1.0, 1.0]:
				_tronc(Vector3(x, 0, 0), Vector3(x, 2.5, 0), 0.08, 0.08, 4, BOIS)
			_toit(1.4, 2.4, 3.1, 0.9)
		PIERRE:
			_tronc(Vector3(0, -0.6, 0), Vector3(0.1, 2.9, 0.05), 0.75, 0.42, 5, OBJET, 0.6, 1.05)
			_boule(Vector3(0.1, 2.85, 0.05), Vector3(0.44, 0.22, 0.44), 0, 0.1, OBJET, 0.9, 1.1)
		ARCHE:
			_boite(0.9, -1.5, 5.2, 1.0, OBJET, Vector3(-2.5, 0, 0))
			_boite(0.9, -1.5, 5.2, 1.0, OBJET, Vector3(2.5, 0, 0))
			_boite(3.9, 5.2, 6.6, 1.2, OBJET)
			_boite(1.6, -1.0, 5.1, 0.5, OMBRE, Vector3(0, 0, -0.6))
			_boule(Vector3(0, 2.5, -7.0), Vector3(8.0, 6.5, 6.5), 1, 0.12, OBJET, 0.5, 1.0)
		FEU:
			for k in 5:
				var t := TAU * k / 5.0
				_tronc(Vector3(cos(t) * 0.6, 0, sin(t) * 0.6), Vector3(0, 0.55, 0), 0.08, 0.06, 4, BOIS)
			_tronc(Vector3(0, 0.15, 0), Vector3(0, 1.2, 0), 0.30, 0.02, 5, FLAMME, 1.0, 1.1, 0.0, 0.3)
	return _finir()
