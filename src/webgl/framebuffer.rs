//! Texture-owned framebuffer caches, attachment binding and multisample resolves.

use super::*;

const MAX_COLORS: usize = 16;

// The first attachment owns both framebuffers. All other attachments are
// borrowed only until the end of the pass.
#[derive(Copy, Clone, Default)]
pub struct CachedFramebuffer {
	fbo: GLuint,
	level: u8,
	colors: u8,
}

#[derive(Copy, Clone, Default)]
pub struct MultisampleRenderbuffer {
	buffer: GLuint,
	level: u8,
	samples: u8,
}

pub struct Target {
	fbo: GLuint,
	size: (i32, i32),
	colors: usize,
	depth: Option<GLenum>,
	msaa_fbo: GLuint,
}

fn query_max_samples() -> GLint {
	unsafe { api::getParameterInt(api::MAX_SAMPLES) }
}

fn depth_slot(texture: &dyn crate::Texture2D) -> GLenum {
	match texture.info().format {
		crate::TextureFormat::Depth24Stencil8 => api::DEPTH_STENCIL_ATTACHMENT,
		_ => api::DEPTH_ATTACHMENT,
	}
}

fn attachments<'a>(args: &'a crate::BeginArgs) -> impl Iterator<Item = (GLenum, &'a dyn crate::Texture2D, u8)> {
	let colors = args.color.iter().enumerate().map(|(i, &texture)| {
		(api::COLOR_ATTACHMENT0 + i as GLenum, texture, args.levels.map_or(0, |levels| levels[i]))
	});
	colors.chain(args.depth.map(|texture| (depth_slot(texture), texture, 0)))
}

fn validate(args: &crate::BeginArgs) -> (i32, i32) {
	assert!(args.color.len() <= MAX_COLORS, "Too many color attachments");
	if let Some(levels) = args.levels {
		assert_eq!(levels.len(), args.color.len(), "Expected one mip level per color attachment");
	}
	let mut size = None;
	for (slot, texture, level) in attachments(args) {
		let info = texture.info();
		if matches!(slot, api::DEPTH_ATTACHMENT | api::DEPTH_STENCIL_ATTACHMENT) {
			assert!(info.format.is_depth() && info.props.usage.has(crate::TextureUsage::DEPTH_STENCIL_TARGET), "Invalid depth target");
		}
		else {
			assert!(!info.format.is_depth() && info.props.usage.has(crate::TextureUsage::COLOR_TARGET), "Invalid color target");
		}
		assert!(level < info.props.mip_levels, "Invalid attachment mip level");
		let (width, height, _) = info.mip_size(level);
		let dims = (width, height);
		assert_eq!(*size.get_or_insert(dims), dims, "Attachment sizes must match");
	}
	size.expect("Render pass requires at least one attachment")
}

fn set_draw_buffers(colors: usize) {
	let mut buffers = [api::NONE; MAX_COLORS];
	for i in 0..colors {
		buffers[i] = api::COLOR_ATTACHMENT0 + i as GLenum;
	}
	unsafe { api::drawBuffers(colors.max(1) as GLsizei, buffers.as_ptr()) };
	unsafe { api::readBuffer(buffers[0]) };
}

fn check_framebuffer(allocated: bool) {
	// Avoid a synchronous browser query on every pass in release builds.
	if cfg!(debug_assertions) || allocated {
		let status = unsafe { api::checkFramebufferStatus(api::FRAMEBUFFER) };
		assert_eq!(status, api::FRAMEBUFFER_COMPLETE, "Incomplete framebuffer: 0x{status:X}");
	}
}

fn target_texture(texture: &dyn crate::Texture2D) -> &WebGLTexture2D {
	let texture: &dyn std::any::Any = texture;
	texture.downcast_ref().expect("Invalid render target for this backend")
}

impl CachedFramebuffer {
	fn bind(&mut self, colors: usize) {
		if self.fbo == 0 {
			self.fbo = unsafe { api::createFramebuffer() };
			// New framebuffers already route output zero to COLOR_ATTACHMENT0.
			self.colors = 1;
		}
		unsafe { api::bindFramebuffer(api::FRAMEBUFFER, self.fbo) };
		if self.colors as usize != colors {
			set_draw_buffers(colors);
			self.colors = colors as u8;
		}
	}

	fn destroy(self) {
		if self.fbo != 0 {
			unsafe { api::deleteFramebuffer(self.fbo) };
		}
	}
}

impl WebGLTexture2D {
	fn bind_framebuffer(&self, slot: GLenum, level: u8, colors: usize) -> GLuint {
		let mut cache = self.framebuffer.get();
		let attach = cache.fbo == 0 || cache.level != level;
		cache.bind(colors);
		if attach {
			unsafe { api::framebufferTexture2D(api::FRAMEBUFFER, slot, api::TEXTURE_2D, self.texture, level as GLint) };
			cache.level = level;
		}
		self.framebuffer.set(cache);
		cache.fbo
	}

	fn bind_multisample_framebuffer(&self, slot: GLenum, buffer: GLuint, colors: usize) -> GLuint {
		let mut cache = self.msaa_framebuffer.get();
		let attach = cache.fbo == 0;
		cache.bind(colors);
		if attach {
			unsafe { api::framebufferRenderbuffer(api::FRAMEBUFFER, slot, api::RENDERBUFFER, buffer) };
		}
		self.msaa_framebuffer.set(cache);
		cache.fbo
	}

