use std::mem;
use cvmath::*;
use shade::d3::ColorVertex3;

const PROGRAM: &str = r#"
#version unified 330 core

VARYING vec3 v_color;
VARYING vec4 v_lightClip;

#ifdef VERTEX_SHADER
// Shared blade mesh.
in vec3 a_pos;
in vec4 a_color;

// One set of attributes per blade.
in vec2 a_root;
in vec2 a_direction;
in float a_height;
in float a_tint;

uniform mat4 u_viewProjMatrix;
uniform mat4 u_lightViewProjMatrix;
uniform float u_time;

void main() {
	vec2 side = vec2(-a_direction.y, a_direction.x);
	vec2 offset = side * a_pos.x + a_direction * a_pos.y;

	// Nearby blades share a gust. Weight it by squared height to pin the roots.
	float wave = dot(a_root, vec2(0.42, 0.18)) - u_time * 2.4;
	float gust = 0.16 + 0.24 * sin(wave) + 0.08 * sin(a_root.y * 1.3 - u_time * 3.7);
	offset += vec2(1.0, 0.35) * gust * a_pos.z * a_pos.z;
	vec3 pos = vec3(a_root, 0.0) + vec3(offset, a_pos.z) * a_height;

	v_color = a_color.rgb * mix(vec3(0.55, 0.75, 0.8), vec3(1.4, 1.1, 0.7), a_tint);
	v_lightClip = u_lightViewProjMatrix * vec4(pos, 1.0);
	gl_Position = u_viewProjMatrix * vec4(pos, 1.0);
}
#endif

#ifdef FRAGMENT_SHADER
uniform sampler2DShadow u_shadowMap;
out vec4 o_fragColor;

void main() {
	vec3 shadowUvZ = v_lightClip.xyz / v_lightClip.w * 0.5 + 0.5;
	float visibility = texture(u_shadowMap, shadowUvZ - vec3(0.0, 0.0, 0.001));
	o_fragColor = vec4(v_color * (0.5 + 0.5 * visibility), 1.0);
}
#endif
"#;

// X spans the width, Y curves out from the tuft, Z runs from root to tip.
const BLADE: [ColorVertex3; 7] = [
	ColorVertex3 { pos: Vec3f(-0.085, 0.00, 0.00), color: [5, 14, 2, 255] },
	ColorVertex3 { pos: Vec3f( 0.085, 0.00, 0.00), color: [5, 14, 2, 255] },
	ColorVertex3 { pos: Vec3f(-0.075, 0.05, 0.42), color: [15, 54, 4, 255] },
	ColorVertex3 { pos: Vec3f( 0.075, 0.05, 0.42), color: [15, 54, 4, 255] },
	ColorVertex3 { pos: Vec3f(-0.045, 0.18, 0.76), color: [45, 99, 9, 255] },
	ColorVertex3 { pos: Vec3f( 0.045, 0.18, 0.76), color: [45, 99, 9, 255] },
	ColorVertex3 { pos: Vec3f( 0.000, 0.38, 1.00), color: [116, 164, 23, 255] },
];
const INDICES: [u16; 15] = [0, 1, 2, 2, 1, 3, 2, 3, 4, 4, 3, 5, 4, 5, 6];

#[derive(Copy, Clone, Default, dataview::Pod)]
#[repr(C)]
struct BladeInstance {
	root: Vec2f,
	direction: Vec2f,
	height: f32,
	tint: f32,
}

unsafe impl shade::TVertex for BladeInstance {
	const LAYOUT: &'static shade::VertexLayout = &shade::VertexLayout {
		size: mem::size_of::<Self>() as u16,
		alignment: mem::align_of::<Self>() as u16,
		attributes: &[
			shade::VertexAttribute::with::<Vec2f>("a_root", mem::offset_of!(Self, root)),
			shade::VertexAttribute::with::<Vec2f>("a_direction", mem::offset_of!(Self, direction)),
			shade::VertexAttribute::with::<f32>("a_height", mem::offset_of!(Self, height)),
			shade::VertexAttribute::with::<f32>("a_tint", mem::offset_of!(Self, tint)),
		],
	};
}

