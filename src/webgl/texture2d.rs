use super::*;

impl crate::Texture2DInfo {
	pub(super) fn webgl_format(&self) -> GLenum {
		WebGLTextureFormat::get(self).internalformat
	}
}

struct WebGLTextureFormat {
	internalformat: GLenum,
	format: GLenum,
	type_: GLenum,
	align: GLint,
}

impl WebGLTextureFormat {
	fn get(info: &crate::Texture2DInfo) -> WebGLTextureFormat {
		let (internalformat, format, type_, align) = match info.format {
			crate::TextureFormat::RGBA8 => (api::RGBA8, api::RGBA, api::UNSIGNED_BYTE, 1),
			crate::TextureFormat::RGB8 => (api::RGB8, api::RGB, api::UNSIGNED_BYTE, 1),
			crate::TextureFormat::RG8 => (api::RG8, api::RG, api::UNSIGNED_BYTE, 1),
			crate::TextureFormat::R8 => (api::R8, api::RED, api::UNSIGNED_BYTE, 1),
			crate::TextureFormat::RGBA32F => (api::RGBA32F, api::RGBA, api::FLOAT, 4),
			crate::TextureFormat::RGB32F => (api::RGB32F, api::RGB, api::FLOAT, 4),
			crate::TextureFormat::RG32F => (api::RG32F, api::RG, api::FLOAT, 4),
			crate::TextureFormat::R32F => (api::R32F, api::RED, api::FLOAT, 4),
			crate::TextureFormat::SRGBA8 => (api::SRGB8_ALPHA8, api::RGBA, api::UNSIGNED_BYTE, 1),
			crate::TextureFormat::SRGB8 => {
				// SRGB8 is filterable but not color-renderable in WebGL 2. Mipmap
				// generation and framebuffer access both require a renderable format.
				if info.props.mip_levels > 1 || info.props.usage.has(crate::TextureUsage::COLOR_TARGET | crate::TextureUsage::READBACK) {
					(api::SRGB8_ALPHA8, api::RGBA, api::UNSIGNED_BYTE, 1)
				}
				else {
					(api::SRGB8, api::RGB, api::UNSIGNED_BYTE, 1)
				}
			}
			crate::TextureFormat::Depth16 => (api::DEPTH_COMPONENT16, api::DEPTH_COMPONENT, api::UNSIGNED_SHORT, 2),
			crate::TextureFormat::Depth24 => (api::DEPTH_COMPONENT24, api::DEPTH_COMPONENT, api::UNSIGNED_INT, 4),
			crate::TextureFormat::Depth32F => (api::DEPTH_COMPONENT32F, api::DEPTH_COMPONENT, api::FLOAT, 4),
			crate::TextureFormat::Depth24Stencil8 => (api::DEPTH24_STENCIL8, api::DEPTH_STENCIL, api::UNSIGNED_INT_24_8, 4),
		};
		WebGLTextureFormat { internalformat, format, type_, align }
	}
}

pub fn create(_this: &mut WebGLGraphics, info: &crate::Texture2DInfo) -> Box<dyn crate::Texture2D> {
	let texture = unsafe { api::createTexture() };
	unsafe { api::bindTexture(api::TEXTURE_2D, texture) };
	unsafe { api::texParameteri(api::TEXTURE_2D, api::TEXTURE_WRAP_S, gl_texture_wrap(info.props.wrap_u)) };
	unsafe { api::texParameteri(api::TEXTURE_2D, api::TEXTURE_WRAP_T, gl_texture_wrap(info.props.wrap_v)) };
	unsafe { api::texParameteri(api::TEXTURE_2D, api::TEXTURE_MAG_FILTER, gl_texture_filter_mag(info.props.filter_mag)) };
	unsafe { api::texParameteri(api::TEXTURE_2D, api::TEXTURE_MIN_FILTER, gl_texture_filter_min(&info.props)) };
	if let Some(compare) = info.props.compare {
		unsafe { api::texParameteri(api::TEXTURE_2D, api::TEXTURE_COMPARE_MODE, api::COMPARE_REF_TO_TEXTURE as GLint) };
		unsafe { api::texParameteri(api::TEXTURE_2D, api::TEXTURE_COMPARE_FUNC, gl_depth_func(compare) as GLint) };
	}
	else {
		unsafe { api::texParameteri(api::TEXTURE_2D, api::TEXTURE_COMPARE_MODE, api::NONE as GLint) };
	}
	let WebGLTextureFormat { internalformat, .. } = WebGLTextureFormat::get(info);
	unsafe { api::texStorage2D(api::TEXTURE_2D, info.props.mip_levels as GLsizei, internalformat, info.width, info.height) };
	unsafe { api::bindTexture(api::TEXTURE_2D, 0) };
	return Box::new(WebGLTexture2D { texture, info: *info });
}

