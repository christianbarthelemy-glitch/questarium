shader_type spatial;
render_mode cull_disabled, specular_disabled, shadows_disabled;
uniform float vent = 0.3;
uniform float portee = 42.0;
uniform vec3 heros = vec3(0.0);
varying float pied;

#include "lumiere.gdshaderinc"

void vertex() {
	vec3 m = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	vec3 o = MODEL_MATRIX[3].xyz;
	// Au loin, l'herbe rentre dans le sol au lieu de disparaître d'un coup.
	float d = distance(o.xz, heros.xz);
	float reste = 1.0 - smoothstep(portee * 0.62, portee, d);
	float s = sin(TIME * (1.4 + 1.6 * vent) + o.x * 0.35 + o.z * 0.22);
	// Le héros écarte les herbes en passant.
	vec2 ecart = (o.xz - heros.xz) / max(d, 0.2) * smoothstep(1.1, 0.2, d) * 0.35;
	m.xz += (vec2(s, s * 0.6) * (0.05 + 0.16 * vent) + ecart) * UV2.x;
	m.y = mix(o.y - 0.15, m.y, reste);
	pied = UV.y;
	NORMAL = normalize((inverse(MODEL_MATRIX) * vec4(0.0, 1.0, 0.0, 0.0)).xyz);
	VERTEX = (inverse(MODEL_MATRIX) * vec4(m, 1.0)).xyz;
}

void fragment() {
	vec3 c = UV.x > 4.5 ? vec3(0.40, 0.52, 0.22) : COLOR.rgb;
	ALBEDO = en_lineaire(mix(c * mix(0.74, 1.16, pied), vec3(0.93, 0.95, 0.99), COLOR.a * pied));
	if (!FRONT_FACING) {
		NORMAL = -NORMAL;
	}
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
