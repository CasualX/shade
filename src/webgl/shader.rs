use super::*;

pub fn compile(_this: &mut WebGLGraphics, vertex_source: &str, fragment_source: &str) -> Box<dyn crate::ShaderProgram> {
	let mut success = true;

	let vertex_shader = unsafe { api::createShader(api::VERTEX_SHADER) };
	unsafe { api::shaderSource(vertex_shader, vertex_source.as_ptr(), vertex_source.len()) };
	unsafe { api::compileShader(vertex_shader) };
	let status = unsafe { api::getShaderParameter(vertex_shader, api::COMPILE_STATUS) };
	if status == 0 {
		unsafe { api::getShaderInfoLog(vertex_shader) };
		success = false;
	}

	let fragment_shader = unsafe { api::createShader(api::FRAGMENT_SHADER) };
	unsafe { api::shaderSource(fragment_shader, fragment_source.as_ptr(), fragment_source.len()) };
	unsafe { api::compileShader(fragment_shader) };
	let status = unsafe { api::getShaderParameter(fragment_shader, api::COMPILE_STATUS) };
	if status == 0 {
		unsafe { api::getShaderInfoLog(fragment_shader) };
		success = false;
	}

	if !success {
		unsafe { api::deleteShader(vertex_shader) };
		unsafe { api::deleteShader(fragment_shader) };
		panic!("WebGL shader compilation failed");
	}

	let program = unsafe { api::createProgram() };

	unsafe { api::attachShader(program, vertex_shader) };
	unsafe { api::attachShader(program, fragment_shader) };
	unsafe { api::linkProgram(program) };
	unsafe { api::deleteShader(vertex_shader) };
	unsafe { api::deleteShader(fragment_shader) };

	let status = unsafe { api::getProgramParameter(program, api::LINK_STATUS) };
	if status == 0 {
		unsafe { api::getProgramInfoLog(program) };
		unsafe { api::deleteProgram(program) };
		panic!("WebGL shader linking failed");
	}

	let nattribs = unsafe { api::getProgramParameter(program, api::ACTIVE_ATTRIBUTES) };
	let mut attribs = HashMap::new();
	for i in 0..nattribs {
		let (mut namebuf, mut namelen, mut size, mut ty) = ([0; 64], 0, 0, 0);
		unsafe { api::getActiveAttrib(program, i as u32, namebuf.len() as i32 - 1, &mut namelen, &mut size, &mut ty, namebuf.as_mut_ptr()) };
		let name = str::from_utf8(&namebuf[..namelen as usize]).unwrap();

		// Built-ins such as gl_VertexID have no bindable location.
		if name.starts_with("gl_") {
			continue;
		}
		let location = unsafe { api::getAttribLocation(program, name.as_ptr(), name.len()) };
		debug_assert!(location >= 0, "Invalid attribute location: {}", name);
		let location = location as GLuint;
		attribs.insert(name.into(), WebGLActiveAttrib { location, size, ty });
	}

	let nuniforms = unsafe { api::getProgramParameter(program, api::ACTIVE_UNIFORMS) };
	let mut uniforms = HashMap::new();
	let mut next_texture_unit = 0;
	for i in 0..nuniforms {
		let (mut namebuf, mut namelen, mut size, mut ty) = ([0; 64], 0, 0, 0);
		unsafe { api::getActiveUniform(program, i as u32, namebuf.len() as i32 - 1, &mut namelen, &mut size, &mut ty, namebuf.as_mut_ptr()) };
		let name = str::from_utf8(&namebuf[..namelen as usize]).unwrap();

		let location = unsafe { api::getUniformLocation(program, name.as_ptr(), name.len()) };
		assert!(location >= 0, "Invalid uniform location: {}", name);

		let location = location as GLuint;
		let texture_unit = if matches!(ty, api::SAMPLER_2D | api::SAMPLER_2D_SHADOW | api::SAMPLER_CUBE) {
			let first = next_texture_unit;
			next_texture_unit += size;
			first
		}
		else { -1 };
		uniforms.insert(name.into(), WebGLActiveUniform { location, size, ty, texture_unit, sampler_initialized: Cell::new(false) });
	}

	return Box::new(WebGLShaderProgram { program, attribs, uniforms });
}

pub fn compile2(this: &mut WebGLGraphics, interface: &mut dyn crate::IShaderInterface, name: &str, defines: &[crate::ShaderDefine<'_>]) -> Box<dyn crate::ShaderProgram> {
	let vertex_source = crate::lang::compile(name, 0, crate::ShaderKind::Vertex, "300 es", "GLSL_ES", defines, interface);
	let fragment_source = crate::lang::compile(name, 0, crate::ShaderKind::Fragment, "300 es", "GLSL_ES", defines, interface);
	compile(this, &vertex_source, &fragment_source)
}
