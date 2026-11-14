use super::*;

impl<T: Copy> Image<T> {
	/// Draws a Bresenham line with a square brush, including both endpoints.
	///
	/// The brush has a side length of `radius * 2 + 1` pixels. A negative radius
	/// draws nothing. Pixels outside the image are clipped.
	///
	/// The function receives the current pixel value and its position in image
	/// coordinates, and returns its replacement. Colors and blending operations
	/// can be captured by the function. Overlapping brush stamps can apply the
	/// function to a pixel more than once.
	pub fn draw_line<F: Fn(T, Point2i) -> T>(&mut self, mut start: Point2i, end: Point2i, radius: i32, f: F) {
		if radius < 0 {
			return;
		}
		let dx = (end.x - start.x).abs();
		let dy = -(end.y - start.y).abs();
		let sx = if start.x < end.x { 1 } else { -1 };
		let sy = if start.y < end.y { 1 } else { -1 };
		let mut error = dx + dy;
		loop {
			let rect = Rect(start.x - radius, start.y - radius, radius * 2 + 1, radius * 2 + 1);
			self.fill_rect(rect, |dst, pos| f(dst, rect.top_left() + pos));
			if start == end { break; }
			let twice = error * 2;
			if twice >= dy { error += dy; start.x += sx; }
			if twice <= dx { error += dx; start.y += sy; }
		}
	}

	/// Draws an outlined arrow from `start` to `end` in image pixel coordinates.
	///
	/// `head` is the arrowhead length in pixels, clamped to the shaft length.
	/// Its half-width is `head * 0.55`. `radius` is the square brush radius of
	/// the interior stroke. `outline_width` expands that radius for the outline;
	/// zero skips the outline pass. Both endpoints are used without an inset.
	/// Coincident endpoints or negative stroke widths draw nothing. Pixels
	/// outside the image are clipped.
	///
	/// The outline is drawn first using `outline`, followed by the interior using
	/// `f`. Each function receives the current pixel value and its position in
	/// image coordinates, and returns its replacement. Colors and blending
	/// operations can be captured by the functions. Overlapping brush stamps and
	/// segments can apply a function to a pixel more than once.
	pub fn draw_arrow_outline<F: Fn(T, Point2i) -> T, G: Fn(T, Point2i) -> T>(&mut self, start: Point2i, end: Point2i, head: f32, radius: i32, outline_width: i32, f: F, outline: G) {
		if radius < 0 || outline_width < 0 { return; }
		let tip = end.cast::<f32>();
		let (direction, length) = (tip - start.cast::<f32>()).norm_len();
		if length == 0.0 { return; }
		let head = head.max(0.0).min(length);
		let offset = direction * head;
		let base = tip - offset;
		let side = offset.cw() * 0.55;
		let left = (base + side).round().cast();
		let right = (base - side).round().cast();
		let segments = [(start, end), (end, left), (end, right)];
		let segments = if head > 0.0 { &segments[..] } else { &segments[..1] };
		if outline_width > 0 {
			for &(from, to) in segments {
				self.draw_line(from, to, radius + outline_width, &outline);
			}
		}
		for &(from, to) in segments {
			self.draw_line(from, to, radius, &f);
		}
	}
}
