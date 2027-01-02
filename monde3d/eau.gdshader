shader_type spatial;
render_mode cull_disabled, specular_disabled, ambient_light_disabled;
// L'eau est peinte, sans transparence : le fond se devine à sa couleur.
uniform sampler2D touches : filter_linear_mipmap, repeat_enable;
uniform vec3 ciel_haut = vec3(0.3, 0.5, 0.8);
uniform vec3 ciel_bas = vec3(0.7, 0.8, 0.9);
uniform vec3 soleil = vec3(0.0, 1.0, 0.0);
uniform vec3 soleil_couleur = vec3(1.0);
uniform vec3 clarte = vec3(1.0);
uniform float gel = 0.0;
uniform float vent = 0.3;
varying vec3 monde;
varying float fond;
varying float pente;

vec3 en_lineaire(vec3 c) {
	return pow(max(c, vec3(0.0)), vec3(2.2));
}

void vertex() {
	monde = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	fond = UV.x;
	pente = UV.y;
}

void fragment() {
	if (fond < -0.45) {
		discard;
	}
	float t = TIME * (0.03 + 0.05 * vent);
	float loin = clamp(length(CAMERA_POSITION_WORLD - monde) / 900.0, 0.0, 1.0);
	vec2 p = monde.xz;
	float v1 = texture(touches, p * vec2(0.035, 0.055) + vec2(t, t * 0.6)).r;
	float v2 = texture(touches, p * vec2(0.085, 0.06) - vec2(t * 0.8, -t)).g;
	vec2 onde = (vec2(v1, v2) - 0.5) * (0.30 + 0.35 * vent) * (1.0 - 0.85 * loin);
	vec3 n = normalize(vec3(onde.x, 1.0, onde.y));
	vec3 oeil = normalize(CAMERA_POSITION_WORLD - monde);
	float rase = pow(1.0 - clamp(dot(n, oeil), 0.0, 1.0), 3.0);
	vec3 r = reflect(-oeil, n);
	vec3 reflet = mix(ciel_bas, ciel_haut, pow(clamp(r.y, 0.0, 1.0), 0.5));
	float f = clamp(fond, 0.0, 30.0);
	vec3 clair = vec3(0.36, 0.55, 0.50), sombre = vec3(0.07, 0.20, 0.29);
	vec3 corps = mix(vec3(0.46, 0.50, 0.38), clair, smoothstep(0.0, 1.2, f));
	corps = mix(corps, sombre, smoothstep(0.8, 9.0, f));
	corps *= 0.86 + 0.28 * v2;
	vec3 c = mix(en_lineaire(corps) * clarte, reflet, clamp(0.10 + 0.85 * rase, 0.0, 0.92));
	// Le bord, les rapides, et le soleil qui danse.
	float ecume = smoothstep(0.50, 0.0, f + (v1 - 0.5) * 0.7) * 0.5 + smoothstep(0.10, 0.45, pente) * smoothstep(0.45, 0.6, v1 * 0.5 + v2 * 0.5);
	c = mix(c, vec3(0.85, 0.9, 0.92) * clarte, clamp(ecume, 0.0, 0.75) * (1.0 - loin));
	float eclat = pow(max(dot(r, soleil), 0.0), 140.0);
	c += soleil_couleur * smoothstep(0.25, 0.7, eclat * (0.35 + 1.1 * texture(touches, p * vec2(0.9, 0.35) + vec2(t * 3.0, 0.0)).g)) * 0.6;
	c = mix(c, vec3(0.70, 0.78, 0.84) * clarte * (0.85 + 0.3 * v1), gel);
	ALBEDO = vec3(0.0);
#if CURRENT_RENDERER == RENDERER_COMPATIBILITY
	EMISSION = pow(max(c, vec3(0.0)), vec3(1.0 / 2.2));
#else
	EMISSION = c;
#endif
	ROUGHNESS = 1.0;
}
