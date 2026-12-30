use super::*;

struct WebGLUniformSetter<'a> {
	shader: &'a WebGLShaderProgram,
	this: &'a WebGLGraphics,
}
impl<'a> crate::UniformSetter for WebGLUniformSetter<'a> {
	fn float(&mut self, name: &str, data: &[f32]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, api::FLOAT, "Uniform {name:?} expected `float` type in shader");
			debug_assert_eq!(u.size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.size, data.len());
			unsafe { api::uniform1fv(u.location, data.len() as i32, data.as_ptr()) };
		}
	}
	fn vec2(&mut self, name: &str, data: &[cvmath::Vec2<f32>]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, api::FLOAT_VEC2, "Uniform {name:?} expected `vec2` type in shader");
			debug_assert_eq!(u.size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.size, data.len());
			unsafe { api::uniform2fv(u.location, data.len() as i32, data.as_ptr() as *const [f32; 2]) };
		}
	}
	fn vec3(&mut self, name: &str, data: &[cvmath::Vec3<f32>]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, api::FLOAT_VEC3, "Uniform {name:?} expected `vec3` type in shader");
			debug_assert_eq!(u.size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.size, data.len());
			unsafe { api::uniform3fv(u.location, data.len() as i32, data.as_ptr() as *const [f32; 3]) };
		}
	}
	fn vec4(&mut self, name: &str, data: &[cvmath::Vec4<f32>]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, api::FLOAT_VEC4, "Uniform {name:?} expected `vec4` type in shader");
			debug_assert_eq!(u.size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.size, data.len());
			unsafe { api::uniform4fv(u.location, data.len() as i32, data.as_ptr() as *const [f32; 4]) };
		}
	}
	fn int(&mut self, name: &str, data: &[i32]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, api::INT, "Uniform {name:?} expected `int` type in shader");
			debug_assert_eq!(u.size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.size, data.len());
			unsafe { api::uniform1iv(u.location, data.len() as i32, data.as_ptr()) };
		}
	}
	fn ivec2(&mut self, name: &str, data: &[cvmath::Vec2<i32>]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, api::INT_VEC2, "Uniform {name:?} expected `ivec2` type in shader");
			debug_assert_eq!(u.size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.size, data.len());
			unsafe { api::uniform2iv(u.location, data.len() as i32, data.as_ptr() as *const [i32; 2]) };
		}
	}
	fn ivec3(&mut self, name: &str, data: &[cvmath::Vec3<i32>]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, api::INT_VEC3, "Uniform {name:?} expected `ivec3` type in shader");
			debug_assert_eq!(u.size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.size, data.len());
			unsafe { api::uniform3iv(u.location, data.len() as i32, data.as_ptr() as *const [i32; 3]) };
		}
	}
	fn ivec4(&mut self, name: &str, data: &[cvmath::Vec4<i32>]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, api::INT_VEC4, "Uniform {name:?} expected `ivec4` type in shader");
			debug_assert_eq!(u.size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.size, data.len());
			unsafe { api::uniform4iv(u.location, data.len() as i32, data.as_ptr() as *const [i32; 4]) };
		}
	}
	fn mat2(&mut self, name: &str, data: &[cvmath::Mat2f]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, api::FLOAT_MAT2, "Uniform {name:?} expected `mat2` type in shader");
			debug_assert_eq!(u.size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.size, data.len());
			for (i, data) in data.iter().enumerate() {
				let transposed = data.into_column_major();
				unsafe { api::uniformMatrix2fv(u.location + i as u32, 1, false, &transposed) };
			}
		}
	}
	fn mat3(&mut self, name: &str, data: &[cvmath::Mat3f]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, api::FLOAT_MAT3, "Uniform {name:?} expected `mat3` type in shader");
			debug_assert_eq!(u.size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.size, data.len());
			for (i, data) in data.iter().enumerate() {
				let transposed = data.into_column_major();
				unsafe { api::uniformMatrix3fv(u.location + i as u32, 1, false, &transposed) };
			}
		}
	}
	fn mat4(&mut self, name: &str, data: &[cvmath::Mat4f]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, api::FLOAT_MAT4, "Uniform {name:?} expected `mat4` type in shader");
			debug_assert_eq!(u.size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.size, data.len());
			for (i, data) in data.iter().enumerate() {
				let transposed = data.into_column_major();
				unsafe { api::uniformMatrix4fv(u.location + i as u32, 1, false, &transposed) };
			}
		}
	}
	fn transform2(&mut self, name: &str, data: &[cvmath::Transform2f]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, api::FLOAT_MAT3x2, "Uniform {name:?} expected `mat3x2` type in shader");
			debug_assert_eq!(u.size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.size, data.len());
			for (i, data) in data.iter().enumerate() {
				let transposed = data.into_column_major();
				unsafe { api::uniformMatrix3x2fv(u.location + i as u32, 1, false, &transposed) };
			}
		}
	}
	fn transform3(&mut self, name: &str, data: &[cvmath::Transform3f]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, api::FLOAT_MAT4x3, "Uniform {name:?} expected `mat4x3` type in shader");
			debug_assert_eq!(u.size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.size, data.len());
			for (i, data) in data.iter().enumerate() {
				let transposed = data.into_column_major();
				unsafe { api::uniformMatrix4x3fv(u.location + i as u32, 1, false, &transposed) };
			}
		}
	}
	fn sampler2d(&mut self, name: &str, textures: &[&dyn crate::Texture2D]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.size as usize, textures.len(), "Uniform {name:?} expected array size {} but got {}", u.size, textures.len());
			if u.ty == api::SAMPLER_2D {
				// OK
			}
			else if u.ty == api::SAMPLER_2D_SHADOW {
				// OK
			}
			else {
				panic!("Uniform {name:?} has incompatible type for sampler2d: {:X?}", u.ty);
			}

			const MAX_TEXTURES: usize = 32;

			// Ensure we don't exceed the maximum number of texture units
			let base_unit = u.texture_unit as i32;
			assert!(base_unit as usize + textures.len() <= MAX_TEXTURES && textures.len() <= MAX_TEXTURES, "Too many textures! {name}");

			// Initialize texture unit assignments
			let mut units: [mem::MaybeUninit<i32>; MAX_TEXTURES] = [mem::MaybeUninit::uninit(); MAX_TEXTURES];
			let units = &mut units[..textures.len()];

			for (i, unit) in units.iter_mut().enumerate() {
				*unit = mem::MaybeUninit::new(base_unit + i as i32);
			}

			let units = unsafe { slice::from_raw_parts(units.as_ptr() as *const i32, units.len()) };

			// Upload all sampler indices in one call
			unsafe { api::uniform1iv(u.location, units.len() as i32, units.as_ptr()) };

			// Bind textures to texture units
			for (i, texture) in textures.iter().enumerate() {
				let texture = objects::texture2d(self.this, *texture);
				assert!(texture.info.props.usage.has(crate::TextureUsage::SAMPLED), "Texture was not created with SAMPLED usage");
				let texture_unit = (base_unit + i as i32) as GLenum;
				unsafe {
					api::activeTexture(api::TEXTURE0 + texture_unit);
					api::bindTexture(api::TEXTURE_2D, texture.texture);
				}
			}
		}
	}
}

