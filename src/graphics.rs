use super::*;

/// Arguments for [begin](IGraphics::begin).
///
/// Attachments borrowed for one render pass. Keep them alive and unchanged until
/// [end](IGraphics::end), and do not sample an attachment while drawing to it.
/// Supply at least one attachment. All selected mip levels must have the same size.
#[derive(Default)]
pub struct BeginArgs<'a> {
	/// Viewport in pixels.
	pub viewport: cvmath::Bounds2<i32>,
	/// Destination color textures, in fragment output order.
	pub color: &'a [&'a dyn Texture2D],
	/// Mip level for each color attachment. Defaults to level zero.
	pub levels: Option<&'a [u8]>,
	/// Optional depth or depth/stencil texture (level zero).
	pub depth: Option<&'a dyn Texture2D>,
	/// 0 or 1 draws directly, preserving existing contents. Higher values request
	/// transient multisampled storage. The device may round the sample count up
	/// or cap it at its maximum. Clear or fully overwrite the attachments in
	/// this pass. [end](IGraphics::end) resolves each whole image, including
	/// depth and stencil, even when the viewport covers only part of it.
	pub samples: u8,
}

/// Arguments for [clear](IGraphics::clear).
#[derive(Default)]
pub struct ClearArgs {
	/// Scissor rectangle.
	pub scissor: Option<cvmath::Bounds2<i32>>,
	/// Color to clear with.
	pub color: Option<cvmath::Vec4f>,
	/// Depth to clear with.
	pub depth: Option<f32>,
	/// Stencil to clear with.
	pub stencil: Option<u8>,
}

/// Clear the surface.
#[macro_export]
macro_rules! clear {
	($g:expr $(, $field:ident : $value:expr )* $(,)? ) => {
		$g.clear(&$crate::ClearArgs {
			$( $field: Some($value), )*
			..Default::default()
		});
	};
}

/// Draw mask.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct DrawMask {
	pub red: bool,
	pub green: bool,
	pub blue: bool,
	pub alpha: bool,
	pub depth: bool,
	pub stencil: u8,
}
impl DrawMask {
	pub const ALL: Self = Self { red: true, green: true, blue: true, alpha: true, depth: true, stencil: u8::MAX };
	pub const COLOR: Self = Self { red: true, green: true, blue: true, alpha: true, depth: false, stencil: 0 };
	pub const DEPTH: Self = Self { red: false, green: false, blue: false, alpha: false, depth: true, stencil: 0 };
	pub const STENCIL: Self = Self { red: false, green: false, blue: false, alpha: false, depth: false, stencil: u8::MAX };
	pub const NONE: Self = Self { red: false, green: false, blue: false, alpha: false, depth: false, stencil: 0 };
}
impl ops::BitOr<DrawMask> for DrawMask {
	type Output = Self;

	#[inline]
	fn bitor(self, rhs: Self) -> Self::Output {
		Self {
			red: self.red || rhs.red,
			green: self.green || rhs.green,
			blue: self.blue || rhs.blue,
			alpha: self.alpha || rhs.alpha,
			depth: self.depth || rhs.depth,
			stencil: self.stencil | rhs.stencil,
		}
	}
}

/// Arguments for drawing a vertex buffer and metadata.
pub struct DrawVertexBuffer<'a> {
	/// Vertex buffer.
	pub buffer: &'a dyn VertexBuffer,
	/// Divisor for instanced rendering.
	pub divisor: VertexDivisor,
}

/// Arguments for [draw](IGraphics::draw).
pub struct DrawArgs<'a> {
	/// Scissor rectangle.
	pub scissor: Option<cvmath::Bounds2<i32>>,
	/// Blend mode.
	pub blend_mode: BlendMode,
	/// Depth test.
	pub depth_test: Option<Compare>,
	/// Triangle culling mode.
	pub cull_mode: Option<CullMode>,
	/// Draw mask.
	pub mask: DrawMask,
	/// Primitive type.
	pub prim_type: PrimType,
	/// Shader used.
	pub shader: &'a dyn ShaderProgram,
	/// Uniforms.
	pub uniforms: &'a [&'a dyn UniformVisitor],
	/// Vertex buffers.
	pub vertices: &'a [DrawVertexBuffer<'a>],
	/// Index of the first vertex.
	pub vertex_start: u32,
	/// Index of one past the last vertex.
	pub vertex_end: u32,
	/// Number of instances to draw.
	///
	/// If this is less than zero, instanced drawing is disabled.
	pub instances: i32,
}

