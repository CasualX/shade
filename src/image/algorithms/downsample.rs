use super::*;

impl<T: Copy> Image<T> {
	/// Halves the image dimensions by combining 2 × 2 blocks of pixels.
	///
	/// If either dimension is less than two, returns a copy of the image
	/// without calling `filter`. Otherwise, any unpaired row or column is dropped.
	///
	/// `filter` receives each block in row order
	/// `[top_left, top_right, bottom_left, bottom_right]`.
	///
	/// Use [`downsample_map`](Self::downsample_map) to change the pixel type.
	///
	/// # Example
	///
	/// ```
	/// use shade::image::Image;
	///
	/// let image = Image::from_raw(4, 2, vec![
	/// 	0.0, 0.0, 0.0, 1.0,
	/// 	0.0, 1.0, 1.0, 1.0,
	/// ]);
	/// let small = image.downsample(|[a, b, c, d]| (a + b + c + d) * 0.25);
	/// assert_eq!((small.width, small.height), (2, 1));
	/// assert_eq!(small.data, [0.25, 0.75]);
	/// ```
	#[inline]
	pub fn downsample(&self, filter: impl FnMut([T; 4]) -> T) -> Image<T> {
		self.downsample_map(filter).unwrap_or_else(|| self.clone())
	}

	/// Halves the image dimensions by mapping each 2 × 2 block to a pixel of type `U`.
	///
	/// If either dimension is less than two, returns `None` without calling
	/// `filter`. Otherwise, any unpaired row or column is dropped.
	///
	/// `filter` receives each block in row order
	/// `[top_left, top_right, bottom_left, bottom_right]`.
	///
	/// # Example
	///
	/// Average the alpha channel of an RGBA image to produce a grayscale mask.
	///
	/// ```
	/// use shade::{color::R8, image::ImageRGBA};
	///
	/// let image = ImageRGBA::from_raw(2, 2, vec![
	/// 	[0, 0, 0, 0],   [0, 0, 0, 64],
	/// 	[0, 0, 0, 128], [0, 0, 0, 192],
	/// ]);
	/// let mask = image.downsample_map(|pixels| {
	/// 	let sum: u16 = pixels.into_iter().map(|p| u16::from(p[3])).sum();
	/// 	R8((sum / 4) as u8)
	/// }).unwrap();
	/// assert_eq!(mask.data, [R8(96)]);
	/// ```
	pub fn downsample_map<U>(&self, mut filter: impl FnMut([T; 4]) -> U) -> Option<Image<U>> {
		if self.width < 2 || self.height < 2 {
			return None;
		}

		let width = self.width / 2;
		let height = self.height / 2;
		let mut data = Vec::with_capacity(width as usize * height as usize);

		let stride = self.width as usize;
		for rows in self.data.chunks_exact(2 * stride) {
			let (top, bottom) = rows.split_at(stride);
			// Extend a whole row so capacity is checked once per row.
			let pairs = top.chunks_exact(2).zip(bottom.chunks_exact(2));
			data.extend(pairs.map(|(a, b)| filter([a[0], a[1], b[0], b[1]])));
		}
		Some(Image { width, height, data })
	}
}
