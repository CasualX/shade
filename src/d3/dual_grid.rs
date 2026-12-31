//! Build a wall from a grid of filled and empty cells.
//!
//! The map tells you **where the wall is**. The dual grid tells you **which
//! piece to draw** at each intersection. Four cells meet there, and each can
//! be filled or empty. That gives 2<sup>4</sup> = 16 possible pieces for any size map.
//!
//! # From cells to intersections
//!
//! Start with the wall on the left, viewed from above. Each dot marks the
//! center of a cell. X increases to the right and Y increases down the page.
//!
//! Draw a second grid through the dots, half a cell away from the original
//! grid lines. Each square of this **dual grid** is centered on an original
//! intersection and covers one quarter of each of the four surrounding cells.
//!
#![doc = include_str!("dual_grid/wall.svg")]
//!
//! A 5 × 5 map has 6 × 6 intersections, including those on the boundary.
//! The outer tiles extend half a cell beyond the map. Treating the cells
//! outside the map as empty closes the wall along its perimeter.
//!
//! # Choosing a model
//!
//! Cut the wall along the orange lines. The same piece appears at both
//! highlighted intersections. We can store it once and place it twice.
//!
//! To identify a piece, start at the top left and walk clockwise. Give the
//! four cells weights **1, 2, 4, 8**. Add the weights of the filled cells.
//! The sum is a four-bit **mask** and the index into the model array.
//!
#![doc = include_str!("dual_grid/mask.svg")]
//!
//! # All 16 models
//!
//! This wall contains all 16 arrangements. Keep one copy of each piece and
//! put them in mask order, left to right and then top to bottom. Each square
//! is one [`ModelDto`]. The complete set is an array of 16 models.
//! The dark edges trace the exposed wall. The square outlines mark the cuts.
//!
#![doc = include_str!("dual_grid/tiles.svg")]
//!
//! - **0** has no wall. **15** is surrounded by wall and needs a full top.
//! - **1, 2, 4, 8** are outside corners. **7, 11, 13, 14** are inside corners.
//! - **3, 6, 9, 12** are straight runs. Each orientation has its own slot.
//! - **5 and 10** have two diagonally opposite filled quarters. Here they
//!   touch only at the center. You can model them as two separate parts.
//!
//! # Authoring a single piece
//!
//! Pick any square in the table above. That square is **one unit wide and
//! one unit tall**. Its center is the grid intersection, `(0, 0)` in the
//! piece's own coordinates. All 16 pieces use this same origin, even when
//! the wall fills only one corner.
//!
//! - **X** runs from `-0.5` at the left edge to `+0.5` at the right edge.
//! - **Y** runs from `-0.5` at the top edge to `+0.5` at the bottom edge.
//! - **Z** gives the height above the grid. Use `0` for a flat piece.
//!
#![doc = include_str!("dual_grid/model.svg")]
//!
//! Try **piece 7**. Leave the bottom-left quarter empty and trace the L
//! clockwise from the top left. The inside corner (vertex 4) lands exactly
//! at `(0, 0)`. Connect it to vertices 0, 1 and 2 to form four triangles.
//! The [`ModelDto` example](ModelDto#example) lists all six vertices and
//! their triangle indices.
//!
//! Keep the same coordinates wherever the piece appears in the map.
//! Pass `Transform3f::IDENTITY` and the builder places the orange dot
//! at each matching intersection.
//!
//! # Building the wall
//!
//! This example builds the complete set of 16 flat models. For simplicity,
//! each filled quarter gets its own quad. The result covers the same area as
//! the hand-authored pieces above. Replace any slot with a more detailed mesh
//! to change its appearance without changing the map.
//!
//! ```
//! use shade::cvmath::{Rect, Transform3f, Vec3};
//! use shade::d3::{ColorVertex3, dual_grid::{ModelDto, geometry3}};
//!
//! let models = std::array::from_fn(|mask| {
//!     let mut model = ModelDto { vertices: Vec::new(), triangles: Vec::new() };
//!     // Weight and top-left corner of each quarter, clockwise.
//!     for (bit, x, y) in [
//!         (1, -0.5, -0.5), (2, 0.0, -0.5),
//!         (4,  0.0,  0.0), (8, -0.5, 0.0),
//!     ] {
//!         if mask & bit == 0 {
//!             continue;
//!         }
//!         let i = model.vertices.len() as u32;
//!         for (u, v) in [(0.0, 0.0), (0.5, 0.0), (0.5, 0.5), (0.0, 0.5)] {
//!             model.vertices.push(ColorVertex3 {
//!                 pos: Vec3(x + u, y + v, 0.0),
//!                 color: [11, 118, 111, 255],
//!             });
//!         }
//!         model.triangles.extend([[i, i + 1, i + 2], [i, i + 2, i + 3]]);
//!     }
//!     model
//! });
//!
//! let wall = [
//!     b"..#..",
//!     b"..##.",
//!     b"#####",
//!     b"..#.#",
//!     b"...#.",
//! ];
//! let fill = |x: i32, y: i32| {
//!     (0..5).contains(&x) && (0..5).contains(&y) && wall[y as usize][x as usize] == b'#'
//! };
//! let cells = Rect(0, 0, 5, 5);
//! let (vertices, indices) = geometry3(&models, cells, Transform3f::IDENTITY, fill);
//!
//! // Each of the 11 filled cells contributes four quarters.
//! assert_eq!(vertices.len(), 11 * 4 * 4);
//! assert_eq!(indices.len(), 11 * 4 * 6);
//! ```
//!
//! Use [`geometry3`] to work with the vertices and indices on the CPU.
//! Use [`build3`] to upload them directly to the GPU.