/// Arguments for [draw_indexed](IGraphics::draw_indexed).
pub struct DrawIndexedArgs<'a> {
	/// Scissor rectangle.
	pub scissor: Option<cvmath::Bounds2<i32>>,
	/// Blend mode.
	pub blend_mode: BlendMode,
	/// Depth test.
	pub depth_test: Option<Compare>,
	/// Triangle culling mode.
	pub cull_mode: Option<CullMode>,
	/// Draw mask.
	pub mask: DrawMask,
	/// Primitive type.
	pub prim_type: PrimType,
	/// Shader used.
	pub shader: &'a dyn ShaderProgram,
	/// Uniforms.
	pub uniforms: &'a [&'a dyn UniformVisitor],
	/// Vertices.
	pub vertices: &'a [DrawVertexBuffer<'a>],
	/// Indices.
	pub indices: &'a dyn IndexBuffer,
	/// Index of the first index.
	pub index_start: u32,
	/// Index of one past the last index.
	pub index_end: u32,
	/// Number of instances to draw.
	///
	/// If this is less than zero, instanced drawing is disabled.
	pub instances: i32,
}

/// Drawing statistics.
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq)]
pub struct DrawMetrics {
	/// Time spent between `begin()` and `end()`.
	pub draw_duration: time::Duration,
	/// Number of `draw()` and `draw_indexed()` calls.
	pub draw_call_count: u32,
	/// Number of vertex references submitted across all instances.
	/// Indexed draws count each index, including repeated indices.
	pub vertex_count: u32,
	/// Number of bytes uploaded to the GPU.
	pub bytes_uploaded: usize,
	/// Number of bytes downloaded from the GPU.
	pub bytes_downloaded: usize,
}

impl DrawMetrics {
	#[inline]
	pub(crate) fn record_draw(&mut self, count: u32, instances: i32) {
		let copies = if instances < 0 { 1 } else { instances as u32 };
		self.draw_call_count += 1;
		self.vertex_count = self.vertex_count.wrapping_add(count.wrapping_mul(copies));
	}
}

/// Graphics interface.
///
/// See [Graphics](struct@Graphics) for a type-erased version.
pub trait IGraphics {
	/// Begin drawing.
	fn begin(&mut self, args: &BeginArgs);
	/// Clear the surface.
	fn clear(&mut self, args: &ClearArgs);
	/// Draw primitives.
	fn draw(&mut self, args: &DrawArgs);
	/// Draw indexed primitives.
	fn draw_indexed(&mut self, args: &DrawIndexedArgs);
	/// End drawing and resolve multisampled attachments.
	fn end(&mut self);
	/// Present a completed color texture, scaling to the destination viewport.
	///
	/// Requires SAMPLED and COLOR_TARGET usage.
	/// Call outside a pass, before swapping window buffers.
	/// Use a single-sample surface.
	///
	/// Desktop GL expects an sRGB window. WebGL and Android present opaque
	/// display-encoded RGB to the standard canvas or EGL surface.
	fn present(&mut self, texture: &dyn Texture2D, viewport: cvmath::Bounds2<i32>);
	/// Get drawing statistics.
	fn get_draw_metrics(&mut self, reset: bool) -> DrawMetrics;

