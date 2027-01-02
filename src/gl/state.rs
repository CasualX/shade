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

// Shade owns the context. Bindings and pipeline state survive pass boundaries.
#[derive(Default)]
pub struct DrawState {
	pass_framebuffer: GLuint,
	read_framebuffer: Option<GLuint>,
	draw_framebuffer: Option<GLuint>,
	viewport: Option<cvmath::Bounds2i>,
	active_unit: usize,
	textures: [GLuint; MAX_TEXTURES],
	mask: Option<crate::DrawMask>,
	blend: Option<crate::BlendMode>,
	// None means unknown, Some(None) means disabled.
	depth: Option<Option<crate::Compare>>,
	cull: Option<Option<crate::CullMode>>,
	scissor: Option<Option<cvmath::Bounds2<i32>>>,
	program: GLuint,
	array_buffer: GLuint,
	indices: GLuint,
	vertices: Option<VertexBindings>,
	enabled_attribs: u32,
}

fn update<T: Copy + PartialEq>(cached: &mut Option<T>, value: T, apply: fn(T)) {
	if *cached != Some(value) {
		apply(value);
		*cached = Some(value);
	}
}

impl DrawState {
	pub fn begin(&mut self, framebuffer: GLuint, viewport: cvmath::Bounds2i) {
		self.pass_framebuffer = framebuffer;
		update(&mut self.viewport, viewport, |v| {
			gl_check!(gl::Viewport(v.mins.x, v.mins.y, v.width(), v.height()));
		});
	}

	pub fn bind_framebuffer(&mut self, fbo: GLuint) {
		if self.read_framebuffer != Some(fbo) || self.draw_framebuffer != Some(fbo) {
			gl_check!(gl::BindFramebuffer(gl::FRAMEBUFFER, fbo));
			self.read_framebuffer = Some(fbo);
			self.draw_framebuffer = Some(fbo);
		}
	}

	pub fn bind_read_framebuffer(&mut self, fbo: GLuint) {
		update(&mut self.read_framebuffer, fbo, |id| gl_check!(gl::BindFramebuffer(gl::READ_FRAMEBUFFER, id)));
	}

	pub fn bind_draw_framebuffer(&mut self, fbo: GLuint) {
		update(&mut self.draw_framebuffer, fbo, |id| gl_check!(gl::BindFramebuffer(gl::DRAW_FRAMEBUFFER, id)));
	}

	// Sampling only needs the binding. Skip selecting the unit if it already matches.
	pub fn bind_sampler(&mut self, unit: usize, texture: GLuint) {
		if self.textures[unit] == texture {
			return;
		}
		if self.active_unit != unit {
			gl_check!(gl::ActiveTexture(gl::TEXTURE0 + unit as GLenum));
			self.active_unit = unit;
		}
		self.bind_texture(texture);
	}

	// Uploads and parameter changes operate on the currently active unit.
	pub fn bind_texture(&mut self, texture: GLuint) {
		if self.textures[self.active_unit] != texture {
			gl_check!(gl::BindTexture(gl::TEXTURE_2D, texture));
			self.textures[self.active_unit] = texture;
		}
	}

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

	// Resources can be dropped or trimmed without access to this cache.
	// Invalidate stale bindings when GL recycles a name, before its first use.
	pub fn create_texture(&mut self) -> GLuint {
		let mut texture = 0;
		gl_check!(gl::GenTextures(1, &mut texture));
		self.texture_created(texture);
		texture
	}

	fn texture_created(&mut self, texture: GLuint) {
		for binding in &mut self.textures {
			if *binding == texture {
				*binding = 0;
			}
		}
	}

	pub fn framebuffer_created(&mut self, fbo: GLuint) {
		if self.read_framebuffer == Some(fbo) {
			self.read_framebuffer = None;
		}
		if self.draw_framebuffer == Some(fbo) {
			self.draw_framebuffer = None;
		}
	}

	pub fn buffer_created(&mut self, buffer: GLuint) {
		if self.vertices.as_ref().is_some_and(|v| v.buffers.contains(&buffer)) {
			self.vertices = None;
		}
		if self.array_buffer == buffer {
			self.array_buffer = 0;
		}
		if self.indices == buffer {
			self.indices = 0;
		}
	}

	// Changing ARRAY_BUFFER leaves the buffer captured by each attribute intact.
	pub fn bind_array_buffer(&mut self, buffer: GLuint) {
		if self.array_buffer != buffer {
			gl_check!(gl::BindBuffer(gl::ARRAY_BUFFER, buffer));
			self.array_buffer = buffer;
		}
	}

	pub fn bind_indices(&mut self, buffer: GLuint) {
		if self.indices != buffer {
			gl_check!(gl::BindBuffer(gl::ELEMENT_ARRAY_BUFFER, buffer));
			self.indices = buffer;
		}
	}

	pub fn bind(&mut self, shader: &GlShaderProgram, vertices: &[crate::DrawVertexBuffer<'_>], indices: GLuint) {
		self.bind_draw_framebuffer(self.pass_framebuffer);
		self.bind_indices(indices);
		let bindings = VertexBindings::new(vertices);
		if self.program != shader.program {
			gl_check!(gl::UseProgram(shader.program));
			self.program = shader.program;
		}
		else if bindings.is_some() && self.vertices == bindings {
			return;
		}

		// Attribute locations and input types depend on the program.
		self.enabled_attribs = gl_attributes(self, shader, vertices);
		self.vertices = bindings;
	}

	pub fn clear(&mut self, args: &crate::ClearArgs) {
		self.bind_draw_framebuffer(self.pass_framebuffer);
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

fn gl_attributes(state: &mut DrawState, shader: &GlShaderProgram, data: &[crate::DrawVertexBuffer<'_>]) -> u32 {
	let previous = state.enabled_attribs;
	let mut enabled_attribs = 0u32;
	for vb in data {
		let buf = objects::vertex_buffer(vb.buffer);
		state.bind_array_buffer(buf.buffer);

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
