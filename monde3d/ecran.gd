extends Control
# Ce qui s'écrit par-dessus le paysage : l'heure, les lieux, les boutons, le récit et les mesures.

var jeu
var manette := Vector2.ZERO
var doigts := {} # numéro -> "marche" ou "regard"
var centre := Vector2.ZERO
var echelle := 1.0

var heure := Label.new()
var ou := Label.new()
var groupe := Label.new()
var carte := PanelContainer.new()
var texte_carte := Label.new()
var bouton_carte := Button.new()
var souffle := Label.new()
var reste_souffle := 0.0
var explique := false
const AIDE_DOIGT := "Glissez un doigt à gauche de l'écran pour marcher, à droite pour regarder."
const AIDE_CLAVIER := "ZQSD ou les flèches : marcher. Un clic, puis la souris : regarder.\nMaj : courir. E : entrer. R : le récit. Échap : le menu, et rendre la souris."
var boutons := HBoxContainer.new()
var courir := Button.new()
var recit := PanelContainer.new()
var texte_recit := RichTextLabel.new()
var menu := PanelContainer.new()
var chiffres := Label.new()
var voile := ColorRect.new()
var texte_voile := Label.new()
var temps_chiffres := 0.0
var derniere := -1
var qualites: Array[Button] = []

const ENCRE := Color(0.20, 0.16, 0.11)
const PAPIER := Color(0.95, 0.90, 0.78, 0.93)

func _fond(c: Color, marge := 12) -> StyleBoxFlat:
	var f := StyleBoxFlat.new()
	f.bg_color = c
	f.set_corner_radius_all(10)
	f.set_content_margin_all(marge)
	return f

func preparer(j) -> void:
	jeu = j
	set_anchors_and_offsets_preset(PRESET_FULL_RECT)
	mouse_filter = MOUSE_FILTER_IGNORE
	# Des lettres de taille normale, même sur un écran très fin.
	var f := DisplayServer.screen_get_scale()
	if OS.get_name() != "iOS": f = maxf(1.0, DisplayServer.screen_get_dpi() / 110.0) if DisplayServer.screen_get_dpi() > 140 else 1.0
	get_window().content_scale_factor = f
	var t := Theme.new()
	t.default_font_size = 17
	t.set_color("font_color", "Button", ENCRE)
	t.set_color("font_hover_color", "Button", ENCRE)
	t.set_color("font_pressed_color", "Button", ENCRE)
	t.set_color("font_focus_color", "Button", ENCRE)
	t.set_stylebox("normal", "Button", _fond(PAPIER))
	t.set_stylebox("hover", "Button", _fond(Color(1.0, 0.96, 0.86, 0.97)))
	t.set_stylebox("pressed", "Button", _fond(Color(0.86, 0.72, 0.42, 0.97)))
	t.set_stylebox("focus", "Button", StyleBoxEmpty.new())
	t.set_stylebox("panel", "PanelContainer", _fond(PAPIER, 16))
	theme = t
	for l in [heure, ou, groupe, souffle, chiffres]:
		l.add_theme_color_override("font_color", Color(1, 0.98, 0.92))
		l.add_theme_color_override("font_shadow_color", Color(0, 0, 0, 0.75))
		l.add_theme_constant_override("shadow_offset_x", 1)
		l.add_theme_constant_override("shadow_offset_y", 1)
		l.add_theme_constant_override("shadow_outline_size", 5)
		l.mouse_filter = MOUSE_FILTER_IGNORE
	var gauche := VBoxContainer.new()
	gauche.mouse_filter = MOUSE_FILTER_IGNORE
	gauche.position = Vector2(20, 16)
	gauche.add_child(heure)
	gauche.add_child(ou)
	gauche.add_child(groupe)
	add_child(gauche)
	heure.add_theme_font_size_override("font_size", 21)
	groupe.add_theme_font_size_override("font_size", 14)
	# En haut à droite : récit, allure, menu.
	add_child(boutons)
	boutons.add_theme_constant_override("separation", 10)
	courir.text = "Courir"
	courir.toggle_mode = true
	courir.toggled.connect(func(v): jeu.court = v)
	var b := Button.new()
	b.text = "Récit"
	b.pressed.connect(func(): recit.visible = not recit.visible)
	var m := Button.new()
	m.text = "Menu"
	m.pressed.connect(func(): ouvrir_menu(true))
	for x in [courir, b, m]:
		x.focus_mode = FOCUS_NONE
		x.custom_minimum_size = Vector2(0, 46)
		boutons.add_child(x)
	# La carte d'un lieu où entrer, ou d'un danger.
	var h := HBoxContainer.new()
	h.add_theme_constant_override("separation", 18)
	texte_carte.add_theme_color_override("font_color", ENCRE)
	texte_carte.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	texte_carte.custom_minimum_size = Vector2(250, 0)
	texte_carte.size_flags_vertical = SIZE_SHRINK_CENTER
	bouton_carte.custom_minimum_size = Vector2(130, 50)
	bouton_carte.focus_mode = FOCUS_NONE
	bouton_carte.add_theme_stylebox_override("normal", _fond(Color(0.86, 0.72, 0.42)))
	h.add_child(texte_carte)
	h.add_child(bouton_carte)
	carte.add_child(h)
	carte.visible = false
	add_child(carte)
	bouton_carte.pressed.connect(func():
		if jeu.etat.get("arret", "") != "": jeu.fermer()
		else: jeu.entrer())
	add_child(souffle)
	souffle.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	souffle.add_theme_font_size_override("font_size", 19)
	# Le récit.
	texte_recit.bbcode_enabled = false
	texte_recit.add_theme_color_override("default_color", ENCRE)
	texte_recit.custom_minimum_size = Vector2(360, 300)
	recit.add_child(texte_recit)
	recit.visible = false
	add_child(recit)
	_faire_le_menu()
	chiffres.add_theme_font_size_override("font_size", 13)
	add_child(chiffres)
	voile.color = Color(0.16, 0.20, 0.18)
	voile.set_anchors_and_offsets_preset(PRESET_FULL_RECT)
	voile.mouse_filter = MOUSE_FILTER_IGNORE
	texte_voile.text = "Le pays se dessine…"
	texte_voile.set_anchors_and_offsets_preset(PRESET_FULL_RECT)
	texte_voile.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	texte_voile.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	texte_voile.add_theme_font_size_override("font_size", 24)
	voile.add_child(texte_voile)
	add_child(voile)
	move_child(voile, 0)

