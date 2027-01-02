use super::*;

struct GlUniformSetter<'a> {
	shader: &'a GlShaderProgram,
	this: &'a mut GlGraphics,
}
impl<'a> crate::UniformSetter for GlUniformSetter<'a> {
	fn float(&mut self, name: &str, data: &[f32]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, gl::FLOAT, "Uniform {name:?} expected `float` type in shader");
			debug_assert_eq!(u.array_size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.array_size, data.len());
			gl_check!(gl::Uniform1fv(u.location, data.len() as i32, data.as_ptr()));
		}
	}
	fn vec2(&mut self, name: &str, data: &[cvmath::Vec2<f32>]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, gl::FLOAT_VEC2, "Uniform {name:?} expected `vec2` type in shader");
			debug_assert_eq!(u.array_size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.array_size, data.len());
			gl_check!(gl::Uniform2fv(u.location, data.len() as i32, data.as_ptr() as *const f32));
		}
	}
	fn vec3(&mut self, name: &str, data: &[cvmath::Vec3<f32>]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, gl::FLOAT_VEC3, "Uniform {name:?} expected `vec3` type in shader");
			debug_assert_eq!(u.array_size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.array_size, data.len());
			gl_check!(gl::Uniform3fv(u.location, data.len() as i32, data.as_ptr() as *const f32));
		}
	}
	fn vec4(&mut self, name: &str, data: &[cvmath::Vec4<f32>]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, gl::FLOAT_VEC4, "Uniform {name:?} expected `vec4` type in shader");
			debug_assert_eq!(u.array_size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.array_size, data.len());
			gl_check!(gl::Uniform4fv(u.location, data.len() as i32, data.as_ptr() as *const f32));
		}
	}
	fn int(&mut self, name: &str, data: &[i32]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, gl::INT, "Uniform {name:?} expected `int` type in shader");
			debug_assert_eq!(u.array_size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.array_size, data.len());
			gl_check!(gl::Uniform1iv(u.location, data.len() as i32, data.as_ptr()));
		}
	}
	fn ivec2(&mut self, name: &str, data: &[cvmath::Vec2<i32>]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, gl::INT_VEC2, "Uniform {name:?} expected `ivec2` type in shader");
			debug_assert_eq!(u.array_size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.array_size, data.len());
			gl_check!(gl::Uniform2iv(u.location, data.len() as i32, data.as_ptr() as *const i32));
		}
	}
	fn ivec3(&mut self, name: &str, data: &[cvmath::Vec3<i32>]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, gl::INT_VEC3, "Uniform {name:?} expected `ivec3` type in shader");
			debug_assert_eq!(u.array_size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.array_size, data.len());
			gl_check!(gl::Uniform3iv(u.location, data.len() as i32, data.as_ptr() as *const i32));
		}
	}
	fn ivec4(&mut self, name: &str, data: &[cvmath::Vec4<i32>]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, gl::INT_VEC4, "Uniform {name:?} expected `ivec4` type in shader");
			debug_assert_eq!(u.array_size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.array_size, data.len());
			gl_check!(gl::Uniform4iv(u.location, data.len() as i32, data.as_ptr() as *const i32));
		}
	}
	fn mat2(&mut self, name: &str, data: &[cvmath::Mat2f]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, gl::FLOAT_MAT2, "Uniform {name:?} expected `mat2` type in shader");
			debug_assert_eq!(u.array_size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.array_size, data.len());
			gl_check!(gl::UniformMatrix2fv(u.location, data.len() as i32, gl::TRUE, data.as_ptr() as *const f32));
		}
	}
	fn mat3(&mut self, name: &str, data: &[cvmath::Mat3f]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, gl::FLOAT_MAT3, "Uniform {name:?} expected `mat3` type in shader");
			debug_assert_eq!(u.array_size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.array_size, data.len());
			gl_check!(gl::UniformMatrix3fv(u.location, data.len() as i32, gl::TRUE, data.as_ptr() as *const f32));
		}
	}
	fn mat4(&mut self, name: &str, data: &[cvmath::Mat4f]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, gl::FLOAT_MAT4, "Uniform {name:?} expected `mat4` type in shader");
			debug_assert_eq!(u.array_size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.array_size, data.len());
			gl_check!(gl::UniformMatrix4fv(u.location, data.len() as i32, gl::TRUE, data.as_ptr() as *const f32));
		}
	}
	fn transform2(&mut self, name: &str, data: &[cvmath::Transform2f]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, gl::FLOAT_MAT3x2, "Uniform {name:?} expected `mat3x2` type in shader");
			debug_assert_eq!(u.array_size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.array_size, data.len());
			crate::util::slice_map::<_, _, _, 32>(data, cvmath::Transform2f::into_column_major, |mapped| {
				gl_check!(gl::UniformMatrix3x2fv(u.location, mapped.len() as i32, gl::FALSE, mapped.as_ptr() as *const f32));
			});
		}
	}
	fn transform3(&mut self, name: &str, data: &[cvmath::Transform3f]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.ty, gl::FLOAT_MAT4x3, "Uniform {name:?} expected `mat4x3` type in shader");
			debug_assert_eq!(u.array_size as usize, data.len(), "Uniform {name:?} expected array size {} but got {}", u.array_size, data.len());
			crate::util::slice_map::<_, _, _, 16>(data, cvmath::Transform3f::into_column_major, |mapped| {
				gl_check!(gl::UniformMatrix4x3fv(u.location, mapped.len() as i32, gl::FALSE, mapped.as_ptr() as *const f32));
			});
		}
	}
	fn sampler2d(&mut self, name: &str, textures: &[&dyn crate::Texture2D]) {
		if let Some(u) = self.shader.uniforms.get(name) {
			debug_assert_eq!(u.array_size as usize, textures.len(), "Uniform {name:?} expected array size {} but got {}", u.array_size, textures.len());
			if !matches!(u.ty, gl::SAMPLER_2D | gl::SAMPLER_2D_SHADOW) {
				panic!("Uniform {name:?} has incompatible type for sampler2d: {:X?}", u.ty);
			}

			// The linked program retains its sampler units across draws and program switches.
			let base_unit = u.texture_unit as usize;
			if !u.sampler_initialized.get() {
				assert!(base_unit + u.array_size as usize <= MAX_TEXTURES, "Too many textures! {name}");
				let units: [GLint; MAX_TEXTURES] = std::array::from_fn(|i| u.texture_unit + i as GLint);
				gl_check!(gl::Uniform1iv(u.location, u.array_size, units.as_ptr()));
				u.sampler_initialized.set(true);
			}

			for (i, texture) in textures.iter().enumerate() {
				let texture = objects::texture2d(self.this, *texture);
				assert!(texture.info.props.usage.has(crate::TextureUsage::SAMPLED), "Texture was not created with SAMPLED usage");
				let id = texture.texture;
				self.this.draw_state.bind_sampler(base_unit + i, id);
			}
		}
	}
}