use super::*;

/// One indexed mesh for a single [dual-grid mask](crate::d3::dual_grid#all-16-models).
///
/// Store this piece at `dto[mask]`. Use empty vectors for any mask that
/// should draw nothing. Number vertices from zero and keep triangle winding
/// consistent. Duplicate a vertex if two faces need different UVs or normals.
///
/// # Example
///
/// The [L-shaped piece for mask 7](crate::d3::dual_grid#authoring-a-single-piece)
/// has six vertices and four triangles. Vertex 4 is the local origin.
///
/// ```
/// use shade::cvmath::Vec3;
/// use shade::d3::{ColorVertex3, dual_grid::ModelDto};
///
/// let vertex = |x, y| ColorVertex3 { pos: Vec3(x, y, 0.0), color: [255; 4] };
/// let model = ModelDto {
///     vertices: vec![
///         vertex(-0.5, -0.5), // 0
///         vertex( 0.5, -0.5), // 1
///         vertex( 0.5,  0.5), // 2
///         vertex( 0.0,  0.5), // 3
///         vertex( 0.0,  0.0), // 4
///         vertex(-0.5,  0.0), // 5
///     ],
///     triangles: vec![[0, 1, 4], [1, 2, 4], [2, 3, 4], [4, 5, 0]],
/// };
/// assert_eq!(model.validate(), Ok(()));
/// ```
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ModelDto<T> {
	/// Local vertices, shared by all triangles in this model.
	pub vertices: Vec<T>,
	/// Each triangle holds three zero-based indices into [`Self::vertices`].
	pub triangles: Vec<[u32; 3]>,
}

impl<T> ModelDto<T> {
	/// Checks triangle indices against this model's vertices before mesh assembly.
	/// Returns the first out-of-bounds index. Check each model before combining
	/// them, since a bad index could otherwise point into a neighboring model.
	pub fn validate(&self) -> Result<(), u32> {
		for &i in self.triangles.iter().flatten() {
			if i as usize >= self.vertices.len() {
				return Err(i);
			}
		}
		Ok(())
	}
}

