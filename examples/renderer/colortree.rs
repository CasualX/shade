use std::mem;
use cvmath::*;

#[derive(Copy, Clone, Default, dataview::Pod)]
#[repr(C)]
struct Vertex {
	position: Vec3f,
	normal: Vec3f,
	color: [shade::Norm<u8>; 4],
}

unsafe impl shade::TVertex for Vertex {
	const LAYOUT: &'static shade::VertexLayout = &shade::VertexLayout {
		size: mem::size_of::<Vertex>() as u16,
		alignment: mem::align_of::<Vertex>() as u16,
		attributes: &[
			shade::VertexAttribute::with::<Vec3f>("a_pos", dataview::offset_of!(Vertex.position)),
			shade::VertexAttribute::with::<Vec3f>("a_normal", dataview::offset_of!(Vertex.normal)),
			shade::VertexAttribute::with::<[shade::Norm<u8>; 4]>("a_color", dataview::offset_of!(Vertex.color)),
		],
	};
}

impl shade::TVertex3 for Vertex {
	#[inline]
	fn position(&self) -> cvmath::Vec3<f32> {
		self.position
	}
	#[inline]
	fn with_position(self, position: cvmath::Vec3f) -> Self {
		Vertex { position, ..self }
	}
}

const COMMON: &str = r#"
#ifdef VERTEX_SHADER
in vec3 a_pos;
in vec3 a_normal;
in vec4 a_color;
#endif

VARYING vec3 v_normal;
VARYING vec4 v_color;
VARYING vec3 v_fragPos;
VARYING vec4 v_lightClip;

uniform mat4x3 u_model;
uniform mat4 u_transform;
uniform mat4 u_lightTransform;

vec3 srgbToLinear(vec3 c) {
	return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(0.04045, c));
}

vec4 srgbToLinear(vec4 c) {
	return vec4(srgbToLinear(c.rgb), c.a);
}

#ifdef VERTEX_SHADER
void main() {
	v_normal = a_normal;
	v_color = srgbToLinear(a_color);
	v_fragPos = (u_model * vec4(a_pos, 1.0)).xyz;
	v_lightClip = u_lightTransform * vec4(a_pos, 1.0);
	gl_Position = u_transform * vec4(a_pos, 1.0);
}
#endif
"#;

const PROGRAM: &str = r#"
#version unified 330 core
#include "common.glsl"

#ifdef FRAGMENT_SHADER
out vec4 o_fragColor;
uniform vec3 u_lightPos;
uniform sampler2DShadow u_shadowMap;

void main() {
	vec3 lightDir = normalize(u_lightPos - v_fragPos);
	float diffLight = max(dot(v_normal, lightDir), 0.0);
	vec3 lightNdc = v_lightClip.xyz / v_lightClip.w;
	vec3 shadowUvZ = lightNdc * 0.5 + 0.5;
	float bias = 0.001;
	float visibility = texture(u_shadowMap, vec3(shadowUvZ.xy, shadowUvZ.z - bias));
	float ambient = 0.2;
	float direct_intensity = 0.6;
	float lighting = ambient + visibility * (diffLight * direct_intensity);
	o_fragColor = vec4(1.0, 1.0, 1.0, 1.0) * lighting * v_color;
}
#endif
"#;

const SHADOW_PROGRAM: &str = r#"
#version unified 330 core
#include "common.glsl"

#ifdef FRAGMENT_SHADER
void main() {}
#endif
"#;

pub struct Material {
	shader: Box<dyn shade::ShaderProgram>,
	shadow_shader: Box<dyn shade::ShaderProgram>,
}
impl shade::UniformVisitor for Material {
	fn visit(&self, _set: &mut dyn shade::UniformSetter) {
	}
}

pub struct Instance {
	model: Transform3f,
}
impl shade::UniformVisitor for Instance {
	fn visit(&self, set: &mut dyn shade::UniformSetter) {
		set.value("u_model", &self.model);
	}
}

struct TransformUniforms {
	transform: Mat4f,
	light_transform: Mat4f,
}
impl shade::UniformVisitor for TransformUniforms {
	fn visit(&self, set: &mut dyn shade::UniformSetter) {
		set.value("u_transform", &self.transform);
		set.value("u_lightTransform", &self.light_transform);
	}
}

pub struct Renderable {
	mesh: shade::d3::VertexMesh,
	material: Material,
	instance: Instance,
}
impl Renderable {
	pub fn create(g: &mut dyn shade::IGraphics) -> Renderable {
		dataview::embed!(VERTICES: [Vertex] = "../../assets/colortree/vertices.bin");
		let mesh = shade::d3::VertexMesh::new(g, Vec3f::ZERO, &VERTICES, shade::BufferUsage::Static);

		// Create the material
		let mut source = shade::shader_interface! {
			files {
				"common.glsl" => COMMON,
				"main.glsl" => PROGRAM,
				"shadow.glsl" => SHADOW_PROGRAM,
			}
		};
		let shader = g.shader_compile(&mut source, "main.glsl", &[]);
		let shadow_shader = g.shader_compile(&mut source, "shadow.glsl", &[]);
		let material = Material { shader, shadow_shader };

		let instance = Instance {
			model: Transform3f::scaling(Vec3f::dup(0.01)),
		};

		Renderable { mesh, material, instance }
	}
	pub fn draw(&self, g: &mut shade::RenderPass<'_>, _globals: &super::Globals, camera: &shade::d3::Camera, light: &super::Light<'_>, shadow: bool) {
		let transform = camera.view_proj * self.instance.model;
		let light_transform = light.light_view_proj * self.instance.model;
		let uniforms = TransformUniforms { transform, light_transform };
		g.draw(&shade::DrawArgs {
			scissor: None,
			blend_mode: shade::BlendMode::Solid,
			depth_test: Some(shade::Compare::Less),
			cull_mode: None,
			mask: shade::DrawMask::COLOR | shade::DrawMask::DEPTH,
			prim_type: shade::PrimType::Triangles,
			shader: if shadow { &*self.material.shadow_shader } else { &*self.material.shader },
			vertices: &[shade::DrawVertexBuffer {
				buffer: &*self.mesh.vertices,
				divisor: shade::VertexDivisor::PerVertex,
			}],
			uniforms: &[camera, light, &self.material, &self.instance, &uniforms],
			vertex_start: 0,
			vertex_end: self.mesh.vertices_len,
			instances: -1,
		});
	}
}

impl super::IRenderable for Renderable {
	fn update(&mut self, _globals: &crate::Globals) {
	}
	fn draw(&self, g: &mut shade::RenderPass<'_>, globals: &super::Globals, camera: &shade::d3::Camera, light: &super::Light<'_>, shadow: bool) {
		self.draw(g, globals, camera, light, shadow)
	}
	fn get_bounds(&self) -> (Bounds3f, Transform3f) {
		(self.mesh.bounds, self.instance.model)
	}
}