pub fn clear(this: &mut WebGLGraphics, args: &crate::ClearArgs) {
	if !this.drawing {
		panic!("{}: called outside an active render pass", name_of(&clear));
	}

	this.draw_state.clear(args);
}

pub fn arrays(this: &mut WebGLGraphics, args: &crate::DrawArgs) {
	if !this.drawing {
		panic!("{}: called outside an active render pass", name_of(&arrays));
	}

	let shader = objects::shader_program(args.shader);

	assert!(args.vertex_end >= args.vertex_start, "{}: vertex_end ({}) < vertex_start ({})", name_of(&arrays), args.vertex_end, args.vertex_start);
	this.metrics.record_draw(args.vertex_end - args.vertex_start, args.instances);
	if args.vertex_start == args.vertex_end {
		return;
	}

	this.draw_state.apply_mask(args.mask);
	this.draw_state.apply_blend_mode(args.blend_mode);
	this.draw_state.apply_depth_test(args.depth_test);
	this.draw_state.apply_cull_mode(args.cull_mode);
	this.draw_state.apply_scissor(args.scissor);
	this.draw_state.bind(shader, args.vertices, 0);

	let ref mut set = WebGLUniformSetter { shader, this };
	for uniforms in args.uniforms {
		uniforms.visit(set);
	}

	let mode = match args.prim_type {
		crate::PrimType::Lines => api::LINES,
		crate::PrimType::Triangles => api::TRIANGLES,
	};
	if args.instances >= 0 {
		unsafe { api::drawArraysInstanced(mode, args.vertex_start as i32, (args.vertex_end - args.vertex_start) as i32, args.instances) };
	}
	else {
		unsafe { api::drawArrays(mode, args.vertex_start as i32, (args.vertex_end - args.vertex_start) as i32) };
	}
}

pub fn indexed(this: &mut WebGLGraphics, args: &crate::DrawIndexedArgs) {
	if !this.drawing {
		panic!("{}: called outside an active render pass", name_of(&indexed));
	}

	let ib = objects::index_buffer(args.indices);
	let shader = objects::shader_program(args.shader);

	assert!(args.index_end >= args.index_start, "{}: index_end ({}) < index_start ({})", name_of(&indexed), args.index_end, args.index_start);
	this.metrics.record_draw(args.index_end - args.index_start, args.instances);
	if args.index_start == args.index_end {
		return;
	}

	this.draw_state.apply_mask(args.mask);
	this.draw_state.apply_blend_mode(args.blend_mode);
	this.draw_state.apply_depth_test(args.depth_test);
	this.draw_state.apply_cull_mode(args.cull_mode);
	this.draw_state.apply_scissor(args.scissor);
	this.draw_state.bind(shader, args.vertices, ib.buffer);

	let ref mut set = WebGLUniformSetter { shader, this };
	for uniforms in args.uniforms {
		uniforms.visit(set);
	}

	let mode = match args.prim_type {
		crate::PrimType::Lines => api::LINES,
		crate::PrimType::Triangles => api::TRIANGLES,
	};
	let count = args.index_end - args.index_start;
	let type_ = match ib.ty {
		crate::IndexType::U16 => api::UNSIGNED_SHORT,
		crate::IndexType::U32 => api::UNSIGNED_INT,
	};
	let offset = args.index_start * ib.ty.size() as u32;
	if args.instances >= 0 {
		unsafe { api::drawElementsInstanced(mode, count as i32, type_, offset as api::types::GLintptr, args.instances) };
	}
	else {
		unsafe { api::drawElements(mode, count as i32, type_, offset as api::types::GLintptr) };
	}
}
