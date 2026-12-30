//! Render pass lifecycle and timing.

use super::*;
use std::time;

#[derive(Default)]
pub enum RenderPassState {
	#[default]
	Idle,
	Active { target: framebuffer::Target, draw_begin: time::Instant },
	#[cfg(target_os = "android")]
	Presenting,
}

impl RenderPassState {
	fn is_active(&self) -> bool {
		!matches!(self, Self::Idle)
	}

	#[track_caller]
	pub fn assert_active(&self, name: &str) {
		assert!(self.is_active(), "{}: called outside an active render pass", name);
	}

	#[track_caller]
	pub fn assert_inactive(&self, name: &str) {
		assert!(!self.is_active(), "{}: called during an active render pass", name);
	}
}

pub fn begin(this: &mut GlGraphics, args: &crate::BeginArgs) {
	this.render_pass.assert_inactive(name_of(&begin));
	let draw_begin = time::Instant::now();
	let target = framebuffer::Target::bind(args, &mut this.max_samples);
	let viewport = args.viewport;
	gl_check!(gl::Viewport(viewport.mins.x, viewport.mins.y, viewport.width(), viewport.height()));
	this.render_pass = RenderPassState::Active { target, draw_begin };
}

pub fn end(this: &mut GlGraphics) {
	let RenderPassState::Active { target, draw_begin } = mem::take(&mut this.render_pass) else {
		panic!("No active render pass");
	};
	this.draw_state.finish();
	target.finish();
	this.metrics.draw_duration += draw_begin.elapsed();
}