pub fn generate_mipmap(_this: &mut WebGLGraphics, texture: &mut dyn crate::Texture2D) {
	let texture = objects::texture2d_mut(texture);
	if texture.info.props.mip_levels == 1 {
		return;
	}
	unsafe { api::bindTexture(api::TEXTURE_2D, texture.texture) };
	unsafe { api::generateMipmap(api::TEXTURE_2D) };
	unsafe { api::bindTexture(api::TEXTURE_2D, 0) };
}

pub fn update(_this: &mut WebGLGraphics, texture: &mut dyn crate::Texture2D, info: &crate::Texture2DInfo) {
	let texture = objects::texture2d_mut(texture);

	// Short-circuit if no changes.
	if &texture.info == info {
		return;
	}

	let WebGLTextureFormat { internalformat, .. } = WebGLTextureFormat::get(info);
	let realloc = texture.info.width != info.width ||
		texture.info.height != info.height ||
		texture.info.format != info.format ||
		WebGLTextureFormat::get(&texture.info).internalformat != internalformat ||
		texture.info.props.mip_levels != info.props.mip_levels;

	// With TexStorage2D, the texture storage is immutable. Any change to
	// format/size/mip count requires creating a new GL texture object.
	if realloc {
		unsafe { api::deleteTexture(texture.texture) };
		texture.texture = unsafe { api::createTexture() };
	}

	unsafe { api::bindTexture(api::TEXTURE_2D, texture.texture) };
	if realloc {
		unsafe { api::texStorage2D(api::TEXTURE_2D, info.props.mip_levels as GLsizei, internalformat, info.width, info.height) };
	}
	unsafe { api::texParameteri(api::TEXTURE_2D, api::TEXTURE_WRAP_S, gl_texture_wrap(info.props.wrap_u)) };
	unsafe { api::texParameteri(api::TEXTURE_2D, api::TEXTURE_WRAP_T, gl_texture_wrap(info.props.wrap_v)) };
	unsafe { api::texParameteri(api::TEXTURE_2D, api::TEXTURE_MAG_FILTER, gl_texture_filter_mag(info.props.filter_mag)) };
	unsafe { api::texParameteri(api::TEXTURE_2D, api::TEXTURE_MIN_FILTER, gl_texture_filter_min(&info.props)) };
	if let Some(compare) = info.props.compare {
		unsafe { api::texParameteri(api::TEXTURE_2D, api::TEXTURE_COMPARE_MODE, api::COMPARE_REF_TO_TEXTURE as GLint) };
		unsafe { api::texParameteri(api::TEXTURE_2D, api::TEXTURE_COMPARE_FUNC, gl_depth_func(compare) as GLint) };
	}
	else {
		unsafe { api::texParameteri(api::TEXTURE_2D, api::TEXTURE_COMPARE_MODE, api::NONE as GLint) };
	}

	unsafe { api::bindTexture(api::TEXTURE_2D, 0) };
	texture.info = *info;
}

