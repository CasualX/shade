//! Presenting a texture on the default framebuffer.

use super::*;

fn validate_present(texture: &dyn crate::Texture2D) {
	let info = texture.info();
	assert!(!info.format.is_depth() && info.props.usage.all(crate::TextureUsage::SAMPLED | crate::TextureUsage::COLOR_TARGET),
		"Present requires a sampled color target");
}

pub fn present(this: &mut GlGraphics, texture: &dyn crate::Texture2D, viewport: cvmath::Bounds2<i32>) {
	this.render_pass.assert_inactive(name_of(&present));
	validate_present(texture);
	#[cfg(not(target_os = "android"))]
	blit_to_screen(texture, viewport);
	#[cfg(target_os = "android")]
	draw_to_screen(this, texture, viewport);
}

#[cfg(not(target_os = "android"))]
fn blit_to_screen(texture: &dyn crate::Texture2D, viewport: cvmath::Bounds2<i32>) {
	let info = texture.info();
	framebuffer::bind_color_target(texture);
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
}

// GLSurfaceView uses a default EGL surface without automatic sRGB encoding.
#[cfg(target_os = "android")]
pub struct Presenter {
	quad: crate::d2::PostProcessQuad,
	shader: Box<dyn crate::ShaderProgram>,
}

#[cfg(target_os = "android")]
fn draw_to_screen(this: &mut GlGraphics, texture: &dyn crate::Texture2D, viewport: cvmath::Bounds2<i32>) {
	let presenter = this.presenter.take().unwrap_or_else(|| {
		let mut source = crate::shader_interface!(files { "present.glsl" => include_str!("../shaders/present.glsl") });
		Presenter {
			quad: crate::d2::PostProcessQuad::create(this),
			shader: crate::IGraphics::shader_compile(this, &mut source, "present.glsl", &[]),
		}
	});
	gl_check!(gl::BindFramebuffer(gl::FRAMEBUFFER, 0));
	gl_check!(gl::Viewport(viewport.mins.x, viewport.mins.y, viewport.width(), viewport.height()));
	this.render_pass = renderpass::RenderPassState::Presenting;
	presenter.quad.draw_to(this, &*presenter.shader, crate::BlendMode::Solid, &[
		&crate::shaders::PostProcessCopyUniforms { texture },
	]);
	this.draw_state.finish();
	this.render_pass = renderpass::RenderPassState::Idle;
	this.presenter = Some(presenter);
}
