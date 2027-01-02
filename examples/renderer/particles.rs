use cvmath::*;

const N: i32 = 64;

fn particle_bounds(center: Vec3f) -> Bounds3f {
	let half_size = Vec3f(64.0, 64.0, 32.0);
	Bounds3f(center - half_size, center + half_size)
}

const DRAW_COMMON: &str = r#"
VARYING vec2 v_uv;

#ifdef VERTEX_SHADER
in vec2 a_pos;
in vec2 a_uv;
uniform sampler2D u_positions;
uniform mat4 u_viewProjMatrix;
uniform mat4x3 u_viewMatrix;

ivec2 particleIndex() {
	int width = textureSize(u_positions, 0).x;
	return ivec2(gl_InstanceID % width, gl_InstanceID / width);
}

vec4 billboard(float size) {
	vec3 position = texelFetch(u_positions, particleIndex(), 0).rgb;
	vec3 offset = transpose(mat3(u_viewMatrix)) * vec3(a_pos * size, 0.0);
	return u_viewProjMatrix * vec4(position + offset, 1.0);
}
#endif

#ifdef FRAGMENT_SHADER
out vec4 frag_color;
#endif
"#;

const UPDATE_COMMON: &str = r#"
#ifdef VERTEX_SHADER
void main() {
	vec2 uv = vec2(gl_VertexID & 1, gl_VertexID >> 1);
	gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0);
}
#endif

#ifdef FRAGMENT_SHADER
out vec3 out_position;
uniform sampler2D u_positions;
uniform float u_deltaTime;
uniform vec3 u_boundsMins;
uniform vec3 u_boundsMaxs;

vec3 particleVelocity(ivec2 particle, vec3 position);

void main() {
	ivec2 particle = ivec2(gl_FragCoord.xy);
	vec3 position = texelFetch(u_positions, particle, 0).rgb;
	position += particleVelocity(particle, position) * u_deltaTime;

	// Moving the bounds only offsets particles that crossed an edge.
	vec3 size = u_boundsMaxs - u_boundsMins;
	out_position = position - size * floor((position - u_boundsMins) / size);
}
#endif
"#;

const RAIN_VELOCITY: &str = r#"
vec3 rainVelocity(ivec2 particle) {
	float speed = 0.8 + 0.4 * fract(dot(vec2(particle), vec2(0.75488, 0.56984)));
	return vec3(9.0, 3.0, -65.0 * speed);
}
"#;

const RAIN_UPDATE: &str = r#"
#version unified 330 core
#include "update.glsl"

#ifdef FRAGMENT_SHADER
#include "rain_velocity.glsl"

vec3 particleVelocity(ivec2 particle, vec3 position) {
	return rainVelocity(particle);
}
#endif
"#;

const RAIN_DRAW: &str = r#"
#version unified 330 core
#include "draw.glsl"

VARYING vec4 v_lightClip;

#ifdef VERTEX_SHADER
#include "rain_velocity.glsl"
uniform vec3 u_cameraPosition;
uniform mat4 u_lightViewProjMatrix;

void main() {
	ivec2 particle = particleIndex();
	vec3 position = texelFetch(u_positions, particle, 0).rgb;
	vec3 velocity = rainVelocity(particle);
	vec3 side = normalize(cross(velocity, u_cameraPosition - position));
	vec3 world_pos = position + side * a_pos.x * 0.16 - velocity * a_uv.y * 0.035;
	gl_Position = u_viewProjMatrix * vec4(world_pos, 1.0);
	v_lightClip = u_lightViewProjMatrix * vec4(world_pos, 1.0);
	v_uv = a_uv;
}
#endif

#ifdef FRAGMENT_SHADER
uniform sampler2DShadow u_shadowMap;