pub fn clear(this: &mut GlGraphics, args: &crate::ClearArgs) {
	this.render_pass.assert_active(name_of(&clear));

	this.draw_state.clear(args);
}

fn gl_prim_type(prim_type: crate::PrimType) -> GLenum {
	match prim_type {
		crate::PrimType::Lines => gl::LINES,
		crate::PrimType::LineStrip => gl::LINE_STRIP,
		crate::PrimType::Triangles => gl::TRIANGLES,
		crate::PrimType::TriangleStrip => gl::TRIANGLE_STRIP,
	}
}

pub fn arrays(this: &mut GlGraphics, args: &crate::DrawArgs) {
	this.render_pass.assert_active(name_of(&arrays));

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

	let ref mut set = GlUniformSetter { shader, this };
	for uniforms in args.uniforms {
		uniforms.visit(set);
	}

	let mode = gl_prim_type(args.prim_type);
	if args.instances >= 0 {
		gl_check!(gl::DrawArraysInstanced(mode, args.vertex_start as i32, (args.vertex_end - args.vertex_start) as i32, args.instances));
	}
	else {
		gl_check!(gl::DrawArrays(mode, args.vertex_start as i32, (args.vertex_end - args.vertex_start) as i32));
	}
}

pub fn indexed(this: &mut GlGraphics, args: &crate::DrawIndexedArgs) {
	this.render_pass.assert_active(name_of(&indexed));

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

	let ref mut set = GlUniformSetter { shader, this };
	for uniforms in args.uniforms {
		uniforms.visit(set);
	}

	let mode = gl_prim_type(args.prim_type);
	let count = args.index_end - args.index_start;
	let type_ = match ib.ty {
		crate::IndexType::U16 => gl::UNSIGNED_SHORT,
		crate::IndexType::U32 => gl::UNSIGNED_INT,
	};
	let offset = args.index_start * ib.ty.size() as u32;
	if args.instances >= 0 {
		gl_check!(gl::DrawElementsInstanced(mode, count as i32, type_, offset as *const GLvoid, args.instances));
	}
	else {
		gl_check!(gl::DrawElements(mode, count as i32, type_, offset as *const GLvoid));
	}
}
