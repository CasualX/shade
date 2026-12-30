use super::*;

#[derive(Default, PartialEq)]
struct VertexBindings {
	buffers: [GLuint; 4],
	divisors: [crate::VertexDivisor; 4],
}

impl VertexBindings {
	fn new(vertices: &[crate::DrawVertexBuffer<'_>]) -> Option<Self> {
		// Handle zero marks unused slots. Larger draws always rebind all streams.
		let mut bindings = Self::default();
		if vertices.len() > bindings.buffers.len() {
			return None;
		}
		for (i, vb) in vertices.iter().enumerate() {
			bindings.buffers[i] = objects::vertex_buffer(vb.buffer).buffer;
			bindings.divisors[i] = vb.divisor;
		}
		Some(bindings)
	}
}

// Only valid within a pass. The JS bridge assigns unique handles even when
// a buffer or program is dropped and replaced between draws.
#[derive(Default)]
pub struct DrawState {
	mask: Option<crate::DrawMask>,
	blend: Option<crate::BlendMode>,
	// None is unknown at pass entry, Some(None) means disabled.
	depth: Option<Option<crate::Compare>>,
	cull: Option<Option<crate::CullMode>>,
	scissor: Option<Option<cvmath::Bounds2<i32>>>,
	program: GLuint,
	indices: GLuint,
	vertices: Option<VertexBindings>,
	enabled_attribs: u32,
}

fn update<T: Copy + PartialEq>(cached: &mut Option<T>, value: T, apply: fn(T)) {
	if cached.replace(value) != Some(value) {
		apply(value);
	}
}

impl DrawState {
	pub fn apply_mask(&mut self, mask: crate::DrawMask) {
		update(&mut self.mask, mask, gl_draw_mask);
	}

	pub fn apply_blend_mode(&mut self, blend: crate::BlendMode) {
		update(&mut self.blend, blend, gl_blend);
	}

	pub fn apply_depth_test(&mut self, depth: Option<crate::Compare>) {
		update(&mut self.depth, depth, gl_depth_test);
	}

	pub fn apply_cull_mode(&mut self, cull: Option<crate::CullMode>) {
		update(&mut self.cull, cull, gl_cull_face);
	}

	pub fn apply_scissor(&mut self, scissor: Option<cvmath::Bounds2<i32>>) {
		update(&mut self.scissor, scissor, gl_scissor);
	}

	// Index uploads also change the element binding. ARRAY_BUFFER uploads leave
	// the buffer captured by each vertex attribute pointer intact.
	pub fn bind_indices(&mut self, buffer: GLuint) {
		if self.indices != buffer {
			unsafe { api::bindBuffer(api::ELEMENT_ARRAY_BUFFER, buffer) };
			self.indices = buffer;
		}
	}

