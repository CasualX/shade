use super::*;
use crate::{BeginArgs, Texture2D, TextureFormat, TextureUsage};

const MAX_COLORS: usize = 16;

#[derive(Default)]
pub(super) struct Framebuffers {
	target: Option<GLuint>,
	resolve: bool,
	msaa: Option<Multisample>,
}

// Only the temporary target FBO references the caller's textures. The
// multisample FBO owns its renderbuffers and can survive intervening passes.
struct Multisample {
	fbo: GLuint,
	size: (i32, i32),
	requested: u8,
	buffers: Vec<(GLenum, TextureFormat, GLuint)>,
}

fn attachments<'a>(args: &'a BeginArgs) -> impl Iterator<Item = (GLenum, &'a dyn Texture2D, u8)> {
	let colors = args.color.iter().enumerate().map(|(i, &texture)| {
		(api::COLOR_ATTACHMENT0 + i as GLenum, texture, args.levels.map_or(0, |levels| levels[i]))
	});
	colors.chain(args.depth.map(|texture| {
		let slot = match texture.info().format {
			TextureFormat::Depth24Stencil8 => api::DEPTH_STENCIL_ATTACHMENT,
			_ => api::DEPTH_ATTACHMENT,
		};
		(slot, texture, 0)
	}))
}

fn validate(args: &BeginArgs) -> (i32, i32) {
	assert!(args.color.len() <= MAX_COLORS, "Too many color attachments");
	if let Some(levels) = args.levels {
		assert_eq!(levels.len(), args.color.len(), "Expected one mip level per color attachment");
	}
	let mut size = None;
	for (slot, texture, level) in attachments(args) {
		let info = texture.info();
		if matches!(slot, api::DEPTH_ATTACHMENT | api::DEPTH_STENCIL_ATTACHMENT) {
			assert!(info.format.is_depth() && info.props.usage.has(TextureUsage::DEPTH_STENCIL_TARGET), "Invalid depth target");
		}
		else {
			assert!(!info.format.is_depth() && info.props.usage.has(TextureUsage::COLOR_TARGET), "Invalid color target");
		}
		assert!(level < info.props.mip_levels, "Invalid attachment mip level");
		let (width, height, _) = info.mip_size(level);
		let dims = (width, height);
		assert_eq!(*size.get_or_insert(dims), dims, "Attachment sizes must match");
	}
	size.expect("Render pass requires at least one attachment")
}

fn finish_attachments(colors: usize, multisampled: bool) {
	let mut buffers = [api::NONE; MAX_COLORS];
	for i in 0..colors {
		buffers[i] = api::COLOR_ATTACHMENT0 + i as GLenum;
	}
	unsafe { api::drawBuffers(colors.max(1) as GLsizei, buffers.as_ptr()) };
	unsafe { api::readBuffer(buffers[0]) };
	// Avoid a synchronous browser query on every pass in release builds.
	if cfg!(debug_assertions) || multisampled {
		let status = unsafe { api::checkFramebufferStatus(api::FRAMEBUFFER) };
		assert_eq!(status, api::FRAMEBUFFER_COMPLETE, "Incomplete framebuffer: 0x{status:X}");
	}
}

impl Multisample {
	fn matches(&self, args: &BeginArgs, size: (i32, i32)) -> bool {
		// On radeonsi a reused D24S8 renderbuffer can lose a repeated nonzero stencil clear.
		if args.depth.is_some_and(|tex| tex.info().format == TextureFormat::Depth24Stencil8) {
			return false;
		}
		self.size == size && self.requested == args.samples &&
			self.buffers.iter().map(|&(slot, format, _)| (slot, format))
				.eq(attachments(args).map(|(slot, tex, _)| (slot, tex.info().format)))
	}

	fn new(args: &BeginArgs, size: (i32, i32)) -> Self {
		let max_samples = unsafe { api::getParameterInt(api::MAX_SAMPLES) };
		let samples = i32::from(args.samples).min(max_samples);
		assert!(samples > 1, "Multisampling unavailable");

		let fbo = unsafe { api::createFramebuffer() };
		unsafe { api::bindFramebuffer(api::FRAMEBUFFER, fbo) };
		let mut buffers = Vec::new();
		for (slot, texture, _) in attachments(args) {
			let format = texture.info().webgl_format();
			let buffer = unsafe { api::createRenderbuffer() };
			unsafe { api::bindRenderbuffer(api::RENDERBUFFER, buffer) };
			unsafe { api::renderbufferStorageMultisample(api::RENDERBUFFER, samples, format, size.0, size.1) };
			unsafe { api::framebufferRenderbuffer(api::FRAMEBUFFER, slot, api::RENDERBUFFER, buffer) };
			buffers.push((slot, texture.info().format, buffer));
		}
		unsafe { api::bindRenderbuffer(api::RENDERBUFFER, 0) };
		finish_attachments(args.color.len(), true);
		Self { fbo, size, requested: args.samples, buffers }
	}

