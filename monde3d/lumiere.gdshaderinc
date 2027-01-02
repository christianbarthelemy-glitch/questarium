// Une lumière de peintre : l'ombre garde de la couleur, et le passage de l'une à l'autre est franc.
void light() {
	float n = dot(NORMAL, LIGHT);
	float l = smoothstep(-0.30, 0.75, n);
	l = mix(l, 0.18 + 0.82 * smoothstep(0.40, 0.56, l), 0.45);
	DIFFUSE_LIGHT += l * ATTENUATION * LIGHT_COLOR / PI;
}

vec3 en_lineaire(vec3 c) {
	// Des pigments, pas des néons : chaque couleur garde un peu de gris.
	c = mix(c, vec3(dot(c, vec3(0.35, 0.50, 0.15))), 0.20);
	// Le rendu de secours (OpenGL) attend des couleurs d'écran et les convertit lui-même.
#if CURRENT_RENDERER == RENDERER_COMPATIBILITY
	return max(c, vec3(0.0));
#else
	return pow(max(c, vec3(0.0)), vec3(2.2));
#endif
}
