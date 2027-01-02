use crate::*;

const SCREEN_MELT_COLUMNS: i32 = 160;

struct PostProcessMeltUniforms<'a> {
	scene: &'a dyn shade::Texture2D,
	delays: &'a dyn shade::Texture2D,
	time: f32,
}

impl<'a> shade::UniformVisitor for PostProcessMeltUniforms<'a> {
	fn visit(&self, set: &mut dyn shade::UniformSetter) {
		set.value("u_scene", self.scene);
		set.value("u_delays", self.delays);
		set.value("u_time", &self.time);
	}
}

pub fn create(g: &mut dyn shade::IGraphics, assets: &dyn AssetLoader) -> Box<dyn DemoInterface> {
	Box::new(ScreenMelt::new(g, assets))
}

struct ScreenMelt {
	pp_copy_shader: Box<dyn shade::ShaderProgram>,
	pp_melt_shader: Box<dyn shade::ShaderProgram>,
	gameplay_texture: Box<dyn shade::Texture2D>,
	main_menu_texture: Box<dyn shade::Texture2D>,
	delay_texture: Box<dyn shade::Texture2D>,
}

impl ScreenMelt {
	fn new(g: &mut dyn shade::IGraphics, assets: &dyn AssetLoader) -> ScreenMelt {
		let delay_texture = {
			let mut delays = Vec::new();
			let mut offset = 128u8;
			let mut rng = urandom::new();
			for _ in 0..SCREEN_MELT_COLUMNS {
				let a = (rng.range(0u8..4) as i8 - 1) * 8;
				offset = offset.saturating_add_signed(a);
				delays.push(offset);
			}
			let info = shade::Texture2DInfo {
				format: shade::TextureFormat::R8,
				width: SCREEN_MELT_COLUMNS,
				height: 1,
				props: shade::TextureProps! {
					usage: shade::TextureUsage::TEXTURE,
					filter: shade::TextureFilter::Nearest,
					wrap: shade::TextureWrap::Edge,
				},
			};
			g.texture2d(&info, &delays)
		};
		let gameplay_texture = {
			let bytes = assets.read("screenmelt/e1m1.gif").unwrap();
			let image = shade::image::DecodedImage::load_memory(&bytes).unwrap();
			g.image(&image)
		};
		let main_menu_texture = {
			let bytes = assets.read("screenmelt/main-menu.png").unwrap();
			let image = shade::image::DecodedImage::load_memory(&bytes).unwrap();
			g.image(&image)
		};
		let mut shader_source = shade::shader_interface! {
			files {
				"post_process.copy.glsl" => shade::shaders::POST_PROCESS_COPY,
				"post_process.melt.glsl" => shade::shaders::POST_PROCESS_MELT,
			}
		};
		let defines = [shade::ShaderDefine { name: "POST_PROCESS_FLIP_Y", value: None }];
		let pp_copy_shader = g.shader_compile(&mut shader_source, "post_process.copy.glsl", &defines);
		let pp_melt_shader = g.shader_compile(&mut shader_source, "post_process.melt.glsl", &defines);
		ScreenMelt { gameplay_texture, main_menu_texture, delay_texture, pp_copy_shader, pp_melt_shader }
	}
}

impl DemoInterface for ScreenMelt {
	fn draw(&mut self, frame: Frame, g: &mut dyn shade::IGraphics) {
		let mut pass = frame.begin(g);
		pass.draw_quad(&shade::DrawQuadArgs {
			scissor: None,
			blend_mode: shade::BlendMode::Alpha,
			depth_test: None,
			cull_mode: None,
			mask: shade::DrawMask::COLOR,
			shader: &*self.pp_copy_shader,
			uniforms: &[&shade::shaders::PostProcessCopyUniforms {
				texture: &*self.gameplay_texture,
			}],
			instances: -1,
		});
		pass.draw_quad(&shade::DrawQuadArgs {
			scissor: None,
			blend_mode: shade::BlendMode::Alpha,
			depth_test: None,
			cull_mode: None,
			mask: shade::DrawMask::COLOR,
			shader: &*self.pp_melt_shader,
			uniforms: &[&PostProcessMeltUniforms {
				scene: &*self.main_menu_texture,
				delays: &*self.delay_texture,
				time: (frame.time as f32 - 2.0) * 2.0,
			}],
			instances: -1,
		});
	}
}
