extends Node3D
# Marcher dans le pays par les yeux du héros. La partie décide de tout ; ici, on regarde et on avance.

const Reseau := preload("res://reseau.gd")
const Pays := preload("res://pays.gd")
const Ciel := preload("res://ciel.gd")
const Ecran := preload("res://ecran.gd")

const MARCHE := 5.2
const COURSE := 11.5
const YEUX := 1.68

var reseau = Reseau.new()
var pays: Node3D = Pays.new()
var ciel: Node3D = Ciel.new()
var ecran: Control = Ecran.new()
var camera := Camera3D.new()
var pinceau := MeshInstance3D.new()

var etat := {}
var cle := ""
var place := false
var pos := Vector3.ZERO
var hauteur := 0.0
var tour := 0.0
var tangage := -0.04
var allure := 0.0
var pas := 0.0
var court := false
var nage := false

# Le temps que l'on a marché sans l'avoir encore dit à la partie.
var metres := 0.0
var depuis := 0.0
var envoi := false
var suspendu := false
var proche := -1

var options := {"qualite": 1, "mesures": true, "sensibilite": 1.0}
var echelle := 0.85
var derniers := PackedFloat32Array()
var juge := 0.0
var film := ""
var essai := {}
var attendu := 0
var figure := false # pour les essais : on ne bouge plus tout seul
var memoire := 0

func _ready() -> void:
	var port := 0
	var mot := ""
	for a in OS.get_cmdline_user_args():
		if a.begins_with("--port="): port = int(a.substr(7))
		elif a.begins_with("--cle="): mot = a.substr(6)
		elif a.begins_with("--film="): film = a.substr(7)
		elif a.begins_with("--essai="): essai = JSON.parse_string(a.substr(8))
	var touches := _touches()
	add_child(ciel)
	ciel.preparer(touches)
	pays.reseau = reseau
	add_child(pays)
	pays.preparer(touches)
	camera.far = 9000.0
	camera.near = 0.15
	camera.fov = 68.0
	add_child(camera)
	camera.current = true
	var q := QuadMesh.new()
	q.size = Vector2(2, 2)
	var m := ShaderMaterial.new()
	m.shader = load("res://pinceau.gdshader")
	m.render_priority = 100
	q.material = m
	pinceau.mesh = q
	pinceau.custom_aabb = AABB(Vector3(-1e5, -1e5, -1e5), Vector3(2e5, 2e5, 2e5))
	pinceau.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	camera.add_child(pinceau)
	var couche := CanvasLayer.new()
	add_child(couche)
	couche.add_child(ecran)
	ecran.preparer(self)
	reseau.recu.connect(_recu)
	reseau.coupe.connect(_coupe)
	get_tree().set_auto_accept_quit(false)
	_appliquer_options()
	if port > 0:
		reseau.ouvrir(port, mot)
	else:
		ecran.message("Le paysage s'ouvre depuis Questarium.")

# Les touches du pinceau : trois bruits dans une image qui se répète sans couture.
func _touches() -> Texture2D:
	var l: Array[Image] = []
	for d in [[FastNoiseLite.TYPE_SIMPLEX_SMOOTH, 0.016, 4], [FastNoiseLite.TYPE_CELLULAR, 0.055, 2], [FastNoiseLite.TYPE_SIMPLEX, 0.09, 2]]:
		var b := FastNoiseLite.new()
		b.noise_type = d[0]
		b.frequency = d[1]
		b.fractal_octaves = d[2]
		b.seed = l.size() * 17 + 3
		if d[0] == FastNoiseLite.TYPE_CELLULAR:
			b.cellular_return_type = FastNoiseLite.RETURN_CELL_VALUE
			b.domain_warp_enabled = true
			b.domain_warp_amplitude = 14.0
			b.domain_warp_frequency = 0.03
		l.append(b.get_seamless_image(256, 256))
	var v := PackedByteArray()
	v.resize(256 * 256 * 3)
	var d := [l[0].get_data(), l[1].get_data(), l[2].get_data()]
	for k in 65536:
		v[3 * k] = d[0][k]
		v[3 * k + 1] = d[1][k]
		v[3 * k + 2] = d[2][k]
	var i := Image.create_from_data(256, 256, false, Image.FORMAT_RGB8, v)
	i.generate_mipmaps()
	return ImageTexture.create_from_image(i)

