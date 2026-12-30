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

	// GL can recycle the name of a buffer dropped earlier in this pass.
	pub fn buffer_created(&mut self, buffer: GLuint) {
		if self.vertices.as_ref().is_some_and(|v| v.buffers.contains(&buffer)) {
			self.vertices = None;
		}
		if self.indices == buffer {
			self.indices = 0;
		}
	}

	pub fn bind(&mut self, vao: GLuint, shader: &GlShaderProgram, vertices: &[crate::DrawVertexBuffer<'_>], indices: GLuint) {
		let bindings = VertexBindings::new(vertices);
		if self.program == 0 {
			gl_check!(gl::BindVertexArray(vao));
		}
		if self.indices != indices {
			gl_check!(gl::BindBuffer(gl::ELEMENT_ARRAY_BUFFER, indices));
			self.indices = indices;
		}

		if self.program != shader.program {
			gl_check!(gl::UseProgram(shader.program));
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
			gl_check!(gl::ColorMask(gl::TRUE, gl::TRUE, gl::TRUE, gl::TRUE));
			gl_check!(gl::ClearColor(color.x, color.y, color.z, color.w));
			mask |= gl::COLOR_BUFFER_BIT;
		}
		if let Some(depth) = args.depth {
			gl_check!(gl::DepthMask(gl::TRUE));
			gl_check!(gl::ClearDepthf(depth));
			mask |= gl::DEPTH_BUFFER_BIT;
		}
		if let Some(stencil) = args.stencil {
			gl_check!(gl::StencilMask(0xff));
			gl_check!(gl::ClearStencil(stencil as GLint));
			mask |= gl::STENCIL_BUFFER_BIT;
		}
		gl_check!(gl::Clear(mask));
	}

	pub fn finish(&mut self) {
		if self.program != 0 {
			gl_attributes_disable(self.enabled_attribs);
			if self.indices != 0 {
				gl_check!(gl::BindBuffer(gl::ELEMENT_ARRAY_BUFFER, 0));
			}
			gl_check!(gl::BindVertexArray(0));
			gl_check!(gl::UseProgram(0));
		}
		*self = Self::default();
	}
}

fn gl_draw_mask(mask: crate::DrawMask) {
	let red = if mask.red { gl::TRUE } else { gl::FALSE };
	let green = if mask.green { gl::TRUE } else { gl::FALSE };
	let blue = if mask.blue { gl::TRUE } else { gl::FALSE };
	let alpha = if mask.alpha { gl::TRUE } else { gl::FALSE };
	gl_check!(gl::ColorMask(red, green, blue, alpha));
	let depth = if mask.depth { gl::TRUE } else { gl::FALSE };
	gl_check!(gl::DepthMask(depth));
}

fn gl_blend(blend_mode: crate::BlendMode) {
	struct GlBlend {
		src_rgb: GLenum,
		dst_rgb: GLenum,
		src_alpha: GLenum,
		dst_alpha: GLenum,
		equation: GLenum,
	}
	let p = match blend_mode {
		crate::BlendMode::Solid => {
			gl_check!(gl::Disable(gl::BLEND));
			return;
		},
		crate::BlendMode::Alpha => GlBlend {
			src_rgb: gl::SRC_ALPHA,
			dst_rgb: gl::ONE_MINUS_SRC_ALPHA,
			src_alpha: gl::ONE,
			dst_alpha: gl::ONE_MINUS_SRC_ALPHA,
			equation: gl::FUNC_ADD,
		},
		crate::BlendMode::PremultipliedAlpha => GlBlend {
			src_rgb: gl::ONE,
			dst_rgb: gl::ONE_MINUS_SRC_ALPHA,
			src_alpha: gl::ONE,
			dst_alpha: gl::ONE_MINUS_SRC_ALPHA,
			equation: gl::FUNC_ADD,
		},
		crate::BlendMode::Additive => GlBlend {
			src_rgb: gl::ONE,
			dst_rgb: gl::ONE,
			src_alpha: gl::ONE,
			dst_alpha: gl::ONE,
			equation: gl::FUNC_ADD,
		},
		crate::BlendMode::Lighten => GlBlend {
			src_rgb: gl::ONE,
			dst_rgb: gl::ONE,
			src_alpha: gl::ONE,
			dst_alpha: gl::ONE,
			equation: gl::MAX,
		},
		crate::BlendMode::Screen => GlBlend {
			src_rgb: gl::ONE,
			dst_rgb: gl::ONE_MINUS_SRC_COLOR,
			src_alpha: gl::ONE,
			dst_alpha: gl::ONE_MINUS_SRC_COLOR,
			equation: gl::FUNC_ADD,
		},
		crate::BlendMode::Darken => GlBlend {
			src_rgb: gl::ONE,
			dst_rgb: gl::ONE,
			src_alpha: gl::ONE,
			dst_alpha: gl::ONE,
			equation: gl::MIN,
		},
		crate::BlendMode::Multiply => GlBlend {
			src_rgb: gl::DST_COLOR,
			dst_rgb: gl::ZERO,
			src_alpha: gl::DST_COLOR,
			dst_alpha: gl::ZERO,
			equation: gl::FUNC_ADD,
		},
	};
	gl_check!(gl::Enable(gl::BLEND));
	gl_check!(gl::BlendFuncSeparate(p.src_rgb, p.dst_rgb, p.src_alpha, p.dst_alpha));
	gl_check!(gl::BlendEquation(p.equation));
}