/// Builds a dual-grid mesh and uploads its vertex and index buffers to the GPU.
///
/// # Parameters
///
/// - `g` is the graphics context that creates both buffers with [`BufferUsage::Static`].
/// - `dto` contains 16 [models](ModelDto), indexed by the [four-bit mask](crate::d3::dual_grid#choosing-a-model).
///   Call [`ModelDto::validate`] to check the indices are valid.
/// - `rc` specifies the grid cells to cover. `Rect(x, y, w, h)` covers `w × h` cells
///   starting at `(x, y)`. To choose pieces at the boundary, the builder also samples
///   one cell beyond each edge. It calls `fill(i, j)` with `i ∈ [x − 1, x + w]` and
///   `j ∈ [y − 1, y + h]`. It may query the same cell more than once.
/// - `transform` maps each model into [local grid space](crate::d3::dual_grid#authoring-a-single-piece)
///   before placement. The transformed model should fit inside the unit square
///   centered on the intersection at `(0, 0)`, with X and Y each in `[−0.5, 0.5]`.
///   Z gives the height above the grid. Use `Transform3f::IDENTITY` if the models
///   already use these coordinates.
/// - `fill(x, y)` returns `true` for a filled cell and `false` for an empty cell.
///   Handle coordinates outside the map, for example by returning `false`.
///
/// # Example
///
/// Upload the [example wall](crate::d3::dual_grid#building-the-wall) using
/// its 16 models and cell lookup function.
///
/// ```
/// use shade::cvmath::{Rect, Transform3f};
/// use shade::d3::dual_grid::build3;
/// # use shade::d3::dual_grid::ModelDto;
/// # fn upload<T: shade::TVertex3>(g: &mut dyn shade::IGraphics, models: &[ModelDto<T>; 16], fill: impl FnMut(i32, i32) -> bool) {
/// let cells = Rect(0, 0, 5, 5);
/// let mesh = build3(g, models, cells, Transform3f::IDENTITY, fill);
/// # }
/// ```
///
/// The returned [`VertexIndexedMesh`] has a zero origin and bounds computed
/// from the placed vertices. Moving `rc` moves the mesh in grid space.
pub fn build3<T: TVertex3>(
	g: &mut dyn IGraphics,
	dto: &[ModelDto<T>; 16],
	rc: Recti,
	transform: Transform3f,
	fill: impl FnMut(i32, i32) -> bool,
) -> VertexIndexedMesh {
	let (vertices, indices) = geometry3(dto, rc, transform, fill);
	VertexIndexedMesh::new(g, Vec3f::ZERO, &vertices, &indices, BufferUsage::Static)
}

/// Combines the models at grid intersections into one vertex list and one index list.
///
/// Returns `(vertices, indices)` on the CPU. Each group of three indices describes
/// a triangle in the combined vertex list. Use [`build3`] to upload the result directly.
///
/// # Parameters
///
/// - `dto` contains 16 [models](ModelDto), indexed by the [four-bit mask](crate::d3::dual_grid#choosing-a-model).
///   Call [`ModelDto::validate`] to check the indices are valid.
/// - `rc` specifies the grid cells to cover. `Rect(x, y, w, h)` covers `w × h` cells
///   starting at `(x, y)`. To choose pieces at the boundary, the builder also samples
///   one cell beyond each edge. It calls `fill(i, j)` with `i ∈ [x − 1, x + w]` and
///   `j ∈ [y − 1, y + h]`. It may query the same cell more than once.
/// - `transform` maps each model into [local grid space](crate::d3::dual_grid#authoring-a-single-piece)
///   before placement. The transformed model should fit inside the unit square
///   centered on the intersection at `(0, 0)`, with X and Y each in `[−0.5, 0.5]`.
///   Z gives the height above the grid. Use `Transform3f::IDENTITY` if the models
///   already use these coordinates.
/// - `fill(x, y)` returns `true` for a filled cell and `false` for an empty cell.
///   Handle coordinates outside the map, for example by returning `false`.
///
/// See [Building the wall](crate::d3::dual_grid#building-the-wall) for a
/// complete example, from generating the 16 models to assembling the mesh.
pub fn geometry3<T: TVertex3>(
	dto: &[ModelDto<T>; 16],
	rc: Recti,
	transform: Transform3f,
	mut fill: impl FnMut(i32, i32) -> bool,
) -> (Vec<T>, Vec<u32>) {
	let mut vertices = Vec::new();
	let mut indices = Vec::new();
	let normal = transform.mat3().inverse().transpose();

	for y in rc.top()..=rc.bottom() {
		for x in rc.left()..=rc.right() {
			let mask = (fill(x - 1, y - 1) as usize)
				| (fill(x, y - 1) as usize) << 1
				| (fill(x, y) as usize) << 2
				| (fill(x - 1, y) as usize) << 3;
			let model = &dto[mask];
			if model.triangles.is_empty() {
				continue;
			}
			let add = vertices.len() as u32;
			let offset = Vec3(x as f32, y as f32, 0.0);
			let placement = Transform3f::translation(offset) * transform;
			vertices.extend(model.vertices.iter().map(|v| v.transform(placement, normal)));
			indices.extend(model.triangles.iter().flatten().map(|&i| i + add));
		}
	}

	(vertices, indices)
}