void main() {
	float streak = 1.0 - smoothstep(0.0, 0.5, abs(v_uv.x - 0.5));
	streak *= (1.0 - v_uv.y) * smoothstep(0.0, 0.08, v_uv.y);
	// Fade close drops before they fill the view.
	streak *= smoothstep(2.0, 12.0, 1.0 / gl_FragCoord.w);
	// Use the light's shadow as shelter only where the map covers the rain.
	if (all(lessThanEqual(abs(v_lightClip.xyz), vec3(v_lightClip.w)))) {
		vec3 shadowUvZ = v_lightClip.xyz / v_lightClip.w * 0.5 + 0.5;
		streak *= texture(u_shadowMap, shadowUvZ - vec3(0.0, 0.0, 0.001));
	}
	frag_color = vec4(0.27, 0.42, 0.60, 1.0) * streak;
}
#endif
"#;

const SNOW_UPDATE: &str = r#"
#version unified 330 core
#include "update.glsl"

#ifdef FRAGMENT_SHADER
uniform float u_time;

vec3 particleVelocity(ivec2 particle, vec3 position) {
	vec3 wind = vec3(
		sin(u_time * 0.9 + position.y * 0.05),
		cos(u_time * 0.9 + position.x * 0.05),
		sin(u_time * 0.9 + (position.x + position.y) * 0.05)
	);
	return vec3(-4.0, 2.5, -10.0) + wind * 10.0;
}
#endif
"#;

const SNOW_DRAW: &str = r#"
#version unified 330 core
#include "draw.glsl"

#ifdef VERTEX_SHADER
void main() {
	gl_Position = billboard(1.0);
	v_uv = a_uv;
}
#endif

#ifdef FRAGMENT_SHADER
uniform sampler2D u_texture;

void main() {
	frag_color = texture(u_texture, v_uv) * 0.5;
	if (frag_color.a < 0.1) {
		discard;
	}
}
#endif
"#;

const DUST_UPDATE: &str = r#"
#version unified 330 core
#include "update.glsl"

#ifdef FRAGMENT_SHADER
uniform float u_time;

vec3 randomDrift(ivec2 particle, float stepIndex) {
	float seed = dot(vec2(particle), vec2(127.1, 311.7)) + stepIndex * 74.7;
	return fract(sin(seed + vec3(0.0, 17.1, 41.3)) * 43758.5453) * 2.0 - 1.0;
}

vec3 particleVelocity(ivec2 particle, vec3 position) {
	// Stagger direction changes and ease into the next drift over two seconds.
	float phase = fract(dot(vec2(particle), vec2(0.75488, 0.56984)));
	float t = u_time * 0.5 + phase;
	vec3 a = randomDrift(particle, floor(t));
	vec3 b = randomDrift(particle, floor(t) + 1.0);
	return mix(a, b, smoothstep(0.0, 1.0, fract(t))) * vec3(1.0, 1.0, 0.6);
}
#endif
"#;

const DUST_DRAW: &str = r#"
#version unified 330 core
#include "draw.glsl"

#ifdef VERTEX_SHADER
void main() {
	float size = mix(0.22, 0.55, fract(float(gl_InstanceID) * 0.618034));
	gl_Position = billboard(size);
	v_uv = a_uv;
}
#endif

#ifdef FRAGMENT_SHADER
void main() {
	vec2 p = v_uv * 2.0 - 1.0;
	float glow = 1.0 - smoothstep(0.0, 1.0, dot(p, p));
	float fade = smoothstep(3.0, 16.0, 1.0 / gl_FragCoord.w);
	frag_color = vec4(0.52, 0.37, 0.18, 1.0) * glow * glow * fade;
}
#endif
"#;

struct Material {
	draw: Box<dyn shade::ShaderProgram>,
	update: Box<dyn shade::ShaderProgram>,
	texture: Option<Box<dyn shade::Texture2D>>,
	casts_shadows: bool,
}

