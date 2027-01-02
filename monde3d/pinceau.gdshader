shader_type spatial;
render_mode unshaded, depth_test_disabled, depth_draw_never, shadows_disabled, fog_disabled, cull_disabled;
// Le tableau entier repasse sous le pinceau : chaque point prend la couleur de la touche la plus
// unie qui l'entoure (filtre de Kuwahara), ce qui efface le détail photographique et garde les bords.
uniform sampler2D ecran : hint_screen_texture, filter_nearest, repeat_disable;
uniform float taille = 1.0;

void vertex() {
	POSITION = vec4(VERTEX.xy, 1.0, 1.0);
}

void fragment() {
	vec2 p = taille / VIEWPORT_SIZE;
	vec3 mieux = vec3(0.0);
	float ecart = 1e9;
	for (int q = 0; q < 4; q++) {
		vec2 s = vec2((q & 1) == 0 ? -1.0 : 1.0, (q & 2) == 0 ? -1.0 : 1.0);
		vec3 m = vec3(0.0), v = vec3(0.0);
		for (int i = 0; i < 3; i++) {
			for (int j = 0; j < 3; j++) {
				vec3 c = textureLod(ecran, SCREEN_UV + s * vec2(float(i), float(j)) * p, 0.0).rgb;
				m += c;
				v += c * c;
			}
		}
		m /= 9.0;
		v = abs(v / 9.0 - m * m);
		float e = v.r + v.g + v.b;
		if (e < ecart) {
			ecart = e;
			mieux = m;
		}
	}
	ALBEDO = mieux;
}
