//! Render pass lifecycle and timing.

use super::*;
use std::time;

#[derive(Default)]
pub enum RenderPassState {
	#[default]
	Idle,
	Active { target: framebuffer::Target, draw_begin: f64 },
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

pub fn begin(this: &mut WebGLGraphics, args: &crate::BeginArgs) {
	this.render_pass.assert_inactive(name_of(&begin));
	let draw_begin = unsafe { api::now() };
	let target = framebuffer::Target::bind(args, &mut this.max_samples, &mut this.draw_state);
	this.draw_state.begin(target.draw_framebuffer(), args.viewport);
	this.render_pass = RenderPassState::Active { target, draw_begin };
}

pub fn end(this: &mut WebGLGraphics) {
	let RenderPassState::Active { target, draw_begin } = mem::take(&mut this.render_pass) else {
		panic!("No active render pass");
	};
	target.finish(&mut this.draw_state);
	let end_ms = unsafe { api::now() };
	let elapsed_ms = (end_ms - draw_begin).max(0.0);
	this.metrics.draw_duration += time::Duration::from_secs_f64(elapsed_ms / 1000.0);
}
