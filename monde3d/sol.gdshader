shader_type spatial;
render_mode specular_disabled;
// Le sol : la couleur vient du pays ; le pinceau la casse en touches.
uniform sampler2D touches : filter_linear_mipmap, repeat_enable;
uniform float mouille = 0.0;
varying vec3 monde;
varying vec3 droite;

#include "lumiere.gdshaderinc"

void vertex() {
	monde = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	droite = NORMAL;
}

void fragment() {
	// Sur une paroi, les touches suivent la pente au lieu de s'étirer.
	float raide = smoothstep(0.55, 0.85, 1.0 - droite.y);
	vec2 plat = monde.xz;
	vec2 mur = vec2(monde.x + monde.z, monde.y * 1.6);
	float pres = 1.0 - smoothstep(6.0, 30.0, length(CAMERA_POSITION_WORLD - monde));
	vec3 brin = texture(touches, plat * 0.9).rgb;
	vec3 a = mix(texture(touches, plat * 0.021).rgb, texture(touches, mur * 0.03).rgb, raide);
	vec3 b = mix(texture(touches, plat.yx * vec2(0.17, 0.23)).rgb, texture(touches, mur * vec2(0.11, 0.05)).rgb, raide);
	vec3 c = texture(touches, plat * 0.0043).rgb;
	float ton = 1.0 + 0.34 * (a.g - 0.5) + 0.30 * (b.r - 0.5) + 0.22 * (c.r - 0.5) + pres * 0.30 * (brin.g - 0.5);
	vec3 t = COLOR.rgb * ton;
	// Une touche plus chaude, une plus froide : le vert n'est jamais seul.
	t += (b.g - 0.5) * vec3(0.060, 0.022, -0.045) * COLOR.a;
	t = mix(t, t * vec3(0.72, 0.74, 0.80), mouille * 0.55);
	ALBEDO = en_lineaire(t);
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