func _faire_le_menu() -> void:
	var v := VBoxContainer.new()
	v.add_theme_constant_override("separation", 12)
	var titre := func(s: String) -> Label:
		var l := Label.new()
		l.text = s
		l.add_theme_color_override("font_color", ENCRE)
		return l
	var reprendre := Button.new()
	reprendre.text = "Continuer à marcher"
	reprendre.pressed.connect(func(): ouvrir_menu(false))
	var revenir := Button.new()
	revenir.text = "Revenir au jeu"
	revenir.pressed.connect(func():
		ouvrir_menu(false)
		jeu.fermer())
	v.add_child(reprendre)
	v.add_child(revenir)
	v.add_child(titre.call("Qualité de l'image"))
	var h := HBoxContainer.new()
	for k in 3:
		var b := Button.new()
		b.text = ["Légère", "Normale", "Belle"][k]
		b.toggle_mode = true
		b.pressed.connect(func(): jeu.regler("qualite", k))
		qualites.append(b)
		h.add_child(b)
	v.add_child(h)
	v.add_child(titre.call("Vitesse du regard"))
	var s := HSlider.new()
	s.min_value = 0.3
	s.max_value = 2.5
	s.step = 0.1
	s.value = 1.0
	s.custom_minimum_size = Vector2(260, 40)
	s.drag_ended.connect(func(_c): jeu.regler("sensibilite", s.value))
	v.add_child(s)
	var c := Button.new()
	c.text = "Montrer ou cacher les mesures"
	c.pressed.connect(func(): jeu.regler("mesures", not jeu.options.mesures))
	v.add_child(c)
	for x in v.get_children():
		if x is Button:
			x.custom_minimum_size = Vector2(280, 50)
			x.focus_mode = FOCUS_NONE
	var aide: Label = titre.call(AIDE_DOIGT if OS.get_name() == "iOS" else AIDE_CLAVIER)
	aide.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	aide.custom_minimum_size = Vector2(280, 0)
	aide.add_theme_font_size_override("font_size", 14)
	v.add_child(aide)
	menu.add_child(v)
	menu.visible = false
	add_child(menu)

func ouvrir_menu(v: bool) -> void:
	menu.visible = v
	for k in 3: qualites[k].button_pressed = k == int(jeu.options.qualite)
	if v: Input.mouse_mode = Input.MOUSE_MODE_VISIBLE

