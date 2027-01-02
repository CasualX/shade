//! Presenting a texture on the default framebuffer.

use super::*;

fn validate_present(texture: &dyn crate::Texture2D) {
	let info = texture.info();
	assert!(!info.format.is_depth() && info.props.usage.all(crate::TextureUsage::SAMPLED | crate::TextureUsage::COLOR_TARGET),
		"Present requires a sampled color target");
}

pub fn present(this: &mut WebGLGraphics, texture: &dyn crate::Texture2D, viewport: cvmath::Bounds2<i32>) {
	this.render_pass.assert_inactive(name_of(&present));
	validate_present(texture);
	let presenter = this.presenter.take().unwrap_or_else(|| {
		let mut source = crate::shader_interface!(files { "present.glsl" => include_str!("../shaders/present.glsl") });
		crate::IGraphics::shader_compile(this, &mut source, "present.glsl", &[])
	});
	this.draw_state.begin(0, viewport);
	this.render_pass = renderpass::RenderPassState::Presenting;
	let quad = crate::DrawQuadArgs {
		scissor: None,
		blend_mode: crate::BlendMode::Solid,
		depth_test: None,
		cull_mode: None,
		mask: crate::DrawMask::COLOR,
		shader: &*presenter,
		uniforms: &[&crate::shaders::PostProcessCopyUniforms { texture }],
		instances: -1,
	};
	draw::arrays(this, &quad.as_draw_args());
	this.render_pass = renderpass::RenderPassState::Idle;
	this.presenter = Some(presenter);
}
