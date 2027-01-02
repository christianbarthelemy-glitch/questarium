shader_type sky;
render_mode use_half_res_pass;
uniform vec3 zenith = vec3(0.16, 0.36, 0.66);
uniform vec3 horizon = vec3(0.66, 0.78, 0.86);
uniform vec3 soleil = vec3(0.0, 1.0, 0.0);
uniform vec3 soleil_couleur = vec3(1.0, 0.95, 0.85);
uniform vec3 nuage_clair = vec3(1.0);
uniform vec3 nuage_sombre = vec3(0.55, 0.60, 0.68);
uniform vec3 lune = vec3(0.0, -1.0, 0.0);
uniform float couverture = 0.3;
uniform float nuit = 0.0;
uniform float glisse = 0.0;
uniform float eclair = 0.0;
uniform sampler2D touches : filter_linear_mipmap, repeat_enable;

float hasard(vec3 p) {
	p = fract(p * vec3(0.1031, 0.1030, 0.0973));
	p += dot(p, p.yxz + 33.33);
	return fract((p.x + p.y) * p.z);
}

float masse(vec2 uv) {
	float n = texture(touches, uv).r * 0.58 + texture(touches, uv * 2.7 + 0.31).r * 0.27 + texture(touches, uv * 7.1 + 0.7).g * 0.15;
	return n;
}

void sky() {
	vec3 d = normalize(EYEDIR);
	float h = max(d.y, 0.0);
	vec3 c = mix(horizon, zenith, pow(h, 0.50));
	float vers = max(dot(d, soleil), 0.0);
	// La lumière s'étale autour du soleil, par larges touches.
	float flou = texture(touches, d.xz * 0.9 + d.y).g - 0.5;
	c += soleil_couleur * (pow(vers, 6.0) * 0.16 + pow(vers, 60.0) * 0.30) * (1.0 - 0.75 * couverture) * (1.0 + 0.6 * flou);
	if (d.y > -0.02) {
		vec3 g = floor(d * 190.0);
		float e = step(0.9972, hasard(g)) * smoothstep(0.55, 0.1, length(fract(d * 190.0) - 0.5));
		c += vec3(0.85, 0.9, 1.0) * e * nuit * smoothstep(0.02, 0.25, h) * 1.3;
		float pleine = smoothstep(0.99955, 0.99975, dot(d, lune));
		c = mix(c, vec3(0.92, 0.93, 0.86) * (0.8 + 0.4 * texture(touches, d.xy * 9.0).r), pleine * clamp(nuit + 0.15, 0.0, 1.0));
		c += soleil_couleur * smoothstep(0.99935, 0.99965, vers) * 2.5 * (1.0 - nuit);
		// Des nuages à la brosse : une face au soleil, un ventre dans l'ombre.
		vec2 uv = d.xz / (d.y + 0.16) * 0.115 + vec2(glisse, glisse * 0.4);
		float seuil = mix(0.70, 0.28, couverture);
		float n = masse(uv);
		float corps = smoothstep(seuil, seuil + 0.10, n);
		float vers_lumiere = masse(uv + normalize(soleil.xz + 0.001) * 0.022);
		float eclaire = smoothstep(-0.07, 0.09, n - vers_lumiere);
		eclaire = mix(eclaire, step(0.5, eclaire), 0.35);
		vec3 nuage = mix(nuage_sombre, nuage_clair, eclaire);
		nuage += soleil_couleur * pow(vers, 12.0) * 0.35 * (1.0 - corps * 0.6);
		float bord = smoothstep(0.0, 0.16, d.y);
		c = mix(c, mix(horizon, nuage, bord), corps * (0.55 + 0.45 * couverture) * mix(0.35, 1.0, bord));
	}
	c += vec3(0.7, 0.75, 1.0) * eclair;
#if CURRENT_RENDERER == RENDERER_COMPATIBILITY
	COLOR = pow(max(c, vec3(0.0)), vec3(1.0 / 2.2));
#else
	COLOR = c;
#endif
}
