use super::*;

#[track_caller]
fn assert_rect(img: &Image<u8>, x0: i32, y0: i32, w: i32, h: i32, inside: u8, outside: u8) {
	for y in 0..img.height {
		for x in 0..img.width {
			let in_rect = x >= x0 && x < x0 + w && y >= y0 && y < y0 + h;
			let expected = if in_rect { inside } else { outside };
			let actual = img.read(x, y).unwrap();
			assert_eq!(actual, expected, "mismatch at ({}, {})", x, y);
		}
	}
}

#[test]
fn copy_from_simple() {
	// 8x8 destination initialized with 1 (background color).
	let dest = Image::new(8, 8, 1u8);
	// 4x4 source initialized with 2 (patch color).
	let src = Image::new(4, 4, 2u8);

	// Top-left copy (-1,-1)
	{
		let mut dest = dest.clone();
		dest.copy_from(Point2i(-1, -1), &src);
		// Overlapping top-left 3x3 should be 2, rest 1.
		assert_rect(&dest, 0, 0, 3, 3, 2, 1);
	}

	// Bottom-right copy (5,5)
	{
		let mut dest = dest.clone();
		dest.copy_from(Point2i(5, 5), &src);
		// Overlapping bottom-right 3x3 should be 2, rest 1.
		assert_rect(&dest, 5, 5, 3, 3, 2, 1);
	}

	// Center copy (2,2)
	{
		let mut dest = dest.clone();
		dest.copy_from(Point2i(2, 2), &src);
		// Center 4x4 should be 2, rest 1.
		assert_rect(&dest, 2, 2, 4, 4, 2, 1);
	}
}

#[test]
fn copy_blend_copies_source_subrect() {
	let mut dest = Image::new(5, 4, 0u8);
	let src = Image::from_raw(4, 3, vec![
		1u8, 2u8, 3u8, 4u8,
		5u8, 6u8, 7u8, 8u8,
		9u8, 10u8, 11u8, 12u8,
	]);

	dest.copy_blend(Point2i(1, 1), &src, cvmath::Rect!(1, 0, 3, 2), |_dst, src| src);

	assert_eq!(dest.row(0).unwrap(), &[0, 0, 0, 0, 0]);
	assert_eq!(dest.row(1).unwrap(), &[0, 2, 3, 4, 0]);
	assert_eq!(dest.row(2).unwrap(), &[0, 6, 7, 8, 0]);
	assert_eq!(dest.row(3).unwrap(), &[0, 0, 0, 0, 0]);
}

#[test]
fn copy_blend_clips_subrect_against_source_and_dest() {
	let mut dest = Image::new(4, 3, 0u8);
	let src = Image::from_raw(4, 3, vec![
		1u8, 2u8, 3u8, 4u8,
		5u8, 6u8, 7u8, 8u8,
		9u8, 10u8, 11u8, 12u8,
	]);

	dest.copy_blend(Point2i(-1, -1), &src, cvmath::Rect!(-1, -1, 4, 4), |_dst, src| src + 20);

	assert_eq!(dest.row(0).unwrap(), &[21, 22, 23, 0]);
	assert_eq!(dest.row(1).unwrap(), &[25, 26, 27, 0]);
	assert_eq!(dest.row(2).unwrap(), &[29, 30, 31, 0]);
}

#[test]
fn copy_blend_clips_subrect_against_dest() {
	let mut dest = Image::new(4, 3, 0u8);
	let src = Image::from_raw(4, 3, vec![
		1u8, 2u8, 3u8, 4u8,
		5u8, 6u8, 7u8, 8u8,
		9u8, 10u8, 11u8, 12u8,
	]);

	dest.copy_blend(Point2i(-2, -1), &src, cvmath::Rect!(0, 0, 4, 3), |_dst, src| src);

	assert_eq!(dest.row(0).unwrap(), &[7, 8, 0, 0]);
	assert_eq!(dest.row(1).unwrap(), &[11, 12, 0, 0]);
	assert_eq!(dest.row(2).unwrap(), &[0, 0, 0, 0]);
}

