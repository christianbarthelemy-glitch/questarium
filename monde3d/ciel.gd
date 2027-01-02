extends Node3D
# Le soleil, la lune, le temps qu'il fait et la brume.

const TEMPS := {
	"ciel clair": {"nuages": 0.22, "brume": 1.0}, "ciel étoilé": {"nuages": 0.15, "brume": 1.0}, "nuages bas": {"nuages": 0.85, "brume": 1.9},
	"pluie fine": {"nuages": 0.92, "brume": 3.2, "pluie": 0.35}, "averses": {"nuages": 0.72, "brume": 2.2, "pluie": 0.65}, "pluie battante": {"nuages": 1.0, "brume": 5.0, "pluie": 1.0, "vent": 0.7},
	"orage": {"nuages": 1.0, "brume": 4.0, "pluie": 1.0, "vent": 1.0, "orage": 1.0}, "neige": {"nuages": 0.95, "brume": 5.0, "neige": 0.6}, "tempête de neige": {"nuages": 1.0, "brume": 26.0, "neige": 1.0, "vent": 1.0},
	"brouillard": {"nuages": 0.75, "brume": 52.0, "vent": 0.05}, "vent de sable": {"nuages": 0.55, "brume": 34.0, "sable": 1.0, "vent": 1.0},
	"chaleur écrasante": {"nuages": 0.08, "brume": 1.7}, "froid mordant": {"nuages": 0.18, "brume": 1.1}, "vent froid": {"nuages": 0.5, "brume": 1.2, "vent": 0.9},
}
var soleil := DirectionalLight3D.new()
var monde := WorldEnvironment.new()
var env := Environment.new()
var matiere := ShaderMaterial.new()
var gouttes := MultiMeshInstance3D.new()
var matiere_gouttes := ShaderMaterial.new()
var ici := {"nuages": 0.3, "brume": 1.0, "pluie": 0.0, "neige": 0.0, "vent": 0.3, "sable": 0.0, "orage": 0.0}
var vers := ici.duplicate()
var premier := true
var glisse := 0.0
var mouille := 0.0
var eclair := 0.0
var nuit := 0.0
# Pour l'eau et l'herbe.
var haut := Color.WHITE
var bas := Color.WHITE
var clarte := Color.WHITE
var direction := Vector3.UP
var couleur_soleil := Color.WHITE
# Le rendu de secours (OpenGL) additionne les lumières autrement : le soleil y serait trop fort.
var secours := RenderingServer.get_current_rendering_method() == "gl_compatibility"

func preparer(touches: Texture2D) -> void:
	matiere.shader = load("res://ciel.gdshader")
	matiere.set_shader_parameter("touches", touches)
	var s := Sky.new()
	s.sky_material = matiere
	s.radiance_size = Sky.RADIANCE_SIZE_32
	s.process_mode = Sky.PROCESS_MODE_INCREMENTAL
	env.sky = s
	env.background_mode = Environment.BG_SKY
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.reflected_light_source = Environment.REFLECTION_SOURCE_DISABLED
	env.tonemap_mode = Environment.TONE_MAPPER_LINEAR
	env.fog_enabled = true
	env.fog_sky_affect = 0.0
	env.fog_sun_scatter = 0.12
	env.adjustment_enabled = true
	env.tonemap_exposure = 0.95
	env.adjustment_saturation = 1.05
	env.adjustment_contrast = 1.06
	monde.environment = env
	add_child(monde)
	soleil.directional_shadow_mode = DirectionalLight3D.SHADOW_PARALLEL_2_SPLITS
	soleil.directional_shadow_max_distance = 110.0
	soleil.shadow_bias = 0.06
	soleil.shadow_normal_bias = 1.6
	soleil.shadow_opacity = 0.85
	add_child(soleil)
	matiere_gouttes.shader = load("res://pluie.gdshader")
	matiere_gouttes.render_priority = 127
	var mm := MultiMesh.new()
	mm.transform_format = MultiMesh.TRANSFORM_3D
	mm.mesh = QuadMesh.new()
	mm.instance_count = 2200
	var a := RandomNumberGenerator.new()
	a.seed = 5
	for k in mm.instance_count:
		mm.set_instance_transform(k, Transform3D(Basis(), Vector3(a.randf() * 26.0, a.randf() * 16.0, a.randf() * 26.0)))
	gouttes.multimesh = mm
	gouttes.material_override = matiere_gouttes
	gouttes.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	gouttes.custom_aabb = AABB(Vector3(-1e5, -1e5, -1e5), Vector3(2e5, 2e5, 2e5))
	gouttes.visible = false
	add_child(gouttes)