func _appliquer_options() -> void:
	var q := clampi(int(options.get("qualite", 1)), 0, 2)
	pays.finesse = [1.15, 1.5, 2.0][q]
	pays.densite = [0.5, 1.0, 1.5][q]
	pays.portee_herbe = [0.0, 36.0, 48.0][q]
	pays.matiere_herbe.set_shader_parameter("portee", maxf(pays.portee_herbe, 1.0))
	pays.ombres = q > 0
	ciel.soleil.shadow_enabled = q > 0
	pinceau.visible = q > 0
	get_viewport().msaa_3d = Viewport.MSAA_DISABLED if q == 0 else Viewport.MSAA_2X
	echelle = [0.60, 0.80, 1.0][q]
	# Sur un écran très fin, autant de points ne se voient pas.
	var large := float(get_window().size.x)
	if large > 2000.0: echelle *= 2000.0 / large
	_regler_echelle(echelle)

func _regler_echelle(e: float) -> void:
	echelle = e
	get_viewport().scaling_3d_mode = Viewport.SCALING_3D_MODE_BILINEAR
	get_viewport().scaling_3d_scale = e

func regler(k: String, v) -> void:
	options[k] = v
	_appliquer_options()
	reseau.demander({"t": "reglage", "cle": k, "valeur": v})

# --------------------------------------------------------------- la partie

func _recu(sorte: int, numero: int, v: PackedByteArray) -> void:
	match sorte:
		67, 80, 66: pays.donner(sorte, numero, v)
		69, 79: _etat(JSON.parse_string(v.get_string_from_utf8()), sorte == 79)
		77: memoire = int(JSON.parse_string(v.get_string_from_utf8()).libre)
		88:
			envoi = false
			ecran.message(v.get_string_from_utf8())

func _etat(e, retour: bool) -> void:
	if e == null: return
	var premier := etat.is_empty()
	etat = e
	envoi = false
	if premier and e.options:
		options.merge(e.options, true)
		_appliquer_options()
	if e.cle != cle:
		# Une autre contrée, ou une autre saison : tout le pays change.
		cle = e.cle
		pays.etendue = e.etendue
		pays.oublier()
		place = false
	if retour or premier:
		place = false
		suspendu = false
		pas = 0.0
	if not place:
		pos = Vector3(e.x, 0, e.z)
		metres = 0.0
		place = true
		hauteur = NAN
		if premier or not e.en_marche: _regarder_au_loin()
	pays.batir_lieux(e.lieux)
	ciel.temps(e.meteo)
	suspendu = e.arret != ""
	ecran.montrer(e)

# On sort d'un lieu tourné vers son chemin le plus proche, pas vers un mur.
func _regarder_au_loin() -> void:
	var mieux := 1e9
	for l in etat.lieux:
		var d := Vector2(l.x - pos.x, l.z - pos.z)
		if d.length() > 150.0 and d.length() < mieux:
			mieux = d.length()
			tour = atan2(-d.x, -d.y)

func minutes() -> float:
	return fmod(float(etat.minutes) + metres / float(etat.metres_par_heure) * 60.0, 1440.0)

func _dire_la_marche(lieu := -1) -> void:
	if envoi or etat.is_empty(): return
	var m := int(metres / float(etat.metres_par_heure) * 60.0)
	metres -= m / 60.0 * float(etat.metres_par_heure)
	depuis = 0.0
	envoi = true
	var d := {"t": "marche", "x": pos.x, "z": pos.z, "minutes": m}
	if lieu >= 0: d["lieu"] = lieu
	reseau.demander(d)

func entrer() -> void:
	if proche >= 0 and not suspendu:
		ecran.message("…")
		_dire_la_marche(proche)
		suspendu = true

func fermer() -> void:
	if not suspendu and metres > 3.0: _dire_la_marche()
	reseau.demander({"t": "fermer"})
	Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
	suspendu = true

func _coupe() -> void:
	# L'application est partie : sous Linux, ce programme aussi.
	if OS.get_name() != "iOS": get_tree().quit()

func _notification(quoi: int) -> void:
	if quoi == NOTIFICATION_WM_CLOSE_REQUEST:
		fermer()
		await get_tree().create_timer(0.4).timeout
		get_tree().quit()

# ------------------------------------------------------------------ avancer

