#version unified 300 es
precision highp float;

VARYING vec2 v_uv;

#ifdef VERTEX_SHADER
in vec2 a_pos;
in vec2 a_uv;

void main() {
	v_uv = a_uv;
	gl_Position = vec4(a_pos, 0.0, 1.0);
}
#endif

#ifdef FRAGMENT_SHADER
uniform sampler2D u_texture;
out vec4 o_fragColor;

void main() {
	// Standard WebGL and Android surfaces expect display-encoded RGB.
	vec3 c = texture(u_texture, v_uv).rgb;
	c = clamp(c, 0.0, 1.0);
	c = mix(1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, 12.92 * c, lessThanEqual(c, vec3(0.0031308)));
	o_fragColor = vec4(c, 1.0);
}
#endif