func message(s: String) -> void:
	texte_voile.text = s
	souffler(s)

func souffler(s: String, duree := 4.0) -> void:
	souffle.text = s
	reste_souffle = duree

func montrer(e: Dictionary) -> void:
	ou.text = (e.ou if e.ou else _lieu(int(e.lieu)).get("nom", "")) + "\n" + "%s, %s, %d °C" % [e.contree, e.meteo, int(e.degres)]
	var g := PackedStringArray()
	for h in e.groupe:
		var s := "%s %d/%d" % [h.nom, h.pv, h.pv_max]
		if h.besoins: s += "  (faim %d, soif %d, fatigue %d)" % h.besoins
		g.append(s)
	groupe.text = "\n".join(g)
	var l: Array = e.recits.duplicate()
	l.reverse()
	texte_recit.text = "\n\n".join(PackedStringArray(l))
	if e.derniere != null and int(e.derniere) != derniere:
		if derniere >= 0 and l.size() > 0 and e.arret == "": souffler(str(l[-1]).left(160))
		derniere = int(e.derniere)
	for k in 3: qualites[k].button_pressed = k == int(jeu.options.qualite)

func _lieu(id: int) -> Dictionary:
	for l in jeu.etat.get("lieux", []):
		if int(l.id) == id: return l
	return {}

func proposer(id: int) -> void:
	var a: String = jeu.etat.get("arret", "")
	if a == "danger":
		texte_carte.text = "Danger ! " + str(jeu.etat.recits[0]).left(170)
		bouton_carte.text = "Faire face"
	elif a != "":
		texte_carte.text = "On ne peut pas marcher ici pour le moment."
		bouton_carte.text = "Revenir au jeu"
	elif id >= 0:
		var l := _lieu(id)
		texte_carte.text = "%s\n%s" % [l.nom, l.sorte] if l.connu else "Un lieu que vous ne connaissez pas"
		bouton_carte.text = "Entrer"
	carte.visible = (a != "" or id >= 0) and not menu.visible and not voile.visible

func suivre(delta: float) -> void:
	var t := get_viewport_rect().size
	position = Vector2.ZERO
	size = t
	voile.visible = not jeu.pays.complet
	if not voile.visible and not explique:
		explique = true
		souffler(AIDE_DOIGT if OS.get_name() == "iOS" else AIDE_CLAVIER, 14.0)
	var m: float = jeu.minutes()
	heure.text = "Jour %d, %02d h %02d" % [int(jeu.etat.jour) + (1 if m < float(jeu.etat.minutes) - 1.0 else 0), int(m) / 60, int(m) % 60]
	boutons.position = Vector2(t.x - boutons.size.x - 20, 16)
	carte.size = Vector2.ZERO
	carte.position = Vector2((t.x - carte.size.x) / 2, t.y - carte.size.y - 26)
	menu.size = Vector2.ZERO
	menu.position = (t - menu.size) / 2
	recit.position = Vector2(t.x - recit.size.x - 20, 76)
	reste_souffle -= delta
	souffle.visible = reste_souffle > 0.0 and not menu.visible
	souffle.size = Vector2(minf(t.x - 80, 760), 0)
	souffle.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	souffle.position = Vector2((t.x - souffle.size.x) / 2, t.y * 0.20)
	souffle.modulate.a = clampf(reste_souffle, 0.0, 1.0)
	chiffres.visible = bool(jeu.options.mesures)
	temps_chiffres -= delta
	if chiffres.visible and temps_chiffres <= 0.0:
		temps_chiffres = 0.5
		var c: Dictionary = jeu.mesures()
		chiffres.text = "Version d'essai : %d images par seconde\nLes pires : %d. Finesse %d %%\nMémoire : %d Mo, dont image %d Mo\n%s\n%d mille triangles, %d appels, %s" % [c.images, c.pires, c.echelle * 100, c.memoire + c.video, c.video, ("Encore libre : %d Mo" % c.libre) if c.libre > 0 else "", c.triangles / 1000, c.appels, c.moteur]
	chiffres.position = Vector2(20, t.y - chiffres.size.y - 14)
	queue_redraw()