func _process(delta: float) -> void:
	reseau.ecouter()
	_mesurer(delta)
	if options.has("rare"): RenderingServer.render_loop_enabled = Engine.get_process_frames() % int(options.rare) == 0
	if options.has("promenade") and Engine.get_process_frames() % 20 == 0:
		print("ESSAI image ", Engine.get_process_frames(), " place ", place, " pays ", pays.complet, " pas ", pas, " durée ", snappedf(delta, 0.01))
	if not place: return
	pays.suivre(pos, delta)
	if pays.complet:
		_bouger(minf(delta, 0.1))
	var s: Vector2 = pays.sol(pos.x, pos.z)
	camera.position = Vector3(pos.x, hauteur if not is_nan(hauteur) else s.x + YEUX, pos.z)
	camera.rotation = Vector3(tangage, tour, 0)
	ciel.avancer(minutes(), float(etat.latitude), etat.saison, etat.lever, etat.coucher, camera.position, minf(delta, 0.1))
	pays.matiere_herbe.set_shader_parameter("heros", camera.position)
	var gel := clampf((-3.0 - float(etat.degres)) / 6.0, 0.0, 1.0)
	for m in [pays.matiere_pousse, pays.matiere_herbe, pays.matiere_eau]:
		m.set_shader_parameter("vent", ciel.ici.vent)
	for m in [pays.matiere_sol, pays.matiere_pousse]:
		m.set_shader_parameter("mouille", ciel.mouille)
	pays.matiere_pousse.set_shader_parameter("nuit", ciel.nuit)
	for d in [["ciel_haut", ciel.haut], ["ciel_bas", ciel.bas], ["soleil_couleur", ciel.couleur_soleil * ciel.soleil.light_energy], ["clarte", ciel.clarte]]:
		pays.matiere_eau.set_shader_parameter(d[0], Ciel.lineaire(d[1]))
	pays.matiere_eau.set_shader_parameter("soleil", ciel.direction)
	pays.matiere_eau.set_shader_parameter("gel", gel)
	_regarder_les_lieux()
	ecran.suivre(delta)
	if film != "":
		# Sans carte graphique, chaque image coûte : on ne dessine que les dernières.
		RenderingServer.render_loop_enabled = attendu > int(essai.get("images", 40)) - 6
		if pays.complet: _filmer()

# Pour les essais : une vue précise, une image, et l'on s'en va.
func _filmer() -> void:
	attendu += 1
	if attendu == 1:
		figure = true
		tour = deg_to_rad(float(essai.get("tour", rad_to_deg(tour))))
		tangage = deg_to_rad(float(essai.get("tangage", -2.0)))
		if essai.has("meteo"):
			ciel.premier = true
			etat.meteo = essai.meteo
			ciel.temps(essai.meteo)
		if essai.has("minutes"): etat.minutes = essai.minutes
		if essai.has("lieu"):
			for l in etat.lieux:
				if int(l.id) == int(essai.lieu):
					pos = Vector3(l.x + essai.get("dx", 0.0), 0, l.z + essai.get("dz", 0.0))
					hauteur = NAN
		if essai.has("x"):
			pos = Vector3(essai.x, 0, essai.z)
			hauteur = NAN
	if attendu > 3 and essai.has("haut"): hauteur = pays.sol(pos.x, pos.z).x + float(essai.haut)
	if attendu == int(essai.get("images", 40)) and pays.voulus.is_empty() and pays.demandes_herbe.is_empty():
		get_viewport().get_texture().get_image().save_png(film)
		print("FILM ", film, " ", JSON.stringify(mesures()), " pos ", pos)
		get_tree().quit()
	elif attendu == int(essai.get("images", 40)): attendu -= 1

func _bouger(delta: float) -> void:
	var v: Vector2 = ecran.manette
	if ecran.menu.visible or suspendu: v = Vector2.ZERO
	else:
		for t in [[KEY_W, Vector2(0, -1)], [KEY_UP, Vector2(0, -1)], [KEY_S, Vector2(0, 1)], [KEY_DOWN, Vector2(0, 1)], [KEY_A, Vector2(-1, 0)], [KEY_LEFT, Vector2(-1, 0)], [KEY_D, Vector2(1, 0)], [KEY_RIGHT, Vector2(1, 0)]]:
			if Input.is_physical_key_pressed(t[0]): v += t[1]
		var j := Vector2(Input.get_joy_axis(0, JOY_AXIS_LEFT_X), Input.get_joy_axis(0, JOY_AXIS_LEFT_Y))
		if j.length() > 0.2: v += j
		var r := Vector2(Input.get_joy_axis(0, JOY_AXIS_RIGHT_X), Input.get_joy_axis(0, JOY_AXIS_RIGHT_Y))
		if r.length() > 0.15: tourner(r * delta * 900.0)
	# Pour les essais : le héros marche tout seul, puis l'on revient.
	if options.has("promenade") and not suspendu:
		v = Vector2(0, -1)
		if pas >= float(options.promenade):
			reseau.demander({"t": "mesures", "mesures": mesures()})
			fermer()
	v = v.limit_length(1.0)
	var vite := COURSE if court or Input.is_physical_key_pressed(KEY_SHIFT) else MARCHE
	var s: Vector2 = pays.sol(pos.x, pos.z)
	var fond := s.y - s.x
	nage = fond > 1.25
	if nage: vite = 2.4
	elif fond > 0.25: vite *= lerpf(0.8, 0.4, clampf((fond - 0.25) / 1.0, 0.0, 1.0))
	allure = lerpf(allure, vite * v.length(), 1.0 - exp(-delta * 7.0))
	if v.length() > 0.02 and allure > 0.05:
		var d := Vector3(v.x, 0, v.y).normalized().rotated(Vector3.UP, tour)
		var pente: float = (pays.sol(pos.x + d.x * 1.2, pos.z + d.z * 1.2).x - s.x) / 1.2
		var frein := clampf(1.0 - maxf(pente, 0.0) * 0.75, 0.18, 1.0) if not nage else 1.0
		if pente > 1.5 and not nage: frein = 0.0
		var avant := pos
		pos += d * allure * frein * delta
		pos = pays.ecarter(pos, 0.45)
		# Le bord de la contrée, et le large : on ne va pas plus loin à pied.
		var bord := 420.0
		pos.x = clampf(pos.x, -bord, pays.etendue + bord)
		pos.z = clampf(pos.z, -bord, pays.etendue + bord)
		var la: Vector2 = pays.sol(pos.x, pos.z)
		if la.y < 0.5 and la.x < -9.0 and la.x < s.x:
			pos = avant
			ecran.souffler("Trop loin du rivage : la mer vous repousse.")
		elif pos.x <= -bord or pos.z <= -bord or pos.x >= pays.etendue + bord or pos.z >= pays.etendue + bord:
			ecran.souffler("Au-delà commence une autre contrée. On y passe par un port, un col ou une frontière.")
		var fait := Vector2(pos.x - avant.x, pos.z - avant.z).length()
		metres += fait
		pas += fait
	s = pays.sol(pos.x, pos.z)
	var voulue := maxf(s.x + YEUX, s.y + 0.35)
	voulue += sin(pas * 2.3) * 0.028 * clampf(allure / MARCHE, 0.0, 1.3) if not nage else sin(Time.get_ticks_msec() * 0.0021) * 0.05
	hauteur = voulue if is_nan(hauteur) else lerpf(hauteur, voulue, 1.0 - exp(-delta * 13.0))
	depuis += delta
	# Assez souvent pour que la faim, le ciel et les rencontres suivent le pas.
	var m := metres / float(etat.metres_par_heure) * 60.0
	if not suspendu and not figure and (m >= 20.0 or (m >= 1.0 and depuis > 25.0)): _dire_la_marche()