const MAX_HEIGHT: f32 = 2.5;

fn scatter_grass() -> Vec<BladeInstance> {
	use std::f32::consts::TAU;
	const PATCHES: usize = 120;
	const TUFTS_PER_PATCH: usize = 16;
	const BLADES_PER_TUFT: usize = 20;

	// Scatter tufts in patches, leaving some of the stone floor exposed.
	let mut rng = urandom::seeded(42);
	let mut blades = Vec::with_capacity(PATCHES * TUFTS_PER_PATCH * BLADES_PER_TUFT);
	for _ in 0..PATCHES {
		let center = Vec2f(rng.uniform(-42.0..42.0), rng.uniform(-42.0..42.0));
		for _ in 0..TUFTS_PER_PATCH {
			let tuft = center + Angle(rng.uniform(0.0..TAU)).vec2() * rng.uniform(0.0..5.0);
			let size = rng.uniform(1.4..MAX_HEIGHT);
			for _ in 0..BLADES_PER_TUFT {
				let direction = Angle(rng.uniform(0.0..TAU)).vec2();
				blades.push(BladeInstance {
					root: tuft + direction * rng.uniform(0.0..0.65),
					direction,
					height: size * rng.uniform(0.55..1.0),
					tint: rng.uniform(0.0..1.0),
				});
			}
		}
	}
	blades
}

pub struct Renderable {
	shader: Box<dyn shade::ShaderProgram>,
	blade: Box<dyn shade::VertexBuffer>,
	indices: Box<dyn shade::IndexBuffer>,
	instances: Box<dyn shade::VertexBuffer>,
	count: i32,
}

impl Renderable {
	pub fn create(g: &mut dyn shade::IGraphics) -> Renderable {
		let mut source = shade::shader_interface! {
			files {
				"grass.glsl" => PROGRAM,
			}
		};
		let shader = g.shader_compile(&mut source, "grass.glsl", &[]);
		let blade = g.vertex_buffer(&BLADE, shade::BufferUsage::Static);
		let indices = g.index_buffer(&INDICES, BLADE.len() as u16, shade::BufferUsage::Static);

		let blades = scatter_grass();
		let count = blades.len() as i32;
		let instances = g.vertex_buffer(&blades, shade::BufferUsage::Static);
		Renderable { shader, blade, indices, instances, count }
	}
}

impl super::IRenderable for Renderable {
	fn update(&mut self, _globals: &super::Globals) {}

	fn draw(&self, g: &mut dyn shade::IGraphics, globals: &super::Globals, camera: &shade::d3::Camera, light: &super::Light<'_>, shadow: bool) {
		// Receive shadows without submitting a second draw to the shadow map.
		if shadow {
			return;
		}

		g.draw_indexed(&shade::DrawIndexedArgs {
			scissor: None,
			blend_mode: shade::BlendMode::Solid,
			depth_test: Some(shade::Compare::Less),
			cull_mode: None,
			mask: shade::DrawMask::ALL,
			prim_type: shade::PrimType::Triangles,
			shader: &*self.shader,
			uniforms: &[camera, light, globals],
			vertices: &[
				shade::DrawVertexBuffer {
					buffer: &*self.blade,
					divisor: shade::VertexDivisor::PerVertex,
				},
				shade::DrawVertexBuffer {
					buffer: &*self.instances,
					divisor: shade::VertexDivisor::PerInstance,
				},
			],
			indices: &*self.indices,
			index_start: 0,
			index_end: INDICES.len() as u32,
			instances: self.count,
		});
	}

	fn get_bounds(&self) -> (Bounds3f, Transform3f) {
		let bounds = Bounds3f(Vec3f(-50.0, -50.0, 0.0), Vec3f(50.0, 50.0, MAX_HEIGHT));
		(bounds, Transform3f::IDENTITY)
	}
}
