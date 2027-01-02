use super::*;

cfg_select! {
	target_os = "android" => {
		const GLSL_VERSION: &str = "300 es";
		const GLSL_BACKEND: &str = "GLSL_ES";
	}
	_ => {
		const GLSL_VERSION: &str = "330 core";
		const GLSL_BACKEND: &str = "GLSL_CORE";
	}
}

pub fn compile(this: &mut GlGraphics, vertex_source: &str, fragment_source: &str) -> Box<dyn crate::ShaderProgram> {
	let mut success = true;
	let mut status = 0;

	let vertex_shader = gl_check!(gl::CreateShader(gl::VERTEX_SHADER));
	gl_check!(gl::ShaderSource(vertex_shader, 1, &(vertex_source.as_ptr() as *const _), &(vertex_source.len() as GLint)));
	gl_check!(gl::CompileShader(vertex_shader));
	gl_check!(gl::GetShaderiv(vertex_shader, gl::COMPILE_STATUS, &mut status));
	if status == 0 {
		let mut log_len = 0;
		gl_check!(gl::GetShaderiv(vertex_shader, gl::INFO_LOG_LENGTH, &mut log_len));
		let mut log = vec![0; log_len as usize];
		gl_check!(gl::GetShaderInfoLog(vertex_shader, log_len, ptr::null_mut::<GLsizei>(), log.as_mut_ptr() as *mut GLchar));
		eprintln!("# Vertex shader compile log:\n{}", String::from_utf8_lossy(&log));
		success = false;
	}

	let fragment_shader = gl_check!(gl::CreateShader(gl::FRAGMENT_SHADER));
	gl_check!(gl::ShaderSource(fragment_shader, 1, &(fragment_source.as_ptr() as *const _), &(fragment_source.len() as GLint)));
	gl_check!(gl::CompileShader(fragment_shader));
	gl_check!(gl::GetShaderiv(fragment_shader, gl::COMPILE_STATUS, &mut status));
	if status == 0 {
		let mut log_len = 0;
		gl_check!(gl::GetShaderiv(fragment_shader, gl::INFO_LOG_LENGTH, &mut log_len));
		let mut log = vec![0; log_len as usize];
		gl_check!(gl::GetShaderInfoLog(fragment_shader, log_len, ptr::null_mut::<GLsizei>(), log.as_mut_ptr() as *mut GLchar));
		eprintln!("# Fragment shader compile log:\n{}", String::from_utf8_lossy(&log));
		success = false;
	}

	if !success {
		gl_check!(gl::DeleteShader(vertex_shader));
		gl_check!(gl::DeleteShader(fragment_shader));
		panic!("OpenGL shader compilation failed");
	}

	let program = gl_check!(gl::CreateProgram());

	gl_check!(gl::AttachShader(program, vertex_shader));
	gl_check!(gl::AttachShader(program, fragment_shader));
	gl_check!(gl::LinkProgram(program));
	gl_check!(gl::GetProgramiv(program, gl::LINK_STATUS, &mut status));
	gl_check!(gl::DeleteShader(vertex_shader));
	gl_check!(gl::DeleteShader(fragment_shader));

	if status == 0 {
		let mut log_len = 0;
		gl_check!(gl::GetProgramiv(program, gl::INFO_LOG_LENGTH, &mut log_len));
		let mut log = vec![0; log_len as usize];
		gl_check!(gl::GetProgramInfoLog(program, log_len, ptr::null_mut::<GLsizei>(), log.as_mut_ptr() as *mut GLchar));
		eprintln!("# Program link log:\n{}", String::from_utf8_lossy(&log));
		gl_check!(gl::DeleteProgram(program));
		panic!("OpenGL shader linking failed");
	}

	let mut nattribs = 0;
	gl_check!(gl::GetProgramiv(program, gl::ACTIVE_ATTRIBUTES, &mut nattribs));
	let mut attribs = HashMap::new();
	for i in 0..nattribs {
		let (mut namebuf, mut namelen, mut size, mut ty) = ([0; 64], 0, 0, 0);
		gl_check!(gl::GetActiveAttrib(program, i as u32, namebuf.len() as GLsizei, &mut namelen, &mut size, &mut ty, namebuf.as_mut_ptr() as *mut GLchar));
		let name = str::from_utf8(&namebuf[..namelen as usize]).unwrap();
		assert!((namelen as usize) < namebuf.len(), "Attribute name too long: {}", name);

		let location = gl_check!(gl::GetAttribLocation(program, namebuf.as_ptr() as *const _));
		if location < 0 {
			// eprintln!("Warning: Attribute not found (maybe optimized out): {}", name);
			continue;
		}

		let location = location as GLuint;
		attribs.insert(name.into(), GlActiveAttrib { location, size, ty });
	}

	let mut nuniforms = 0;
	gl_check!(gl::GetProgramiv(program, gl::ACTIVE_UNIFORMS, &mut nuniforms));
	let mut uniforms = HashMap::new();
	let mut next_texture_unit = 0;
	for i in 0..nuniforms {
		let (mut namebuf, mut namelen, mut size, mut ty) = ([0; 64], 0, 0, 0);
		gl_check!(gl::GetActiveUniform(program, i as u32, namebuf.len() as GLsizei, &mut namelen, &mut size, &mut ty, namebuf.as_mut_ptr() as *mut GLchar));
		let name = str::from_utf8(&namebuf[..namelen as usize]).unwrap();
		assert!((namelen as usize) < namebuf.len(), "Uniform name too long: {}", name);

		let location = gl_check!(gl::GetUniformLocation(program, namebuf.as_ptr() as *const _));
		if location < 0 {
			// eprintln!("Warning: Uniform not found (maybe optimized out): {}", name);
			continue;
		}

		let needs_texture_unit = matches!(ty,
			| gl::SAMPLER_1D
			| gl::SAMPLER_1D_ARRAY
			| gl::SAMPLER_2D
			| gl::SAMPLER_2D_SHADOW
			| gl::SAMPLER_2D_ARRAY
			| gl::SAMPLER_3D
			| gl::SAMPLER_CUBE
		);
		let texture_unit = if needs_texture_unit {
			let first = next_texture_unit;
			next_texture_unit += size;
			first
		}
		else { -1 };
		uniforms.insert(name.into(), GlActiveUniform { location, array_size: size, ty, texture_unit, sampler_initialized: Cell::new(false) });
		// eprintln!("Uniform: {} (location: {})", shader.uniforms.last().unwrap().name(), location);
	}

	Box::new(GlShaderProgram { generation: this.generation, program, attribs, uniforms })
}

pub fn compile2(this: &mut GlGraphics, interface: &mut dyn crate::IShaderInterface, name: &str, defines: &[crate::ShaderDefine<'_>]) -> Box<dyn crate::ShaderProgram> {
	let vertex_source = crate::lang::compile(name, 0, crate::ShaderKind::Vertex, GLSL_VERSION, GLSL_BACKEND, defines, interface);
	let fragment_source = crate::lang::compile(name, 0, crate::ShaderKind::Fragment, GLSL_VERSION, GLSL_BACKEND, defines, interface);
	compile(this, &vertex_source, &fragment_source)
}