	fn resolve(&self, target: GLuint) {
		unsafe { api::disable(api::SCISSOR_TEST) };
		unsafe { api::bindFramebuffer(api::READ_FRAMEBUFFER, self.fbo) };
		unsafe { api::bindFramebuffer(api::DRAW_FRAMEBUFFER, target) };
		let (w, h) = self.size;
		for &(slot, _, _) in &self.buffers {
			let mask = match slot {
				api::DEPTH_ATTACHMENT => api::DEPTH_BUFFER_BIT,
				api::DEPTH_STENCIL_ATTACHMENT => api::DEPTH_BUFFER_BIT | api::STENCIL_BUFFER_BIT,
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
	}

	fn destroy(self) {
		unsafe { api::deleteFramebuffer(self.fbo) };
		for (_, _, buffer) in self.buffers {
			unsafe { api::deleteRenderbuffer(buffer) };
		}
	}
}

fn gl_viewport(viewport: &cvmath::Bounds2<i32>) {
	unsafe { api::viewport(viewport.mins.x, viewport.mins.y, viewport.width(), viewport.height()) };
}

pub(super) fn begin(this: &mut WebGLGraphics, args: &BeginArgs) {
	assert!(!this.drawing, "Render pass already active");
	this.draw_begin = unsafe { api::now() };
	let size = validate(args);
	let target = unsafe { api::createFramebuffer() };
	this.framebuffers.target = Some(target);
	unsafe { api::bindFramebuffer(api::FRAMEBUFFER, target) };
	for (slot, texture, level) in attachments(args) {
		let texture = objects::texture2d(this, texture);
		unsafe { api::framebufferTexture2D(api::FRAMEBUFFER, slot, api::TEXTURE_2D, texture.texture, level as GLint) };
	}
	finish_attachments(args.color.len(), false);

	let state = &mut this.framebuffers;
	state.resolve = args.samples > 1;
	if state.resolve {
		if let Some(msaa) = &state.msaa && msaa.matches(args, size) {
			unsafe { api::bindFramebuffer(api::FRAMEBUFFER, msaa.fbo) };
		}
		else {
			if let Some(old) = state.msaa.take() {
				old.destroy();
			}
			state.msaa = Some(Multisample::new(args, size));
		}
	}
	gl_viewport(&args.viewport);
	this.drawing = true;
}

pub(super) fn end(this: &mut WebGLGraphics) {
	this.draw_state.finish();
	let state = &mut this.framebuffers;
	let target = state.target.take().expect("No active render pass");
	if state.resolve {
		state.msaa.as_ref().unwrap().resolve(target);
	}
	unsafe { api::bindFramebuffer(api::FRAMEBUFFER, 0) };
	unsafe { api::deleteFramebuffer(target) };
	let end_ms = unsafe { api::now() };
	let elapsed_ms = (end_ms - this.draw_begin).max(0.0);
	this.metrics.draw_duration += time::Duration::from_secs_f64(elapsed_ms / 1000.0);
	this.drawing = false;
}

impl Framebuffers {
	pub(super) fn destroy(&mut self) {
		if let Some(target) = self.target.take() {
			unsafe { api::deleteFramebuffer(target) };
		}
		if let Some(msaa) = self.msaa.take() {
			msaa.destroy();
		}
	}
}

fn validate_present(texture: &dyn Texture2D) {
	let info = texture.info();
	assert!(!info.format.is_depth() && info.props.usage.all(TextureUsage::SAMPLED | TextureUsage::COLOR_TARGET),
		"Present requires a sampled color target");
}

pub(super) struct Presenter {
	quad: crate::d2::PostProcessQuad,
	shader: Box<dyn crate::ShaderProgram>,
}

pub(super) fn present(this: &mut WebGLGraphics, texture: &dyn Texture2D, viewport: cvmath::Bounds2<i32>) {
	use crate::IGraphics;
	assert!(!this.drawing, "Cannot present during a render pass");
	validate_present(texture);
	let presenter = this.presenter.take().unwrap_or_else(|| {
		let mut source = crate::shader_interface!(files { "present.glsl" => include_str!("../shaders/present.glsl") });
		Presenter {
			quad: crate::d2::PostProcessQuad::create(this),
			shader: this.shader_compile(&mut source, "present.glsl", &[]),
		}
	});
	unsafe { api::bindFramebuffer(api::FRAMEBUFFER, 0) };
	gl_viewport(&viewport);
	this.drawing = true;
	presenter.quad.draw_to(this, &*presenter.shader, crate::BlendMode::Solid, &[
		&crate::shaders::PostProcessCopyUniforms { texture },
	]);
	this.draw_state.finish();
	this.drawing = false;
	this.presenter = Some(presenter);
}