	fn multisample_renderbuffer(&self, level: u8, samples: u8, size: (i32, i32)) -> (GLuint, bool) {
		// On radeonsi a reused D24S8 renderbuffer can lose a repeated nonzero stencil clear.
		if self.info.format == crate::TextureFormat::Depth24Stencil8 {
			self.destroy_multisample_resources();
		}
		let cached = self.msaa_renderbuffer.get();
		if cached.samples == samples && cached.level == level {
			return (cached.buffer, false);
		}

		// Resize in place so the owner's framebuffer stays attached even if
		// this texture changes sample count or mip level as a secondary target.
		let mut buffer = cached.buffer;
		if buffer == 0 {
			buffer = unsafe { api::createRenderbuffer() };
		}
		unsafe { api::bindRenderbuffer(api::RENDERBUFFER, buffer) };
		unsafe { api::renderbufferStorageMultisample(api::RENDERBUFFER, samples as GLsizei, self.internal_format(), size.0, size.1) };
		unsafe { api::bindRenderbuffer(api::RENDERBUFFER, 0) };
		self.msaa_renderbuffer.set(MultisampleRenderbuffer { buffer, level, samples });
		(buffer, true)
	}

	fn destroy_multisample_resources(&self) {
		self.msaa_framebuffer.take().destroy();
		let buffer = self.msaa_renderbuffer.take().buffer;
		if buffer != 0 {
			unsafe { api::deleteRenderbuffer(buffer) };
		}
	}

	pub fn destroy_render_resources(&mut self) {
		self.framebuffer.take().destroy();
		self.destroy_multisample_resources();
	}
}

impl Target {
	pub fn bind(args: &crate::BeginArgs, max_samples: &mut Option<GLint>) -> Self {
		let size = validate(args);
		let colors = args.color.len();
		let mut textures = attachments(args);
		let (slot, owner, level) = textures.next().unwrap();
		let owner = target_texture(owner);
		let fbo = owner.bind_framebuffer(slot, level, colors);
		for (slot, texture, level) in textures {
			let texture = target_texture(texture);
			unsafe { api::framebufferTexture2D(api::FRAMEBUFFER, slot, api::TEXTURE_2D, texture.texture, level as GLint) };
		}
		check_framebuffer(false);
		let mut msaa_fbo = 0;
		if args.samples > 1 {
			let max_samples = *max_samples.get_or_insert_with(query_max_samples);
			assert!(max_samples > 1, "Multisampling unavailable");
			let samples = i32::from(args.samples).min(max_samples) as u8;
			let (buffer, mut allocated) = owner.multisample_renderbuffer(level, samples, size);
			msaa_fbo = owner.bind_multisample_framebuffer(slot, buffer, colors);
			for (slot, texture, level) in attachments(args).skip(1) {
				let (buffer, new) = target_texture(texture).multisample_renderbuffer(level, samples, size);
				allocated |= new;
				unsafe { api::framebufferRenderbuffer(api::FRAMEBUFFER, slot, api::RENDERBUFFER, buffer) };
			}
			check_framebuffer(allocated);
		}
		Self { fbo, size, colors, depth: args.depth.map(depth_slot), msaa_fbo }
	}

	fn slots(&self) -> impl Iterator<Item = GLenum> {
		(0..self.colors).map(|i| api::COLOR_ATTACHMENT0 + i as GLenum).chain(self.depth)
	}

	fn resolve(&self) {
		unsafe { api::disable(api::SCISSOR_TEST) };
		unsafe { api::bindFramebuffer(api::READ_FRAMEBUFFER, self.msaa_fbo) };
		unsafe { api::bindFramebuffer(api::DRAW_FRAMEBUFFER, self.fbo) };
		let (w, h) = self.size;
		for slot in self.slots() {
			let mask = match slot {
				api::DEPTH_ATTACHMENT => api::DEPTH_BUFFER_BIT,
				api::DEPTH_STENCIL_ATTACHMENT => api::DEPTH_BUFFER_BIT | api::STENCIL_BUFFER_BIT,
				_ if self.colors == 1 => api::COLOR_BUFFER_BIT,
				_ => {
					unsafe { api::readBuffer(slot) };
					// WebGL only permits COLOR_ATTACHMENTi at draw buffer index i.
					let i = (slot - api::COLOR_ATTACHMENT0) as usize;
					let mut buffers = [api::NONE; MAX_COLORS];
					buffers[i] = slot;
					unsafe { api::drawBuffers(i as GLsizei + 1, buffers.as_ptr()) };
					api::COLOR_BUFFER_BIT
				},
			};
			unsafe { api::blitFramebuffer(0, 0, w, h, 0, 0, w, h, mask, api::NEAREST) };
		}
		// Resolving each color separately changed the cached draw buffer mapping.
		if self.colors > 1 {
			set_draw_buffers(self.colors);
		}
		for slot in self.slots().skip(1) {
			unsafe { api::framebufferRenderbuffer(api::READ_FRAMEBUFFER, slot, api::RENDERBUFFER, 0) };
		}
	}

	pub fn finish(self) {
		if self.msaa_fbo != 0 {
			self.resolve();
		}
		// Keep only the primary attachment on each framebuffer between passes.
		for slot in self.slots().skip(1) {
			unsafe { api::framebufferTexture2D(api::DRAW_FRAMEBUFFER, slot, api::TEXTURE_2D, 0, 0) };
		}
		unsafe { api::bindFramebuffer(api::FRAMEBUFFER, 0) };
	}
}