struct UpdateUniforms<'a> {
	positions: &'a dyn shade::Texture2D,
	delta_time: f32,
	bounds: Bounds3f,
}
impl shade::UniformVisitor for UpdateUniforms<'_> {
	fn visit(&self, set: &mut dyn shade::UniformSetter) {
		set.value("u_positions", self.positions);
		set.value("u_deltaTime", &self.delta_time);
		set.value("u_boundsMins", &self.bounds.mins);
		set.value("u_boundsMaxs", &self.bounds.maxs);
	}
}

struct DrawUniforms<'a> {
	positions: &'a dyn shade::Texture2D,
	texture: Option<&'a dyn shade::Texture2D>,
}
impl shade::UniformVisitor for DrawUniforms<'_> {
	fn visit(&self, set: &mut dyn shade::UniformSetter) {
		set.value("u_positions", self.positions);
		if let Some(texture) = self.texture {
			set.value("u_texture", texture);
		}
	}
}

pub struct Renderable {
	mesh: Box<dyn shade::VertexBuffer>,
	materials: [Material; 3],
	bounds: Bounds3f,
	positions: [Box<dyn shade::Texture2D>; 2],
	index: usize,
	last_time: f32,
}

static INSTANCE_QUAD: [shade::d2::TexturedVertex; 6] = [
	shade::d2::TexturedVertex { pos: Vec2f(-0.5, -0.5), uv: Vec2f(0.0, 0.0), color: Vec4::dup(255) },
	shade::d2::TexturedVertex { pos: Vec2f(0.5, -0.5), uv: Vec2f(1.0, 0.0), color: Vec4::dup(255) },
	shade::d2::TexturedVertex { pos: Vec2f(0.5, 0.5), uv: Vec2f(1.0, 1.0), color: Vec4::dup(255) },
	shade::d2::TexturedVertex { pos: Vec2f(-0.5, -0.5), uv: Vec2f(0.0, 0.0), color: Vec4::dup(255) },
	shade::d2::TexturedVertex { pos: Vec2f(0.5, 0.5), uv: Vec2f(1.0, 1.0), color: Vec4::dup(255) },
	shade::d2::TexturedVertex { pos: Vec2f(-0.5, 0.5), uv: Vec2f(0.0, 1.0), color: Vec4::dup(255) },
];

impl Renderable {
	pub fn create(g: &mut dyn shade::IGraphics, camera_position: Vec3f) -> Renderable {
		let bounds = particle_bounds(camera_position);

		let texture_props = shade::TextureProps! {
			mip_levels: 8,
			usage: shade::TextureUsage::TEXTURE,
			filter: shade::TextureFilter::Linear,
			wrap: shade::TextureWrap::Edge,
		};
		let texture = shade::image::DecodedImage::load_file("assets/textures/snowflake.png").unwrap();
		let texture = g.image(&texture_props.bind(&texture));

		let pos_info = shade::Texture2DInfo {
			width: N,
			height: N,
			format: shade::TextureFormat::RGB32F,
			props: shade::TextureProps! {
				usage: shade::TextureUsage!(WRITE | SAMPLED | COLOR_TARGET),
				filter: shade::TextureFilter::Nearest,
				wrap: shade::TextureWrap::Repeat,
			},
		};
		let mut positions = g.texture2d_create(&pos_info);
		let mut initial_data = Vec::with_capacity((N * N * 3) as usize);
		let mut rng = urandom::new();
		for _y in 0..N {
			for _x in 0..N {
				let px = rng.uniform(bounds.mins.x..bounds.maxs.x);
				let py = rng.uniform(bounds.mins.y..bounds.maxs.y);
				let pz = rng.uniform(bounds.mins.z..bounds.maxs.z);
				initial_data.push(px);
				initial_data.push(py);
				initial_data.push(pz);
			}
		}
		g.texture2d_write(&mut *positions, 0, dataview::bytes(initial_data.as_slice()));

		let positions2 = g.texture2d_create(&pos_info);

		let mut source = shade::shader_interface! {
			files {
				"draw.glsl" => DRAW_COMMON,
				"update.glsl" => UPDATE_COMMON,
				"rain_velocity.glsl" => RAIN_VELOCITY,
				"rain_draw.glsl" => RAIN_DRAW,
				"rain_update.glsl" => RAIN_UPDATE,
				"snow_draw.glsl" => SNOW_DRAW,
				"snow_update.glsl" => SNOW_UPDATE,
				"dust_draw.glsl" => DUST_DRAW,
				"dust_update.glsl" => DUST_UPDATE,
			}
		};
		let rain = Material {
			draw: g.shader_compile(&mut source, "rain_draw.glsl", &[]),
			update: g.shader_compile(&mut source, "rain_update.glsl", &[]),
			texture: None,
			casts_shadows: false,
		};
		let snow = Material {
			draw: g.shader_compile(&mut source, "snow_draw.glsl", &[]),
			update: g.shader_compile(&mut source, "snow_update.glsl", &[]),
			texture: Some(texture),
			casts_shadows: true,
		};
		let dust = Material {
			draw: g.shader_compile(&mut source, "dust_draw.glsl", &[]),
			update: g.shader_compile(&mut source, "dust_update.glsl", &[]),
			texture: None,
			casts_shadows: false,
		};

		Renderable {
			mesh: g.vertex_buffer(&INSTANCE_QUAD, shade::BufferUsage::Static),
			materials: [rain, snow, dust],
			bounds,
			positions: [positions, positions2],
			index: 0,
			last_time: 0.0,
		}
	}