	/// Creates a vertex buffer.
	fn vertex_buffer_create(&mut self, size: usize, layout: &'static VertexLayout, usage: BufferUsage) -> Box<dyn VertexBuffer>;
	/// Writes data to the vertex buffer.
	fn vertex_buffer_write(&mut self, buffer: &mut dyn VertexBuffer, offset: usize, data: &[u8]);

	/// Creates an index buffer.
	fn index_buffer_create(&mut self, size: usize, index_ty: IndexType, usage: BufferUsage) -> Box<dyn IndexBuffer>;
	/// Writes data to the index buffer.
	fn index_buffer_write(&mut self, buffer: &mut dyn IndexBuffer, offset: usize, data: &[u8]);

	/// Creates and compiles a unified shader with preprocessor definitions and include support.
	///
	/// See [shader_interface!](macro@shader_interface) for a convenient way to create a shader interface from static files.
	///
	/// Unified shader source must start with `#version unified` followed by a comma separated list of #version targets, eg `#version unified 330 core, 300 es` for intended compatibility.
	///
	/// The following preprocessor definitions are provided by default:
	/// - `#define VERTEX_SHADER` for vertex shader compilation.
	/// - `#define FRAGMENT_SHADER` for fragment shader compilation.
	/// - `#define VARYING in|out` for varying qualifier, depending on the shader kind.
	/// - `#define GLSL_CORE` for desktop OpenGL and `#define GLSL_ES` for WebGL and OpenGL ES.
	fn shader_compile(&mut self, interface: &mut dyn IShaderInterface, name: &str, defines: &[ShaderDefine<'_>]) -> Box<dyn ShaderProgram>;

	/// Creates a 2D texture.
	fn texture2d_create(&mut self, info: &Texture2DInfo) -> Box<dyn Texture2D>;
	/// Generates mipmap for the 2D texture.
	fn texture2d_generate_mipmap(&mut self, texture: &mut dyn Texture2D);
	/// Updates the properties of the 2D texture and reallocates the texture if necessary.
	fn texture2d_update(&mut self, texture: &mut dyn Texture2D, info: &Texture2DInfo);
	/// Writes data to the 2D texture.
	fn texture2d_write(&mut self, texture: &mut dyn Texture2D, level: u8, data: &[u8]);
	/// Reads the data of the 2D texture into the buffer.
	fn texture2d_read_into(&mut self, texture: &dyn Texture2D, level: u8, data: &mut [u8]);
}

impl dyn IGraphics + '_ {
	/// Creates a texture from an image.
	#[inline]
	pub fn image<F: ImageToTexture>(&mut self, image: &F) -> Box<dyn Texture2D> {
		let info = image.info();
		let data = image.data();
		let mut tex = self.texture2d_create(&info);
		self.texture2d_write(&mut *tex, 0, data);
		self.texture2d_generate_mipmap(&mut *tex);
		return tex;
	}
	/// Creates an animated texture from an animated image.
	pub fn animated_image(&mut self, image: &image::AnimatedImage, props: &TextureProps) -> AnimatedTexture2D {
		let mut frames = Vec::with_capacity(image.frames.len());
		for frame in &image.frames {
			let tex = {
				let info = Texture2DInfo {
					format: TextureFormat::SRGBA8,
					width: frame.width,
					height: frame.height,
					props: *props,
				};
				let mut tex = self.texture2d_create(&info);
				self.texture2d_write(&mut *tex, 0, frame.as_bytes());
				self.texture2d_generate_mipmap(&mut *tex);
				tex
			};
			frames.push(tex);
		}
		let length = image.delays.iter().sum();
		AnimatedTexture2D {
			width: image.width,
			height: image.height,
			frames,
			length,
			repeat: image.repeat,
		}
	}
	/// Creates and writes data to the 2D texture.
	#[inline]
	pub fn texture2d(&mut self, info: &Texture2DInfo, data: &[u8]) -> Box<dyn Texture2D> {
		let mut texture = self.texture2d_create(info);
		self.texture2d_write(&mut *texture, 0, data);
		self.texture2d_generate_mipmap(&mut *texture);
		return texture;
	}
	/// Reads the data of the 2D texture into an image.
	pub fn texture2d_read<T: dataview::Pod>(&mut self, texture: &dyn Texture2D, level: u8) -> image::Image<T> {
		let info = texture.info();
		let (mip_width, mip_height, byte_size) = info.mip_size(level);
		assert!(byte_size % mem::size_of::<T>() == 0, "Texture2D level={level} byte_size={byte_size} is not a multiple of {}", mem::size_of::<T>());
		let nelements = byte_size / mem::size_of::<T>();
		let mut vec = Vec::with_capacity(nelements);
		let data = unsafe { slice::from_raw_parts_mut(vec.as_mut_ptr() as *mut u8, byte_size) };
		self.texture2d_read_into(texture, level, data);
		unsafe { vec.set_len(nelements) };
		return image::Image {
			width: mip_width,
			height: mip_height,
			data: vec,
		};
	}
	/// Ensures that the texture is created and updated with the given info.
	#[inline]
	pub fn texture2d_ensure(&mut self, texture: &mut Option<Box<dyn Texture2D + '_>>, info: &Texture2DInfo) {
		if let Some(texture) = texture {
			self.texture2d_update(&mut **texture, info);
		}
		else {
			*texture = Some(self.texture2d_create(info));
		}
	}
	/// Creates and writes data to the vertex buffer.
	#[inline]
	pub fn vertex_buffer<T: TVertex>(&mut self, data: &[T], usage: BufferUsage) -> Box<dyn VertexBuffer> {
		let mut buffer = self.vertex_buffer_create(mem::size_of_val(data), T::LAYOUT, usage);
		<Self as IGraphics>::vertex_buffer_write(self, &mut *buffer, 0, dataview::bytes(data));
		return buffer;
	}
	/// Writes data to the vertex buffer.
	#[inline]
	pub fn vertex_buffer_write<T: TVertex>(&mut self, buffer: &mut dyn VertexBuffer, offset: usize, data: &[T]) {
		<Self as IGraphics>::vertex_buffer_write(self, buffer, offset, dataview::bytes(data))
	}
	/// Creates and writes data to the index buffer.
	#[inline]
	pub fn index_buffer<T: TIndices + ?Sized>(&mut self, data: &T, _nverts: T::Index, usage: BufferUsage) -> Box<dyn IndexBuffer> {
		let data = data.as_indices();

		#[cfg(debug_assertions)]
		if _nverts != Default::default() {
			for i in 0..data.len() {
				if data[i] >= _nverts {
					panic!("Index {:?} out of bounds for {:?} vertices", data[i], _nverts);
				}
			}
		}
		let mut buffer = self.index_buffer_create(mem::size_of_val(data), T::Index::TYPE, usage);
		<Self as IGraphics>::index_buffer_write(self, &mut *buffer, 0, dataview::bytes(data));
		return buffer;
	}
	/// Writes data to the index buffer.
	#[inline]
	pub fn index_buffer_write<T: TIndex>(&mut self, buffer: &mut dyn IndexBuffer, offset: usize, data: &[T]) {
		<Self as IGraphics>::index_buffer_write(self, buffer, offset, dataview::bytes(data))
	}
}