func tourner(d: Vector2) -> void:
	var f := 0.0030 * float(options.get("sensibilite", 1.0))
	tour = wrapf(tour - d.x * f, -PI, PI)
	tangage = clampf(tangage - d.y * f, -1.35, 1.35)

func _unhandled_input(e: InputEvent) -> void:
	if e is InputEventMouseMotion and Input.mouse_mode == Input.MOUSE_MODE_CAPTURED:
		tourner(e.relative)
	elif e is InputEventKey and e.pressed and not e.echo:
		match e.physical_keycode:
			KEY_ESCAPE: ecran.ouvrir_menu(not ecran.menu.visible)
			KEY_E, KEY_ENTER: entrer()
			KEY_R: ecran.recit.visible = not ecran.recit.visible
			KEY_F3: regler("mesures", not options.mesures)

func _regarder_les_lieux() -> void:
	proche = -1
	for l in etat.lieux:
		if Vector2(l.x - pos.x, l.z - pos.z).length() < 74.0: proche = int(l.id)
	ecran.proposer(proche)

# ------------------------------------------------------------------ mesurer

func _mesurer(delta: float) -> void:
	derniers.append(delta)
	if derniers.size() > 240: derniers = derniers.slice(120)
	juge += delta
	if juge < 4.0 or not pays.complet or film != "": return
	juge = 0.0
	reseau.demander({"t": "memoire"})
	# Si l'appareil peine, on dessine moins de points plutôt que de saccader.
	var n := images_par_seconde()
	if n < 48.0 and echelle > 0.42: _regler_echelle(maxf(0.42, echelle - 0.07))

func images_par_seconde() -> float:
	var s := 0.0
	var k := 0
	for i in range(maxi(0, derniers.size() - 90), derniers.size()):
		s += derniers[i]
		k += 1
	return k / maxf(s, 0.0001)

# Les pires images : ce sont elles que l'on sent.
func pires() -> float:
	var l := derniers.duplicate()
	l.sort()
	return 1.0 / maxf(l[int(l.size() * 0.98)] if l.size() > 0 else 1.0, 0.0001)

func mesures() -> Dictionary:
	return {
		"images": snappedf(images_par_seconde(), 0.1), "pires": snappedf(pires(), 0.1), "echelle": snappedf(echelle, 0.01),
		"memoire": int(Performance.get_monitor(Performance.MEMORY_STATIC) / 1048576.0), "video": int(Performance.get_monitor(Performance.RENDER_VIDEO_MEM_USED) / 1048576.0), "libre": memoire,
		"triangles": int(Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME)), "appels": int(Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME)),
		"moteur": RenderingServer.get_current_rendering_method(), "carte": RenderingServer.get_video_adapter_name(),
	}
