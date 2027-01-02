shader_type spatial;
render_mode unshaded, cull_disabled, shadows_disabled, depth_draw_never;
// Pluie et neige : des traits qui tournent en boucle dans une boîte autour des yeux.
uniform vec3 oeil = vec3(0.0);
uniform float chute = 16.0;
uniform float vent = 0.3;
uniform float neige = 0.0;
uniform vec4 teinte : source_color = vec4(0.75, 0.82, 0.90, 0.35);
const vec3 BOITE = vec3(26.0, 16.0, 26.0);

void vertex() {
	vec3 o = MODEL_MATRIX[3].xyz;
	vec3 v = vec3(vent * 5.0, -chute, vent * 2.0);
	vec3 p = o + v * TIME + neige * vec3(sin(TIME * 0.8 + o.y * 3.0), 0.0, cos(TIME * 0.7 + o.x * 3.0)) * 0.7;
	p = oeil + mod(p - oeil + BOITE * 0.5, BOITE) - BOITE * 0.5;
	vec3 face = normalize(oeil - p);
	vec3 axe = mix(normalize(v), vec3(0.0, 1.0, 0.0), neige);
	vec3 cote = normalize(cross(axe, face));
	vec2 t = mix(vec2(0.012, 0.55), vec2(0.045, 0.045), neige);
	vec3 m = p + cote * VERTEX.x * t.x + (neige > 0.5 ? cross(face, cote) : axe) * VERTEX.y * t.y;
	POSITION = PROJECTION_MATRIX * (VIEW_MATRIX * vec4(m, 1.0));
}

void fragment() {
	float d = mix(1.0, smoothstep(0.5, 0.25, length(UV - 0.5)), neige);
	ALBEDO = teinte.rgb;
	ALPHA = teinte.a * d;
}