# Les nuanciers comptent en lumière, pas en couleurs d'écran.
static func lineaire(c: Color) -> Vector3:
	var l := c.srgb_to_linear()
	return Vector3(l.r, l.g, l.b)

func temps(nom: String) -> void:
	var t: Dictionary = TEMPS.get(nom, {})
	for k in vers:
		vers[k] = t.get(k, {"nuages": 0.35, "brume": 1.2, "vent": 0.3}.get(k, 0.0))
	if premier:
		ici = vers.duplicate()
		mouille = clampf(ici.pluie * 1.5, 0.0, 1.0)
		premier = false

func _melange(points: Array, v: float) -> Color:
	# Des couleurs le long d'une échelle : [[valeur, couleur], …]
	for k in range(1, points.size()):
		if v <= points[k][0]:
			return points[k - 1][1].lerp(points[k][1], clampf((v - points[k - 1][0]) / (points[k][0] - points[k - 1][0]), 0.0, 1.0))
	return points[-1][1]

# `minutes` depuis minuit ; `saison` décide de la hauteur du soleil.
func avancer(minutes: float, latitude: float, saison: String, lever: float, coucher: float, oeil: Vector3, delta: float) -> void:
	for k in ici:
		ici[k] = lerpf(ici[k], vers[k], 1.0 - exp(-delta * 0.35))
	glisse = fmod(glisse + delta * (0.0006 + 0.0030 * ici.vent), 1000.0)
	mouille = move_toward(mouille, 1.0 if ici.pluie > 0.25 else 0.0, delta * (0.05 if ici.pluie > 0.25 else 0.012))
	# La course du soleil : est, puis le sud ou le nord selon l'hémisphère, puis ouest.
	var incline := deg_to_rad({"été": 23.4, "hiver": -23.4}.get(saison, 0.0))
	if latitude < 0.0: incline = -incline
	var la := deg_to_rad(clampf(latitude, -85.0, 85.0))
	var h := (minutes - 720.0) / 720.0 * PI
	direction = Vector3(-cos(incline) * sin(h), sin(la) * sin(incline) + cos(la) * cos(incline) * cos(h), -(cos(la) * sin(incline) - sin(la) * cos(incline) * cos(h))).normalized()
	var s := direction.y
	nuit = clampf((-s - 0.02) / 0.16, 0.0, 1.0)
	var gris := clampf((ici.nuages - 0.45) / 0.55, 0.0, 1.0)
	haut = _melange([[-0.22, Color(0.15, 0.21, 0.40)], [-0.06, Color(0.24, 0.27, 0.47)], [0.04, Color(0.30, 0.37, 0.56)], [0.22, Color(0.28, 0.48, 0.76)], [0.8, Color(0.24, 0.48, 0.79)]], s)
	bas = _melange([[-0.22, Color(0.29, 0.36, 0.53)], [-0.08, Color(0.44, 0.34, 0.42)], [0.0, Color(0.88, 0.58, 0.40)], [0.07, Color(0.90, 0.72, 0.53)], [0.25, Color(0.70, 0.76, 0.78)], [0.8, Color(0.72, 0.84, 0.92)]], s)
	couleur_soleil = _melange([[-0.05, Color(0.95, 0.45, 0.22)], [0.04, Color(1.0, 0.62, 0.34)], [0.18, Color(1.0, 0.78, 0.52)], [0.5, Color(1.0, 0.94, 0.80)]], s)
	var jour := clampf((s + 0.10) / 0.30, 0.0, 1.0)
	var plomb := Color(0.54, 0.57, 0.60) * lerpf(0.26, 1.0, jour)
	plomb.a = 1.0
	haut = haut.lerp(plomb * Color(0.80, 0.84, 0.90), gris * 0.88)
	bas = bas.lerp(plomb * Color(1.08, 1.06, 1.02), gris * 0.85)
	var sable := Color(0.80, 0.60, 0.36) * lerpf(0.10, 1.0, jour)
	haut = haut.lerp(sable, ici.sable * 0.8)
	bas = bas.lerp(sable, ici.sable)
	if ici.orage > 0.5 and randf() < delta * 0.09: eclair = 1.0
	eclair = maxf(0.0, eclair - delta * (5.0 if randf() > 0.2 else -6.0 * eclair))
	# Une seule lumière : le soleil, puis la lune quand il a disparu.
	var lune := -direction
	lune = Vector3(lune.x, absf(lune.y) * 0.8 + 0.25, lune.z + 0.35).normalized()
	var de_jour := s > -0.05
	var d := direction if de_jour else lune
	if d.y < 0.03: d = Vector3(d.x, 0.03, d.z).normalized()
	soleil.look_at_from_position(Vector3.ZERO, -d, Vector3.RIGHT if absf(d.y) > 0.99 else Vector3.UP)
	if de_jour:
		soleil.light_color = couleur_soleil
		soleil.light_energy = (1.15 if secours else 1.9) * clampf((s + 0.05) / 0.16, 0.0, 1.0) * (1.0 - 0.80 * gris) + 2.0 * eclair
	else:
		soleil.light_color = Color(0.50, 0.62, 0.95)
		soleil.light_energy = 1.1 * clampf((-s - 0.05) / 0.10, 0.0, 1.0) * (1.0 - 0.75 * gris) + 2.0 * eclair
	var diffus := haut.lerp(bas, 0.55).lerp(Color(0.75, 0.78, 0.82) * lerpf(0.42, 1.0, jour), 0.5)
	env.ambient_light_color = Color(diffus.r, diffus.g, diffus.b)
	env.ambient_light_energy = lerpf(3.0, 1.75 + 0.5 * gris, jour)
	clarte = Color(diffus * 0.8 + soleil.light_color * soleil.light_energy * 0.30)
	env.fog_light_color = bas
	env.fog_light_energy = 1.0
	# Le matin et le soir, la brume monte.
	var rosee := clampf(1.0 - absf(s - 0.06) / 0.16, 0.0, 1.0)
	env.fog_density = 0.00021 * ici.brume * (1.0 + 0.9 * rosee)
	for d2 in [["zenith", haut], ["horizon", bas], ["soleil_couleur", couleur_soleil]]:
		matiere.set_shader_parameter(d2[0], lineaire(d2[1]))
	var clair := Color(0.96, 0.95, 0.93).lerp(couleur_soleil, 0.45 * (1.0 - clampf(s * 2.5, 0.0, 1.0))) * lerpf(0.30, 1.0, jour) * lerpf(1.0, 0.72, gris)
	var sombre := haut.lerp(bas, 0.5).lerp(plomb * 0.75, 0.55)
	matiere.set_shader_parameter("nuage_clair", lineaire(clair))
	matiere.set_shader_parameter("nuage_sombre", lineaire(sombre))
	matiere.set_shader_parameter("soleil", direction)
	matiere.set_shader_parameter("lune", lune)
	matiere.set_shader_parameter("couverture", ici.nuages)
	matiere.set_shader_parameter("nuit", nuit * (1.0 - 0.9 * gris))
	matiere.set_shader_parameter("glisse", glisse)
	matiere.set_shader_parameter("eclair", eclair * 0.5)
	var neige: bool = ici.neige > 0.05
	var combien: float = maxf(ici.pluie, ici.neige)
	gouttes.visible = combien > 0.05
	if gouttes.visible:
		gouttes.multimesh.visible_instance_count = int(2200 * combien)
		matiere_gouttes.set_shader_parameter("oeil", oeil)
		matiere_gouttes.set_shader_parameter("neige", 1.0 if neige else 0.0)
		matiere_gouttes.set_shader_parameter("chute", 1.6 + 1.5 * ici.vent if neige else 17.0)
		matiere_gouttes.set_shader_parameter("vent", ici.vent)
		var t := Color(0.95, 0.97, 1.0, 0.9) if neige else Color(0.72, 0.80, 0.88, 0.30)
		var l := lerpf(0.25, 1.0, jour)
		matiere_gouttes.set_shader_parameter("teinte", Color(t.r * l, t.g * l, t.b * l, t.a))