#[test]
fn copy_blend_receives_destination_and_source() {
	let mut dest = Image::new(4, 3, 10u8);
	let src = Image::from_raw(4, 3, vec![
		1u8, 2u8, 3u8, 4u8,
		5u8, 6u8, 7u8, 8u8,
		9u8, 10u8, 11u8, 12u8,
	]);

	dest.copy_blend(Point2i(1, 1), &src, cvmath::Rect!(1, 0, 3, 2), |dst, src| dst + src);

	assert_eq!(dest.row(0).unwrap(), &[10, 10, 10, 10]);
	assert_eq!(dest.row(1).unwrap(), &[10, 12, 13, 14]);
	assert_eq!(dest.row(2).unwrap(), &[10, 16, 17, 18]);
}

#[test]
fn draw_rect_fills_rect_with_relative_position() {
	let mut img = Image::new(5, 4, 1u8);

	img.fill_rect(cvmath::Rect!(1, 1, 3, 2), |dst, pos| dst + pos.x as u8 + (pos.y as u8 * 10));

	assert_eq!(img.row(0).unwrap(), &[1, 1, 1, 1, 1]);
	assert_eq!(img.row(1).unwrap(), &[1, 1, 2, 3, 1]);
	assert_eq!(img.row(2).unwrap(), &[1, 11, 12, 13, 1]);
	assert_eq!(img.row(3).unwrap(), &[1, 1, 1, 1, 1]);
}

#[test]
fn draw_rect_clips_against_destination() {
	let mut img = Image::new(4, 3, 0u8);

	img.fill_rect(cvmath::Rect!(-2, -1, 4, 3), |_dst, pos| (pos.x + pos.y * 10) as u8);

	assert_eq!(img.row(0).unwrap(), &[12, 13, 0, 0]);
	assert_eq!(img.row(1).unwrap(), &[22, 23, 0, 0]);
	assert_eq!(img.row(2).unwrap(), &[0, 0, 0, 0]);
}

#[test]
fn raster_lines_cover_all_octants_and_clip_at_image_edges() {
	let center = Point2i(8, 8);
	let ink = [255, 180, 70, 255];
	for end in [Point2i(16, 11), Point2i(11, 16), Point2i(5, 16), Point2i(0, 11), Point2i(0, 5), Point2i(5, 0), Point2i(11, 0), Point2i(16, 5), center] {
		let mut image = Image::new(17, 17, [0; 4]);
		image.draw_line(center, end, 0, |_dst, _pos| ink);
		assert_eq!(image.read(center.x, center.y), Some(ink));
		assert_eq!(image.read(end.x, end.y), Some(ink));
	}
	let mut image = Image::new(17, 17, [0; 4]);
	image.draw_line(Point2i(-5, 8), Point2i(25, 8), 1, |_dst, _pos| ink);
	for y in 0..17 {
		for x in 0..17 {
			assert_eq!(image.read(x, y), Some(if (7..=9).contains(&y) { ink } else { [0; 4] }));
		}
	}
}

#[test]
fn outlined_arrows_use_pixel_endpoints_and_point_to_the_destination() {
	let background = [60, 70, 80, 255];
	let ink = [255, 208, 94, 255];
	let outline = [15, 20, 28, 255];
	let bare = ImageRGBA::new(96, 96, background);
	let mut forward = bare.clone();
	forward.draw_arrow_outline(Point2i(26, 48), Point2i(70, 48), 8.0, 0, 1, |_dst, _pos| ink, |_dst, _pos| outline);
	for x in [26, 70] {
		assert_eq!(forward.read(x, 48), Some(ink), "pixel endpoints are included");
	}
	for x in [16, 80] {
		assert_eq!(forward.read(x, 48), Some(background));
	}
	assert_eq!(forward.read(48, 48), Some(ink));
	assert_eq!(forward.read(62, 52), Some(ink));
	assert_eq!(forward.read(62, 44), Some(ink));
	assert_ne!(forward.read(48, 47), Some(background), "outline is visible");
	let mut reverse = bare.clone();
	reverse.draw_arrow_outline(Point2i(70, 48), Point2i(26, 48), 8.0, 0, 1, |_dst, _pos| ink, |_dst, _pos| outline);
	assert_eq!(reverse.read(62, 52), Some(background));
	assert_eq!(reverse.read(34, 52), Some(ink));
	let mut coincident = bare.clone();
	coincident.draw_arrow_outline(Point2i(48, 48), Point2i(48, 48), 8.0, 0, 1, |_dst, _pos| ink, |_dst, _pos| outline);
	assert_eq!(coincident.data, bare.data);
}

