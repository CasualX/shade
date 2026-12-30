//! Presenting a texture on the default framebuffer.

use super::*;

fn validate_present(texture: &dyn crate::Texture2D) {
	let info = texture.info();
	assert!(!info.format.is_depth() && info.props.usage.all(crate::TextureUsage::SAMPLED | crate::TextureUsage::COLOR_TARGET),
		"Present requires a sampled color target");
}

pub struct Presenter {
	quad: crate::d2::PostProcessQuad,
	shader: Box<dyn crate::ShaderProgram>,
}

pub fn present(this: &mut WebGLGraphics, texture: &dyn crate::Texture2D, viewport: cvmath::Bounds2<i32>) {
	this.render_pass.assert_inactive(name_of(&present));
	validate_present(texture);
	let presenter = this.presenter.take().unwrap_or_else(|| {
		let mut source = crate::shader_interface!(files { "present.glsl" => include_str!("../shaders/present.glsl") });
		Presenter {
			quad: crate::d2::PostProcessQuad::create(this),
			shader: crate::IGraphics::shader_compile(this, &mut source, "present.glsl", &[]),
		}
	});
	unsafe { api::bindFramebuffer(api::FRAMEBUFFER, 0) };
	gl_viewport(&viewport);
	this.render_pass = renderpass::RenderPassState::Presenting;
	presenter.quad.draw_to(this, &*presenter.shader, crate::BlendMode::Solid, &[
		&crate::shaders::PostProcessCopyUniforms { texture },
	]);
	this.draw_state.finish();
	this.render_pass = renderpass::RenderPassState::Idle;
	this.presenter = Some(presenter);
}
