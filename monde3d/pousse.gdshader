shader_type spatial;
render_mode cull_disabled, specular_disabled;
// Arbres, rochers, maisons. UV.x : ce que c'est (0 la couleur de l'objet, 1 bois, 2 mur, 3 pierre,
// 4 ombre, 5 tige, 6 flamme) ; UV.y : clarté, du pied à la cime ; UV2.x : ce que le vent déplace.
uniform sampler2D touches : filter_linear_mipmap, repeat_enable;
uniform float vent = 0.3;
uniform float mouille = 0.0;
uniform float nuit = 0.0;
varying vec3 monde;
varying flat float sorte;
varying vec3 haut;

#include "lumiere.gdshaderinc"

void vertex() {
	vec3 o = MODEL_MATRIX[3].xyz;
	vec3 m = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	float phase = o.x * 0.13 + o.z * 0.17;
	float force = UV2.x * (0.04 + 0.30 * vent);
	float s = sin(TIME * (0.9 + 1.2 * vent) + phase) + 0.45 * sin(TIME * (2.3 + 2.0 * vent) + phase * 2.3 + m.y);
	m.x += s * force;
	m.z += s * force * 0.5;
	monde = m;
	sorte = UV.x;
	haut = normalize((MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz);
	VERTEX = (inverse(MODEL_MATRIX) * vec4(m, 1.0)).xyz;
}

void fragment() {
	vec3 c = COLOR.rgb;
	int k = int(sorte + 0.5);
	if (k == 1) c = vec3(0.36, 0.27, 0.20);
	else if (k == 2) c = vec3(0.86, 0.79, 0.66);
	else if (k == 3) c = vec3(0.56, 0.53, 0.49);
	else if (k == 4) c = mix(vec3(0.20, 0.17, 0.16), vec3(1.0, 0.75, 0.35), nuit);
	else if (k == 5) c = vec3(0.36, 0.48, 0.20);
	else if (k == 6) c = vec3(1.0, 0.62, 0.20);
	vec2 uv = vec2(monde.x + monde.z * 0.7, monde.y * 1.3 + monde.z * 0.3);
	float a = texture(touches, uv * 0.16).g, b = texture(touches, uv * 0.55).r;
	c *= (0.58 + 0.50 * UV.y) * (1.0 + (k == 0 ? 0.42 : 0.24) * (a - 0.5) + 0.22 * (b - 0.5));
	c += (a - 0.5) * vec3(0.05, 0.02, -0.04);
	float neige = COLOR.a * smoothstep(0.15, 0.55, haut.y + 0.5 * (a - 0.5));
	c = mix(c, vec3(0.93, 0.95, 0.99), neige);
	c *= mix(vec3(1.0), vec3(0.78, 0.80, 0.85), mouille * 0.5);
	ALBEDO = en_lineaire(c);
	if (!FRONT_FACING && k != 2 && k != 3) {
		NORMAL = -NORMAL;
	}
	EMISSION = k == 6 ? en_lineaire(c) * 2.2 : k == 4 ? en_lineaire(c) * nuit * 1.2 : vec3(0.0);
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
