use shade::cvmath::Bounds2i;

/// The demo shell owns the output textures. Demos borrow them for a frame.
#[derive(Default, Debug)]
pub struct Targets {
	color: Option<Box<dyn shade::Texture2D>>,
	depth: Option<Box<dyn shade::Texture2D>>,
}

impl Targets {
	pub fn resize(&mut self, g: &mut dyn shade::IGraphics, viewport: Bounds2i) {
		let mut info = shade::Texture2DInfo {
			width: viewport.width().max(1),
			height: viewport.height().max(1),
			format: shade::TextureFormat::SRGBA8,
			props: shade::TextureProps {
				usage: shade::TextureUsage!(SAMPLED | COLOR_TARGET),
				..Default::default()
			},
		};
		g.texture2d_ensure(&mut self.color, &info);
		info.format = shade::TextureFormat::Depth24;
		info.props.usage = shade::TextureUsage::DEPTH_STENCIL_TARGET;
		g.texture2d_ensure(&mut self.depth, &info);
	}

	#[inline]
	pub fn begin<'a>(&'a self, g: &'a mut dyn shade::IGraphics, viewport: Bounds2i, samples: u8) -> shade::RenderPass<'a> {
		g.begin(&shade::BeginArgs {
			viewport,
			color: &[self.color.as_deref().unwrap()],
			depth: self.depth.as_deref(),
			samples,
			..Default::default()
		})
	}

	pub fn present(&self, g: &mut dyn shade::IGraphics, viewport: Bounds2i) {
		g.present(self.color.as_deref().unwrap(), viewport);
	}
}
