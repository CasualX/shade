#version unified 330 core, 300 es

#ifdef GLSL_ES
precision highp float;
#endif

VARYING vec2 v_uv;

#ifdef VERTEX_SHADER
void main() {
	v_uv = vec2(gl_VertexID & 1, gl_VertexID >> 1);
	gl_Position = vec4(v_uv * 2.0 - 1.0, 0.0, 1.0);
#ifdef POST_PROCESS_FLIP_Y
	v_uv.y = 1.0 - v_uv.y;
#endif
}
#endif

#ifdef FRAGMENT_SHADER
out vec4 o_fragColor;

uniform sampler2D u_scene;
uniform sampler2D u_delays;
uniform float u_time;

void main() {
	float delay = texture(u_delays, vec2(v_uv.x, 0.5)).r;
	float offset = max(u_time - delay, 0.0);

	vec2 uv = v_uv;
	uv.y -= offset;

	if (uv.y < 0.0) {
		discard;
	}

	o_fragColor = texture(u_scene, uv);
}
#endif