	pub fn bind(&mut self, shader: &WebGLShaderProgram, vertices: &[crate::DrawVertexBuffer<'_>], indices: GLuint) {
		self.bind_indices(indices);
		let bindings = VertexBindings::new(vertices);
		if self.program != shader.program {
			unsafe { api::useProgram(shader.program) };
			self.program = shader.program;
		}
		else if bindings.is_some() && self.vertices == bindings {
			return;
		}

		// Attribute locations and input types depend on the program.
		self.enabled_attribs = gl_attributes(shader, vertices, self.enabled_attribs);
		self.vertices = bindings;
	}

	pub fn clear(&mut self, args: &crate::ClearArgs) {
		self.apply_scissor(args.scissor);
		// Clearing forces writes on for the selected attachments.
		self.mask = None;

		let mut mask = 0;
		if let Some(color) = args.color {
			unsafe { api::colorMask(api::TRUE, api::TRUE, api::TRUE, api::TRUE) };
			unsafe { api::clearColor(color.x, color.y, color.z, color.w) };
			mask |= api::COLOR_BUFFER_BIT;
		}
		if let Some(depth) = args.depth {
			unsafe { api::depthMask(api::TRUE) };
			unsafe { api::clearDepth(depth as f64) };
			mask |= api::DEPTH_BUFFER_BIT;
		}
		if let Some(stencil) = args.stencil {
			unsafe { api::stencilMask(0xff) };
			unsafe { api::clearStencil(stencil as i32) };
			mask |= api::STENCIL_BUFFER_BIT;
		}
		unsafe { api::clear(mask) };
	}

	pub fn finish(&mut self) {
		gl_attributes_disable(self.enabled_attribs);
		self.bind_indices(0);
		if self.program != 0 {
			unsafe { api::useProgram(0) };
		}
		*self = Self::default();
	}
}

fn gl_draw_mask(mask: crate::DrawMask) {
	let red = if mask.red { api::TRUE } else { api::FALSE };
	let green = if mask.green { api::TRUE } else { api::FALSE };
	let blue = if mask.blue { api::TRUE } else { api::FALSE };
	let alpha = if mask.alpha { api::TRUE } else { api::FALSE };
	unsafe { api::colorMask(red, green, blue, alpha) };
	let depth = if mask.depth { api::TRUE } else { api::FALSE };
	unsafe { api::depthMask(depth) };
}

fn gl_blend(blend_mode: crate::BlendMode) {
	struct GlBlend {
		src_rgb: api::types::GLenum,
		dst_rgb: api::types::GLenum,
		src_alpha: api::types::GLenum,
		dst_alpha: api::types::GLenum,
		equation: api::types::GLenum,
	}
	let p = match blend_mode {
		crate::BlendMode::Solid => {
			unsafe { api::disable(api::BLEND) };
			return;
		},
		crate::BlendMode::Alpha => GlBlend {
			src_rgb: api::SRC_ALPHA,
			dst_rgb: api::ONE_MINUS_SRC_ALPHA,
			src_alpha: api::ONE,
			dst_alpha: api::ONE_MINUS_SRC_ALPHA,
			equation: api::FUNC_ADD,
		},
		crate::BlendMode::PremultipliedAlpha => GlBlend {
			src_rgb: api::ONE,
			dst_rgb: api::ONE_MINUS_SRC_ALPHA,
			src_alpha: api::ONE,
			dst_alpha: api::ONE_MINUS_SRC_ALPHA,
			equation: api::FUNC_ADD,
		},
		crate::BlendMode::Additive => GlBlend {
			src_rgb: api::ONE,
			dst_rgb: api::ONE,
			src_alpha: api::ONE,
			dst_alpha: api::ONE,
			equation: api::FUNC_ADD,
		},
		crate::BlendMode::Lighten => GlBlend {
			src_rgb: api::ONE,
			dst_rgb: api::ONE,
			src_alpha: api::ONE,
			dst_alpha: api::ONE,
			equation: api::MAX,
		},
		crate::BlendMode::Screen => GlBlend {
			src_rgb: api::ONE,
			dst_rgb: api::ONE_MINUS_SRC_COLOR,
			src_alpha: api::ONE,
			dst_alpha: api::ONE_MINUS_SRC_COLOR,
			equation: api::FUNC_ADD,
		},
		crate::BlendMode::Darken => GlBlend {
			src_rgb: api::ONE,
			dst_rgb: api::ONE,
			src_alpha: api::ONE,
			dst_alpha: api::ONE,
			equation: api::MIN,
		},
		crate::BlendMode::Multiply => GlBlend {
			src_rgb: api::DST_COLOR,
			dst_rgb: api::ZERO,
			src_alpha: api::DST_COLOR,
			dst_alpha: api::ZERO,
			equation: api::FUNC_ADD,
		},
	};
	unsafe { api::enable(api::BLEND) };
	unsafe { api::blendFuncSeparate(p.src_rgb, p.dst_rgb, p.src_alpha, p.dst_alpha) };
	unsafe { api::blendEquation(p.equation) };
}

fn gl_depth_test(depth_test: Option<crate::Compare>) {
	if let Some(depth_test) = depth_test {
		unsafe { api::enable(api::DEPTH_TEST) };
		unsafe { api::depthFunc(gl_depth_func(depth_test)) };
	}
	else {
		unsafe { api::disable(api::DEPTH_TEST) };
	}
}

fn gl_cull_face(cull_mode: Option<crate::CullMode>) {
	if let Some(cull_mode) = cull_mode {
		let mode = match cull_mode {
			crate::CullMode::CCW => api::FRONT,
			crate::CullMode::CW => api::BACK,
		};
		unsafe { api::enable(api::CULL_FACE) };
		unsafe { api::cullFace(mode) };
	}
	else {
		unsafe { api::disable(api::CULL_FACE) };
	}
}

fn gl_scissor(scissor: Option<cvmath::Bounds2<i32>>) {
	if let Some(scissor) = scissor {
		unsafe { api::enable(api::SCISSOR_TEST) };
		unsafe { api::scissor(scissor.mins.x, scissor.mins.y, scissor.width(), scissor.height()) };
	}
	else {
		unsafe { api::disable(api::SCISSOR_TEST) };
	}
}

fn gl_attribute_uses_integer_input(ty: GLenum) -> bool {
	matches!(ty,
		| api::INT
		| api::INT_VEC2
		| api::INT_VEC3
		| api::INT_VEC4
		| api::UNSIGNED_INT
		| api::UNSIGNED_INT_VEC2
		| api::UNSIGNED_INT_VEC3
		| api::UNSIGNED_INT_VEC4
	)
}

fn gl_attributes(shader: &WebGLShaderProgram, data: &[crate::DrawVertexBuffer<'_>], previous: u32) -> u32 {
	let mut enabled_attribs = 0u32;
	for vb in data {
		let buf = objects::vertex_buffer(vb.buffer);
		unsafe { api::bindBuffer(api::ARRAY_BUFFER, buf.buffer) };

		let layout = buf.layout;
		for attr in layout.attributes {
			let Some(attrib) = shader.attribs.get(attr.name) else { continue };
			enabled_attribs |= 1 << attrib.location;
			if previous & (1 << attrib.location) == 0 {
				unsafe { api::enableVertexAttribArray(attrib.location) };
			}

			let size = attr.format.size() as GLint;
			let type_ = match attr.format.ty() {
				crate::VertexAttributeType::F32 => api::FLOAT,
				crate::VertexAttributeType::F64 => unimplemented!("F64 attributes are not supported in WebGL"),
				crate::VertexAttributeType::I32 => api::INT,
				crate::VertexAttributeType::U32 => api::UNSIGNED_INT,
				crate::VertexAttributeType::I16 => api::SHORT,
				crate::VertexAttributeType::U16 => api::UNSIGNED_SHORT,
				crate::VertexAttributeType::I8 => api::BYTE,
				crate::VertexAttributeType::U8 => api::UNSIGNED_BYTE,
			};
			let normalized = if attr.format.is_normalized() { api::TRUE } else { api::FALSE };
			if gl_attribute_uses_integer_input(attrib.ty) {
				debug_assert!(!attr.format.is_normalized(), "Integer shader attribute {} cannot use normalized vertex format {:?}", attr.name, attr.format);
				unsafe { api::vertexAttribIPointer(attrib.location, size, type_, layout.size as GLsizei, attr.offset as GLintptr) };
			}
			else {
				unsafe { api::vertexAttribPointer(attrib.location, size, type_, normalized, layout.size as GLsizei, attr.offset as GLintptr) };
			}

			let divisor = match vb.divisor {
				crate::VertexDivisor::PerVertex => 0,
				crate::VertexDivisor::PerInstance => 1,
			};
			unsafe { api::vertexAttribDivisor(attrib.location, divisor) };
		}
	}
	unsafe { api::bindBuffer(api::ARRAY_BUFFER, 0) };
	gl_attributes_disable(previous & !enabled_attribs);

	// Assert that all attributes are bound
	#[cfg(debug_assertions)]
	for (name, attr) in &shader.attribs {
		assert!(enabled_attribs & (1 << attr.location) != 0, "Attribute {} not bound in shader {}", name, shader.program);
	}
	return enabled_attribs;
}

fn gl_attributes_disable(mut enabled_attribs: u32) {
	while enabled_attribs != 0 {
		unsafe { api::disableVertexAttribArray(enabled_attribs.trailing_zeros()) };
		enabled_attribs &= enabled_attribs - 1;
	}
}