func _draw() -> void:
	if jeu.etat.is_empty() or voile.visible: return
	var police := get_theme_default_font()
	var t := size
	# La boussole.
	var l := minf(t.x * 0.34, 420.0)
	var y := 34.0
	var milieu := t.x / 2.0
	draw_rect(Rect2(milieu - l / 2, y - 18, l, 30), Color(0.1, 0.1, 0.08, 0.35))
	var cap := -rad_to_deg(jeu.tour)
	for k in [["N", 0], ["NE", 45], ["E", 90], ["SE", 135], ["S", 180], ["SO", 225], ["O", 270], ["NO", 315]]:
		var d := wrapf(k[1] - cap, -180.0, 180.0)
		if absf(d) < 52.0:
			draw_string(police, Vector2(milieu + d / 52.0 * l / 2 - 20, y + 4), k[0], HORIZONTAL_ALIGNMENT_CENTER, 40, 17 if k[0].length() == 1 else 13, Color(1, 0.97, 0.88, 1.0 - absf(d) / 70.0))
	# Les lieux connus : leur nom, là où ils sont.
	var noms: Array[Rect2] = []
	var vus: Array = jeu.etat.lieux.filter(func(q): return q.connu)
	vus.sort_custom(func(a, b): return Vector2(a.x - jeu.pos.x, a.z - jeu.pos.z).length_squared() < Vector2(b.x - jeu.pos.x, b.z - jeu.pos.z).length_squared())
	for q in vus:
		var p := Vector3(q.x, float(q.y) + 16.0, q.z)
		var d: float = Vector2(q.x - jeu.pos.x, q.z - jeu.pos.z).length()
		var d2 := wrapf(rad_to_deg(atan2(q.x - jeu.pos.x, -(q.z - jeu.pos.z))) - cap, -180.0, 180.0)
		var c := Color(1.0, 0.80, 0.35) if q.quete else Color(1, 0.97, 0.88)
		if absf(d2) < 52.0: draw_circle(Vector2(milieu + d2 / 52.0 * l / 2, y + 15), 4.0 if q.quete else 3.0, c)
		if d < 90.0 or jeu.camera.is_position_behind(p): continue
		var e: Vector2 = jeu.camera.unproject_position(p) / get_window().content_scale_factor
		if not Rect2(Vector2.ZERO, t).has_point(e): continue
		var h: float = d / float(jeu.etat.metres_par_heure)
		var s := "%s  %s" % [q.nom, "%d min" % int(h * 60) if h < 1.0 else "%d h" % roundi(h)]
		var large := police.get_string_size(s, HORIZONTAL_ALIGNMENT_LEFT, -1, 15).x
		var r := Rect2(e.x - large / 2 - 4, e.y - 18, large + 8, 24)
		if noms.any(func(o): return o.intersects(r)): continue
		noms.append(r)
		c.a = clampf(1.15 - d / 5200.0, 0.35, 0.95)
		draw_string_outline(police, r.position + Vector2(4, 17), s, HORIZONTAL_ALIGNMENT_LEFT, -1, 15, 5, Color(0, 0, 0, 0.55 * c.a))
		draw_string(police, r.position + Vector2(4, 17), s, HORIZONTAL_ALIGNMENT_LEFT, -1, 15, c)
		draw_line(e + Vector2(0, 8), e + Vector2(0, 16), Color(c, 0.6), 1.5)
	# La manette, là où le doigt s'est posé.
	if doigts.values().has("marche"):
		draw_arc(centre, 62.0, 0, TAU, 40, Color(1, 1, 1, 0.45), 2.0, true)
		draw_circle(centre + manette * 62.0, 24.0, Color(1, 1, 1, 0.38))

# Au doigt : à gauche on marche, à droite on regarde. À la souris : un clic la donne au regard.
func _unhandled_input(e: InputEvent) -> void:
	if menu.visible: return
	if e is InputEventScreenTouch:
		if e.pressed:
			if e.position.x < size.x * 0.45 and not doigts.values().has("marche"):
				doigts[e.index] = "marche"
				centre = e.position
				manette = Vector2.ZERO
			else: doigts[e.index] = "regard"
		else:
			if doigts.get(e.index) == "marche": manette = Vector2.ZERO
			doigts.erase(e.index)
	elif e is InputEventScreenDrag:
		if doigts.get(e.index) == "marche": manette = ((e.position - centre) / 62.0).limit_length(1.0)
		elif doigts.get(e.index) == "regard": jeu.tourner(e.relative * 1.35)
	elif e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT and e.device != InputEvent.DEVICE_ID_EMULATION:
		# (Un ordinateur à écran tactile a aussi une souris : seul un vrai clic la capture.)
		if not jeu.suspendu: Input.mouse_mode = Input.MOUSE_MODE_CAPTURED