pub fn write(this: &mut WebGLGraphics, texture: &mut dyn crate::Texture2D, level: u8, data: &[u8]) {
	let texture = objects::texture2d_mut(texture);
	assert!(level < texture.info.props.mip_levels, "Invalid mip level {}", level);
	assert!(texture.info.props.usage.has(crate::TextureUsage::WRITE), "Texture was not created with WRITE usage");
	unsafe { api::bindTexture(api::TEXTURE_2D, texture.texture) };
	let WebGLTextureFormat { format, type_, align, .. } = WebGLTextureFormat::get(&texture.info);
	let (w, h, expected_size) = texture.info.mip_size(level);
	assert_eq!(data.len(), expected_size, "Data size does not match texture mip dimensions");
	let rgba;
	let data = if texture.info.format == crate::TextureFormat::SRGB8 && format == api::RGBA {
		rgba = data.chunks_exact(3).flat_map(|rgb| [rgb[0], rgb[1], rgb[2], 255]).collect::<Vec<_>>();
		&rgba[..]
	}
	else {
		data
	};
	this.metrics.bytes_uploaded = usize::wrapping_add(this.metrics.bytes_uploaded, data.len());
	unsafe { api::pixelStorei(api::UNPACK_ALIGNMENT, align) };
	unsafe { api::texSubImage2D(api::TEXTURE_2D, level as GLint, 0, 0, w, h, format, type_, data.as_ptr(), data.len()) };
	unsafe { api::bindTexture(api::TEXTURE_2D, 0) };
}

pub fn read_into(this: &mut WebGLGraphics, texture: &dyn crate::Texture2D, level: u8, data: &mut [u8]) {
	let texture = objects::texture2d(this, texture);
	let texture_id = texture.texture;
	let info = *texture.info;
	assert!(level < info.props.mip_levels, "Invalid mip level {}", level);
	assert!(info.props.usage.has(crate::TextureUsage::READBACK), "Texture was not created with READBACK usage");
	this.metrics.bytes_downloaded = usize::wrapping_add(this.metrics.bytes_downloaded, data.len());

	let fbo = unsafe { api::createFramebuffer() };
	unsafe { api::bindFramebuffer(api::FRAMEBUFFER, fbo) };

	let is_depth = info.format.is_depth();
	if is_depth {
		if info.format == crate::TextureFormat::Depth24Stencil8 {
			unsafe { api::framebufferTexture2D(api::FRAMEBUFFER, api::DEPTH_STENCIL_ATTACHMENT, api::TEXTURE_2D, texture_id, level as GLint) };
		}
		else {
			unsafe { api::framebufferTexture2D(api::FRAMEBUFFER, api::DEPTH_ATTACHMENT, api::TEXTURE_2D, texture_id, level as GLint) };
		}
		let draw_none = [api::NONE as GLenum];
		unsafe { api::drawBuffers(draw_none.len() as i32, draw_none.as_ptr()) };
		unsafe { api::readBuffer(api::NONE) };
	}
	else {
		unsafe { api::framebufferTexture2D(api::FRAMEBUFFER, api::COLOR_ATTACHMENT0, api::TEXTURE_2D, texture_id, level as GLint) };
		let draw_buffers = [api::COLOR_ATTACHMENT0 as GLenum];
		unsafe { api::drawBuffers(draw_buffers.len() as i32, draw_buffers.as_ptr()) };
		unsafe { api::readBuffer(api::COLOR_ATTACHMENT0) };
	}

	#[cfg(debug_assertions)] {
		let status = unsafe { api::checkFramebufferStatus(api::FRAMEBUFFER) };
		if status != api::FRAMEBUFFER_COMPLETE {
			panic!("Readback framebuffer is incomplete: status = 0x{:X}", status);
		}
	}

	let WebGLTextureFormat { format, type_, align, .. } = WebGLTextureFormat::get(&info);
	let (w, h, expected_size) = info.mip_size(level);
	assert_eq!(data.len(), expected_size, "Data size does not match texture mip dimensions");
	unsafe { api::pixelStorei(api::PACK_ALIGNMENT, align) };
	if info.format == crate::TextureFormat::SRGB8 && format == api::RGBA {
		let mut rgba = vec![0u8; data.len() / 3 * 4];
		unsafe { api::readPixels(0, 0, w, h, format, type_, rgba.as_mut_ptr(), rgba.len()) };
		for (dest, src) in data.chunks_exact_mut(3).zip(rgba.chunks_exact(4)) {
			dest.copy_from_slice(&src[..3]);
		}
	}
	else {
		unsafe { api::readPixels(0, 0, w, h, format, type_, data.as_mut_ptr(), data.len()) };
	}

	unsafe { api::bindFramebuffer(api::FRAMEBUFFER, 0) };
	unsafe { api::deleteFramebuffer(fbo) };
}
