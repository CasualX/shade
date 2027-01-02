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
	let mut max_samples = 0;
	gl_check!(gl::GetIntegerv(gl::MAX_SAMPLES, &mut max_samples));
	max_samples
}

fn depth_slot(texture: &dyn crate::Texture2D) -> GLenum {
	match texture.info().format {
		crate::TextureFormat::Depth24Stencil8 => gl::DEPTH_STENCIL_ATTACHMENT,
		_ => gl::DEPTH_ATTACHMENT,
	}
}

fn attachments<'a>(args: &'a crate::BeginArgs) -> impl Iterator<Item = (GLenum, &'a dyn crate::Texture2D, u8)> {
	let colors = args.color.iter().enumerate().map(|(i, &texture)| {
		(gl::COLOR_ATTACHMENT0 + i as GLenum, texture, args.levels.map_or(0, |levels| levels[i]))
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
		if matches!(slot, gl::DEPTH_ATTACHMENT | gl::DEPTH_STENCIL_ATTACHMENT) {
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
	let mut buffers = [gl::NONE; MAX_COLORS];
	for i in 0..colors {
		buffers[i] = gl::COLOR_ATTACHMENT0 + i as GLenum;
	}
	gl_check!(gl::DrawBuffers(colors.max(1) as GLsizei, buffers.as_ptr()));
	gl_check!(gl::ReadBuffer(buffers[0]));
}

fn check_framebuffer(allocated: bool) {
	if cfg!(debug_assertions) || allocated {
		let status = gl_check!(gl::CheckFramebufferStatus(gl::FRAMEBUFFER));
		assert_eq!(status, gl::FRAMEBUFFER_COMPLETE, "Incomplete framebuffer: 0x{status:X}");
	}
}

fn target_texture(texture: &dyn crate::Texture2D) -> &GlTexture2D {
	let texture: &dyn std::any::Any = texture;
	texture.downcast_ref().expect("Invalid render target for this backend")
}

impl CachedFramebuffer {
	fn bind(&mut self, state: &mut state::DrawState, colors: usize) {
		if self.fbo == 0 {
			gl_check!(gl::GenFramebuffers(1, &mut self.fbo));
			state.framebuffer_created(self.fbo);
			// New framebuffers already route output zero to COLOR_ATTACHMENT0.
			self.colors = 1;
		}
		state.bind_framebuffer(self.fbo);
		if self.colors as usize != colors {
			set_draw_buffers(colors);
			self.colors = colors as u8;
		}
	}

	fn destroy(self) {
		if self.fbo != 0 {
			gl_check!(gl::DeleteFramebuffers(1, &self.fbo));
		}
	}
}

impl GlTexture2D {
	fn bind_framebuffer(&self, state: &mut state::DrawState, slot: GLenum, level: u8, colors: usize) -> GLuint {
		let mut cache = self.framebuffer.get();
		let attach = cache.fbo == 0 || cache.level != level;
		cache.bind(state, colors);
		if attach {
			gl_check!(gl::FramebufferTexture2D(gl::FRAMEBUFFER, slot, gl::TEXTURE_2D, self.texture, level as GLint));
			cache.level = level;
		}
		self.framebuffer.set(cache);
		cache.fbo
	}

	// Blits need independent read and draw bindings. Only bind both for setup.
	fn blit_framebuffer(&self, state: &mut state::DrawState, slot: GLenum, level: u8, colors: usize) -> GLuint {
		let cache = self.framebuffer.get();
		if cache.fbo != 0 && cache.level == level && cache.colors as usize == colors {
			return cache.fbo;
		}
		let fbo = self.bind_framebuffer(state, slot, level, colors);
		check_framebuffer(cache.fbo == 0);
		fbo
	}

	fn bind_multisample_framebuffer(&self, state: &mut state::DrawState, slot: GLenum, buffer: GLuint, colors: usize) -> GLuint {
		let mut cache = self.msaa_framebuffer.get();
		let attach = cache.fbo == 0;
		cache.bind(state, colors);
		if attach {
			gl_check!(gl::FramebufferRenderbuffer(gl::FRAMEBUFFER, slot, gl::RENDERBUFFER, buffer));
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
			gl_check!(gl::GenRenderbuffers(1, &mut buffer));
		}
		gl_check!(gl::BindRenderbuffer(gl::RENDERBUFFER, buffer));
		gl_check!(gl::RenderbufferStorageMultisample(gl::RENDERBUFFER, samples as GLsizei, self.info.gl_format(), size.0, size.1));
		gl_check!(gl::BindRenderbuffer(gl::RENDERBUFFER, 0));
		self.msaa_renderbuffer.set(MultisampleRenderbuffer { buffer, level, samples });
		(buffer, true)
	}

	fn destroy_multisample_resources(&self) {
		self.msaa_framebuffer.take().destroy();
		let buffer = self.msaa_renderbuffer.take().buffer;
		if buffer != 0 {
			gl_check!(gl::DeleteRenderbuffers(1, &buffer));
		}
	}

	pub fn destroy_render_resources(&mut self) {
		self.framebuffer.take().destroy();
		self.destroy_multisample_resources();
	}
}

impl Target {
	pub fn bind(args: &crate::BeginArgs, max_samples: &mut Option<GLint>, state: &mut state::DrawState) -> Self {
		let size = validate(args);
		let colors = args.color.len();
		let mut textures = attachments(args);
		let (slot, owner, level) = textures.next().unwrap();
		let owner = target_texture(owner);
		let fbo = owner.bind_framebuffer(state, slot, level, colors);
		for (slot, texture, level) in textures {
			let texture = target_texture(texture);
			gl_check!(gl::FramebufferTexture2D(gl::FRAMEBUFFER, slot, gl::TEXTURE_2D, texture.texture, level as GLint));
		}
		check_framebuffer(false);
		let mut msaa_fbo = 0;
		if args.samples > 1 {
			let max_samples = *max_samples.get_or_insert_with(query_max_samples);
			assert!(max_samples > 1, "Multisampling unavailable");
			let samples = i32::from(args.samples).min(max_samples) as u8;
			let (buffer, mut allocated) = owner.multisample_renderbuffer(level, samples, size);
			msaa_fbo = owner.bind_multisample_framebuffer(state, slot, buffer, colors);
			for (slot, texture, level) in attachments(args).skip(1) {
				let (buffer, new) = target_texture(texture).multisample_renderbuffer(level, samples, size);
				allocated |= new;
				gl_check!(gl::FramebufferRenderbuffer(gl::FRAMEBUFFER, slot, gl::RENDERBUFFER, buffer));
			}
			check_framebuffer(allocated);
		}
		Self { fbo, size, colors, depth: args.depth.map(depth_slot), msaa_fbo }
	}

	pub fn draw_framebuffer(&self) -> GLuint {
		if self.msaa_fbo != 0 { self.msaa_fbo } else { self.fbo }
	}

	fn slots(&self) -> impl Iterator<Item = GLenum> {
		(0..self.colors).map(|i| gl::COLOR_ATTACHMENT0 + i as GLenum).chain(self.depth)
	}

	fn resolve(&self, state: &mut state::DrawState) {
		state.apply_scissor(None);
		state.bind_read_framebuffer(self.msaa_fbo);
		state.bind_draw_framebuffer(self.fbo);
		let (w, h) = self.size;
		for slot in self.slots() {
			let mask = match slot {
				gl::DEPTH_ATTACHMENT => gl::DEPTH_BUFFER_BIT,
				gl::DEPTH_STENCIL_ATTACHMENT => gl::DEPTH_BUFFER_BIT | gl::STENCIL_BUFFER_BIT,
				_ if self.colors == 1 => gl::COLOR_BUFFER_BIT,
				_ => {
					gl_check!(gl::ReadBuffer(slot));
					// OpenGL ES requires the draw buffer index to match its attachment.
					let i = (slot - gl::COLOR_ATTACHMENT0) as usize;
					let mut buffers = [gl::NONE; MAX_COLORS];
					buffers[i] = slot;
					gl_check!(gl::DrawBuffers(i as GLsizei + 1, buffers.as_ptr()));
					gl::COLOR_BUFFER_BIT
				},
			};
			gl_check!(gl::BlitFramebuffer(0, 0, w, h, 0, 0, w, h, mask, gl::NEAREST));
		}
		// Resolving each color separately changed the cached draw buffer mapping.
		if self.colors > 1 {
			set_draw_buffers(self.colors);
		}
		for slot in self.slots().skip(1) {
			gl_check!(gl::FramebufferRenderbuffer(gl::READ_FRAMEBUFFER, slot, gl::RENDERBUFFER, 0));
		}
	}

	pub fn finish(self, state: &mut state::DrawState) {
		if self.msaa_fbo != 0 {
			self.resolve(state);
		}
		else if self.slots().nth(1).is_some() {
			// A copy may have left its destination bound. Resolve binds self.fbo itself.
			state.bind_draw_framebuffer(self.fbo);
		}
		// Keep only the primary attachment on each framebuffer between passes.
		for slot in self.slots().skip(1) {
			gl_check!(gl::FramebufferTexture2D(gl::DRAW_FRAMEBUFFER, slot, gl::TEXTURE_2D, 0, 0));
		}
	}
}

pub fn copy(this: &mut GlGraphics, args: &crate::CopyArgs) {
	let src_info = args.src_texture.info();
	let dst_info = args.dst_texture.info();
	assert!(src_info.props.usage.has(crate::TextureUsage::COPY_SRC), "Source texture requires COPY_SRC usage");
	assert!(dst_info.props.usage.has(crate::TextureUsage::COPY_DST), "Destination texture requires COPY_DST usage");
	assert_eq!(src_info.format, dst_info.format, "Texture copy requires matching formats");
	assert!(args.src_level < src_info.props.mip_levels, "Invalid source mip level");
	assert!(args.dst_level < dst_info.props.mip_levels, "Invalid destination mip level");
	assert!(args.src_texture != args.dst_texture, "Texture copy requires distinct textures");

	let s = args.src_rect.unwrap_or_else(|| {
		let (width, height, _) = src_info.mip_size(args.src_level);
		cvmath::Rect(0, 0, width, height)
	});
	let d = cvmath::Rect(args.dst_offset.x, args.dst_offset.y, s.width, s.height);

	let src = target_texture(args.src_texture);
	let dst = target_texture(args.dst_texture);

	let (slot, mask, colors) = match src.info.format {
		crate::TextureFormat::Depth24Stencil8 => (gl::DEPTH_STENCIL_ATTACHMENT, gl::DEPTH_BUFFER_BIT | gl::STENCIL_BUFFER_BIT, 0),
		format if format.is_depth() => (gl::DEPTH_ATTACHMENT, gl::DEPTH_BUFFER_BIT, 0),
		_ => (gl::COLOR_ATTACHMENT0, gl::COLOR_BUFFER_BIT, 1),
	};

	let state = &mut this.draw_state;
	let read = src.blit_framebuffer(state, slot, args.src_level, colors);
	let draw = dst.blit_framebuffer(state, slot, args.dst_level, colors);
	state.bind_read_framebuffer(read);
	state.bind_draw_framebuffer(draw);
	state.apply_scissor(None);
	gl_check!(gl::BlitFramebuffer(s.x, s.y, s.right(), s.bottom(), d.x, d.y, d.right(), d.bottom(), mask, gl::NEAREST));
}

#[cfg(not(target_os = "android"))]
pub fn bind_color_target(state: &mut state::DrawState, texture: &dyn crate::Texture2D) {
	let read = target_texture(texture).blit_framebuffer(state, gl::COLOR_ATTACHMENT0, 0, 1);
	state.bind_read_framebuffer(read);
}