fn gl_depth_test(depth_test: Option<crate::Compare>) {
	if let Some(depth_test) = depth_test {
		let func = gl_depth_func(depth_test);
		gl_check!(gl::Enable(gl::DEPTH_TEST));
		gl_check!(gl::DepthFunc(func));
	}
	else {
		gl_check!(gl::Disable(gl::DEPTH_TEST));
	}
}

fn gl_cull_face(cull_mode: Option<crate::CullMode>) {
	if let Some(cull_mode) = cull_mode {
		let mode = match cull_mode {
			crate::CullMode::CCW => gl::FRONT,
			crate::CullMode::CW => gl::BACK,
		};
		gl_check!(gl::Enable(gl::CULL_FACE));
		gl_check!(gl::CullFace(mode));
	}
	else {
		gl_check!(gl::Disable(gl::CULL_FACE));
	}
}

fn gl_scissor(scissor: Option<cvmath::Bounds2<i32>>) {
	if let Some(scissor) = scissor {
		gl_check!(gl::Enable(gl::SCISSOR_TEST));
		gl_check!(gl::Scissor(scissor.mins.x, scissor.mins.y, scissor.width(), scissor.height()));
	}
	else {
		gl_check!(gl::Disable(gl::SCISSOR_TEST));
	}
}

fn gl_attribute_uses_integer_input(ty: GLenum) -> bool {
	matches!(ty,
		| gl::INT
		| gl::INT_VEC2
		| gl::INT_VEC3
		| gl::INT_VEC4
		| gl::UNSIGNED_INT
		| gl::UNSIGNED_INT_VEC2
		| gl::UNSIGNED_INT_VEC3
		| gl::UNSIGNED_INT_VEC4
	)
}

fn gl_attributes(shader: &GlShaderProgram, data: &[crate::DrawVertexBuffer<'_>], previous: u32) -> u32 {
	let mut enabled_attribs = 0u32;
	for vb in data {
		let buf = objects::vertex_buffer(vb.buffer);
		gl_check!(gl::BindBuffer(gl::ARRAY_BUFFER, buf.buffer));

		let layout = buf.layout;
		for attr in layout.attributes {
			let Some(attrib) = shader.attribs.get(attr.name) else { continue };
			let bit = 1 << attrib.location;
			enabled_attribs |= bit;
			if previous & bit == 0 {
				gl_check!(gl::EnableVertexAttribArray(attrib.location));
			}

			let size = attr.format.size() as GLint;
			let normalized = if attr.format.is_normalized() { gl::TRUE } else { gl::FALSE };
			let type_ = match attr.format.ty() {
				crate::VertexAttributeType::F32 => gl::FLOAT,
				crate::VertexAttributeType::F64 => gl::FLOAT,
				crate::VertexAttributeType::I32 => gl::INT,
				crate::VertexAttributeType::U32 => gl::UNSIGNED_INT,
				crate::VertexAttributeType::I16 => gl::SHORT,
				crate::VertexAttributeType::U16 => gl::UNSIGNED_SHORT,
				crate::VertexAttributeType::I8 => gl::BYTE,
				crate::VertexAttributeType::U8 => gl::UNSIGNED_BYTE,
			};
			let ptr = attr.offset as usize as *const GLvoid;
			if gl_attribute_uses_integer_input(attrib.ty) {
				debug_assert!(!attr.format.is_normalized(), "Integer shader attribute {} cannot use normalized vertex format {:?}", attr.name, attr.format);
				gl_check!(gl::VertexAttribIPointer(attrib.location, size, type_, layout.size as i32, ptr));
			}
			else {
				gl_check!(gl::VertexAttribPointer(attrib.location, size, type_, normalized, layout.size as i32, ptr));
			}

			let divisor = match vb.divisor {
				crate::VertexDivisor::PerVertex => 0,
				crate::VertexDivisor::PerInstance => 1,
			};
			gl_check!(gl::VertexAttribDivisor(attrib.location, divisor));
		}
	}
	gl_check!(gl::BindBuffer(gl::ARRAY_BUFFER, 0));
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
		gl_check!(gl::DisableVertexAttribArray(enabled_attribs.trailing_zeros()));
		enabled_attribs &= enabled_attribs - 1;
	}
}