	pub fn next_effect(&mut self) {
		self.materials.rotate_left(1);
	}

	pub fn update_positions(&mut self, g: &mut dyn shade::IGraphics, globals: &crate::Globals, camera_position: Vec3f) {
		self.bounds = particle_bounds(camera_position);
		let src = self.index;
		let dst = 1 - src;

		let mut pass = g.begin(&shade::BeginArgs {
			viewport: Bounds2i::new(Vec2i::ZERO, Vec2i(N, N)),
			color: &[&*self.positions[dst]],
			..Default::default()
		});

		let uniforms = UpdateUniforms {
			positions: &*self.positions[src],
			delta_time: (globals.time - self.last_time).min(0.05),
			bounds: self.bounds,
		};
		self.last_time = globals.time;
		pass.draw_quad(&shade::DrawQuadArgs {
			scissor: None,
			blend_mode: shade::BlendMode::Solid,
			depth_test: None,
			cull_mode: None,
			mask: shade::DrawMask::COLOR,
			shader: &*self.materials[0].update,
			uniforms: &[globals, &uniforms],
			instances: -1,
		});

		pass.end();
		self.index = dst;
	}
}

impl crate::IRenderable for Renderable {
	fn update(&mut self, _globals: &crate::Globals) {}

	fn draw(&self, g: &mut shade::RenderPass<'_>, _globals: &crate::Globals, camera: &shade::d3::Camera, light: &crate::Light, shadow: bool) {
		let active = &self.materials[0];
		if shadow && !active.casts_shadows {
			return;
		}

		let mask = if shadow { shade::DrawMask::DEPTH } else { shade::DrawMask::COLOR };
		let uniforms = DrawUniforms {
			positions: &*self.positions[self.index],
			texture: active.texture.as_deref(),
		};

		g.draw(&shade::DrawArgs {
			scissor: None,
			blend_mode: shade::BlendMode::Additive,
			depth_test: Some(shade::Compare::LessEqual),
			cull_mode: None,
			mask,
			prim_type: shade::PrimType::Triangles,
			shader: &*active.draw,
			uniforms: &[camera, light, &uniforms],
			vertices: &[
				shade::DrawVertexBuffer {
					buffer: &*self.mesh,
					divisor: shade::VertexDivisor::PerVertex,
				},
			],
			vertex_start: 0,
			vertex_end: INSTANCE_QUAD.len() as u32,
			instances: N * N,
		})
	}
	fn get_bounds(&self) -> (cvmath::Bounds3f, cvmath::Transform3f) {
		(self.bounds, Transform3f::IDENTITY)
	}
}
