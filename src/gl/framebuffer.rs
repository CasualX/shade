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
		(gl::COLOR_ATTACHMENT0 + i as GLenum, texture, args.levels.map_or(0, |levels| levels[i]))
	});
	colors.chain(args.depth.map(|texture| {
		let slot = match texture.info().format {
			TextureFormat::Depth24Stencil8 => gl::DEPTH_STENCIL_ATTACHMENT,
			_ => gl::DEPTH_ATTACHMENT,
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
		if matches!(slot, gl::DEPTH_ATTACHMENT | gl::DEPTH_STENCIL_ATTACHMENT) {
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
	let mut buffers = [gl::NONE; MAX_COLORS];
	for i in 0..colors {
		buffers[i] = gl::COLOR_ATTACHMENT0 + i as GLenum;
	}
	gl_check!(gl::DrawBuffers(colors.max(1) as GLsizei, buffers.as_ptr()));
	gl_check!(gl::ReadBuffer(buffers[0]));
	if cfg!(debug_assertions) || multisampled {
		let status = gl_check!(gl::CheckFramebufferStatus(gl::FRAMEBUFFER));
		assert_eq!(status, gl::FRAMEBUFFER_COMPLETE, "Incomplete framebuffer: 0x{status:X}");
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
		let mut max_samples = 0;
		gl_check!(gl::GetIntegerv(gl::MAX_SAMPLES, &mut max_samples));
		let samples = i32::from(args.samples).min(max_samples);
		assert!(samples > 1, "Multisampling unavailable");

		let mut fbo = 0;
		gl_check!(gl::GenFramebuffers(1, &mut fbo));
		gl_check!(gl::BindFramebuffer(gl::FRAMEBUFFER, fbo));
		let mut buffers = Vec::new();
		for (slot, texture, _) in attachments(args) {
			let format = texture.info().gl_format();
			let mut buffer = 0;
			gl_check!(gl::GenRenderbuffers(1, &mut buffer));
			gl_check!(gl::BindRenderbuffer(gl::RENDERBUFFER, buffer));
			gl_check!(gl::RenderbufferStorageMultisample(gl::RENDERBUFFER, samples, format, size.0, size.1));
			gl_check!(gl::FramebufferRenderbuffer(gl::FRAMEBUFFER, slot, gl::RENDERBUFFER, buffer));
			buffers.push((slot, texture.info().format, buffer));
		}
		gl_check!(gl::BindRenderbuffer(gl::RENDERBUFFER, 0));
		finish_attachments(args.color.len(), true);
		Self { fbo, size, requested: args.samples, buffers }
	}

	fn resolve(&self, target: GLuint) {
		gl_check!(gl::Disable(gl::SCISSOR_TEST));
		gl_check!(gl::BindFramebuffer(gl::READ_FRAMEBUFFER, self.fbo));
		gl_check!(gl::BindFramebuffer(gl::DRAW_FRAMEBUFFER, target));
		let (w, h) = self.size;
		for &(slot, _, _) in &self.buffers {
			let mask = match slot {
				gl::DEPTH_ATTACHMENT => gl::DEPTH_BUFFER_BIT,
				gl::DEPTH_STENCIL_ATTACHMENT => gl::DEPTH_BUFFER_BIT | gl::STENCIL_BUFFER_BIT,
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
	}

	fn destroy(self) {
		gl_check!(gl::DeleteFramebuffers(1, &self.fbo));
		for (_, _, buffer) in self.buffers {
			gl_check!(gl::DeleteRenderbuffers(1, &buffer));
		}
	}
}

pub(super) fn begin(this: &mut GlGraphics, args: &BeginArgs) {
	assert!(!this.drawing, "Render pass already active");
	this.draw_begin = time::Instant::now();
	let size = validate(args);
	let mut target = 0;
	gl_check!(gl::GenFramebuffers(1, &mut target));
	this.framebuffers.target = Some(target);
	gl_check!(gl::BindFramebuffer(gl::FRAMEBUFFER, target));
	for (slot, texture, level) in attachments(args) {
		let texture = objects::texture2d(this, texture);
		gl_check!(gl::FramebufferTexture2D(gl::FRAMEBUFFER, slot, gl::TEXTURE_2D, texture.texture, level as GLint));
	}
	finish_attachments(args.color.len(), false);

	let state = &mut this.framebuffers;
	state.resolve = args.samples > 1;
	if state.resolve {
		if let Some(msaa) = &state.msaa && msaa.matches(args, size) {
			gl_check!(gl::BindFramebuffer(gl::FRAMEBUFFER, msaa.fbo));
		}
		else {
			if let Some(old) = state.msaa.take() {
				old.destroy();
			}
			state.msaa = Some(Multisample::new(args, size));
		}
	}
	let viewport = args.viewport;
	gl_check!(gl::Viewport(viewport.mins.x, viewport.mins.y, viewport.width(), viewport.height()));
	this.drawing = true;
}

pub(super) fn end(this: &mut GlGraphics) {
	let state = &mut this.framebuffers;
	let target = state.target.take().expect("No active render pass");
	this.draw_state.finish();
	if state.resolve {
		state.msaa.as_ref().unwrap().resolve(target);
	}
	gl_check!(gl::BindFramebuffer(gl::FRAMEBUFFER, 0));
	gl_check!(gl::DeleteFramebuffers(1, &target));
	this.metrics.draw_duration += this.draw_begin.elapsed();
	this.drawing = false;
}

impl Framebuffers {
	pub(super) fn destroy(&mut self) {
		if let Some(target) = self.target.take() {
			gl_check!(gl::DeleteFramebuffers(1, &target));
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

#[cfg(not(target_os = "android"))]
pub(super) fn present(this: &mut GlGraphics, texture: &dyn Texture2D, viewport: cvmath::Bounds2<i32>) {
	assert!(!this.drawing, "Cannot present during a render pass");
	validate_present(texture);
	let texture = objects::texture2d(this, texture);
	let info = texture.info;
	let mut src = 0;
	gl_check!(gl::GenFramebuffers(1, &mut src));
	gl_check!(gl::BindFramebuffer(gl::READ_FRAMEBUFFER, src));
	gl_check!(gl::FramebufferTexture2D(gl::READ_FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, texture.texture, 0));
	gl_check!(gl::BindFramebuffer(gl::DRAW_FRAMEBUFFER, 0));
	gl_check!(gl::Disable(gl::SCISSOR_TEST));
	let magnify = viewport.width() > info.width || viewport.height() > info.height;
	let filter = if magnify { info.props.filter_mag } else { info.props.filter_min };
	let filter = match filter {
		crate::TextureFilter::Nearest => gl::NEAREST,
		crate::TextureFilter::Linear => gl::LINEAR,
	};
	gl_check!(gl::BlitFramebuffer(0, 0, info.width, info.height,
		viewport.mins.x, viewport.mins.y, viewport.maxs.x, viewport.maxs.y, gl::COLOR_BUFFER_BIT, filter));
	gl_check!(gl::BindFramebuffer(gl::READ_FRAMEBUFFER, 0));
	gl_check!(gl::DeleteFramebuffers(1, &src));
}

// GLSurfaceView uses a default EGL surface without automatic sRGB encoding.
#[cfg(target_os = "android")]
pub(super) struct Presenter {
	quad: crate::d2::PostProcessQuad,
	shader: Box<dyn crate::ShaderProgram>,
}

#[cfg(target_os = "android")]
pub(super) fn present(this: &mut GlGraphics, texture: &dyn Texture2D, viewport: cvmath::Bounds2<i32>) {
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
	gl_check!(gl::BindFramebuffer(gl::FRAMEBUFFER, 0));
	gl_check!(gl::Viewport(viewport.mins.x, viewport.mins.y, viewport.width(), viewport.height()));
	this.drawing = true;
	presenter.quad.draw_to(this, &*presenter.shader, crate::BlendMode::Solid, &[
		&crate::shaders::PostProcessCopyUniforms { texture },
	]);
	this.draw_state.finish();
	this.drawing = false;
	this.presenter = Some(presenter);
}