#[test]
fn lines_and_arrows_generate_and_blend_pixels_using_image_coordinates() {
	let mut line = Image::new(5, 3, 10u16);
	line.draw_line(Point2i(1, 1), Point2i(3, 1), 0, |dst, pos| dst + 40 + pos.x as u16);
	assert_eq!(line.row(1).unwrap(), &[10, 51, 52, 53, 10]);
	assert_eq!(line.row(0).unwrap(), &[10; 5]);
	assert_eq!(line.row(2).unwrap(), &[10; 5]);

	let mut arrow = Image::new(96, 96, 10u16);
	arrow.draw_arrow_outline(Point2i(26, 48), Point2i(70, 48), 8.0, 0, 1,
		|dst, pos| dst + 40 + pos.x as u16,
		|dst, pos| dst + 20 + pos.y as u16);
	assert_eq!(arrow.read(48, 48), Some(302), "three outline stamps followed by one fill stamp");
	assert_eq!(arrow.read(48, 47), Some(211), "outline blends with the background");
	assert_eq!(arrow.read(16, 48), Some(10), "pixels outside the arrow are untouched");

	let mut clipped = Image::new(5, 3, 0);
	clipped.draw_line(Point2i(-3, 0), Point2i(7, 0), 1, |_dst, pos| pos.x + pos.y * 10);
	assert_eq!(clipped.row(0).unwrap(), &[0, 1, 2, 3, 4]);
	assert_eq!(clipped.row(1).unwrap(), &[10, 11, 12, 13, 14]);
	assert_eq!(clipped.row(2).unwrap(), &[0; 5]);
}

#[test]
fn copy_with_gutter_border() {
	// 4x4 dest initialized with 0
	let mut dest = Image::new(4, 4, 0u8);
	// 2x2 src with distinct values
	let src = Image::from_raw(2, 2, vec![1u8, 2u8, 3u8, 4u8]);

	// Place src at (1,1) with 1px gutter filled with 9
	dest.copy_with_gutter(Point2i(1, 1), &src, 1, BlitGutterMode::Border(9));

	assert_eq!(dest.read(0, 0).unwrap(), 9);
	assert_eq!(dest.read(3, 3).unwrap(), 9);

	// Copied center should match src
	assert_eq!(dest.read(1, 1).unwrap(), 1);
	assert_eq!(dest.read(2, 1).unwrap(), 2);
	assert_eq!(dest.read(1, 2).unwrap(), 3);
	assert_eq!(dest.read(2, 2).unwrap(), 4);
}

#[test]
fn copy_with_gutter_repeat() {
	let mut dest = Image::new(4, 4, 0u8);
	let src = Image::from_raw(2, 2, vec![1u8, 2u8, 3u8, 4u8]);

	dest.copy_with_gutter(Point2i(1, 1), &src, 1, BlitGutterMode::Repeat);

	// (0,0) maps to src (-1,-1) => (1,1) => 4
	assert_eq!(dest.read(0, 0).unwrap(), 4);
	// (1,1) maps to src (0,0) => 1
	assert_eq!(dest.read(1, 1).unwrap(), 1);
	// (3,0) maps to src (2,-1) => (0,1) => 3
	assert_eq!(dest.read(3, 0).unwrap(), 3);
	// (0,3) maps to src (-1,2) => (1,0) => 2
	assert_eq!(dest.read(0, 3).unwrap(), 2);
}
