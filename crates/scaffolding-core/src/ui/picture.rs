//! Map pictures: an image file, image bytes or an image URL as a wall of maps (the `images`
//! feature).
//!
//! A `MapPicture` has the tiles of an image: `columns` x `rows` canvases of 128 x 128 pixels. You
//! give the column count, and the row count comes from the shape of the image. The image keeps
//! its shape: it is scaled to fit the wall and centered, and the area around it has no color.
//!
//! Decoding and dithering take time for a large image, so do them off the game loop. Then add the
//! maps on the game loop with `Maps::create_picture`:
//!
//! ```ignore
//! ctx.scheduler.spawn_async_then(MapPicture::download(url, 2, Dither::FloydSteinberg), move |ctx, picture| {
//!     match picture {
//!         Ok(picture) => {
//!             let maps = ctx.maps.create_picture(picture);
//!             // Give the items of `maps` to a player. The first map is at the top left.
//!         }
//!         Err(e) => log::warn!("Cannot make the picture: {e}"),
//!     }
//! });
//! ```
//!
//! `MapPicture::decode` reads image bytes (for example an upload), and `MapPicture::open` reads a
//! file. Both block, so call them in `tokio::task::spawn_blocking` for large images.

use super::map::{Dither, MAP_SIZE, MapCanvas, MapData, MapId, MapImageError, Maps};
use image::imageops::{self, FilterType};
use image::{ImageReader, Limits, RgbaImage};
use std::fmt;
use std::io::Cursor;
use std::path::Path;
use std::time::Duration;

/// The most maps on one side of a picture: a picture has at most 16 x 16 maps.
pub const MAX_PICTURE_SIDE: usize = 16;

/// The largest image file that `MapPicture` reads or downloads: 32 MiB.
pub const MAX_IMAGE_BYTES: usize = 32 * 1024 * 1024;

/// The largest width and height of an image that `MapPicture` decodes.
pub const MAX_IMAGE_SIDE: u32 = 16_384;

/// The time limit of a download.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(20);

/// An error when `MapPicture` makes a picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PictureError {
	/// The column count is 0 or more than `MAX_PICTURE_SIDE`.
	Columns(usize),
	/// The image file is larger than `MAX_IMAGE_BYTES`.
	TooLarge,
	/// The bytes are not an image in a supported format (PNG, JPEG, GIF, WebP or BMP), or the
	/// image is larger than `MAX_IMAGE_SIDE`.
	Decode(String),
	/// The image cannot become maps.
	Image(MapImageError),
	/// The file cannot be read.
	Io(String),
	/// The URL is not a valid HTTP or HTTPS URL.
	Url(String),
	/// The download failed.
	Download(String),
}

impl fmt::Display for PictureError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			PictureError::Columns(columns) => write!(f, "the width must be 1 to {MAX_PICTURE_SIDE} maps, not {columns}"),
			PictureError::TooLarge => write!(f, "the image file is larger than {} MiB", MAX_IMAGE_BYTES / (1024 * 1024)),
			PictureError::Decode(e) => write!(f, "cannot read the image: {e}"),
			PictureError::Image(e) => write!(f, "cannot draw the image: {e}"),
			PictureError::Io(e) => write!(f, "cannot read the file: {e}"),
			PictureError::Url(e) => write!(f, "the URL is not valid: {e}"),
			PictureError::Download(e) => write!(f, "cannot download the image: {e}"),
		}
	}
}

impl std::error::Error for PictureError {}

impl From<MapImageError> for PictureError {
	fn from(e: MapImageError) -> Self {
		PictureError::Image(e)
	}
}

/// An image as `columns` x `rows` map canvases. Make the maps with `Maps::create_picture`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapPicture {
	columns: usize,
	rows: usize,
	tiles: Vec<MapCanvas>,
}

impl MapPicture {
	/// An image file in memory (PNG, JPEG, GIF, WebP or BMP), `columns` maps wide. The format
	/// comes from the bytes. A GIF gives its first frame.
	pub fn decode(bytes: &[u8], columns: usize, dither: Dither) -> Result<Self, PictureError> {
		check_columns(columns)?;
		if bytes.len() > MAX_IMAGE_BYTES {
			return Err(PictureError::TooLarge);
		}
		let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|e| PictureError::Decode(e.to_string()))?;
		let mut limits = Limits::default();
		limits.max_image_width = Some(MAX_IMAGE_SIDE);
		limits.max_image_height = Some(MAX_IMAGE_SIDE);
		reader.limits(limits);
		let image = reader.decode().map_err(|e| PictureError::Decode(e.to_string()))?;
		Self::from_image(&image.to_rgba8(), columns, dither)
	}

	/// An image file on disk, `columns` maps wide. See `decode`.
	pub fn open(path: impl AsRef<Path>, columns: usize, dither: Dither) -> Result<Self, PictureError> {
		let path = path.as_ref();
		let size = std::fs::metadata(path).map_err(|e| PictureError::Io(format!("{}: {e}", path.display())))?.len();
		if size > MAX_IMAGE_BYTES as u64 {
			return Err(PictureError::TooLarge);
		}
		let bytes = std::fs::read(path).map_err(|e| PictureError::Io(format!("{}: {e}", path.display())))?;
		Self::decode(&bytes, columns, dither)
	}

	/// Download an image over HTTP or HTTPS and make it `columns` maps wide. The decoding runs
	/// on a blocking thread, so this future does not block the runtime. Do not give it URLs from
	/// players that you do not trust: the server makes the request.
	pub async fn download(url: impl Into<String>, columns: usize, dither: Dither) -> Result<Self, PictureError> {
		check_columns(columns)?;
		let bytes = download_bytes(&url.into()).await?;
		tokio::task::spawn_blocking(move || Self::decode(&bytes, columns, dither)).await.map_err(|e| PictureError::Decode(e.to_string()))?
	}

	/// An RGBA image, `columns` maps wide. `rgba` has 4 bytes for each pixel, row by row.
	pub fn from_rgba(width: usize, height: usize, rgba: &[u8], columns: usize, dither: Dither) -> Result<Self, PictureError> {
		check_columns(columns)?;
		let (Ok(w), Ok(h)) = (u32::try_from(width), u32::try_from(height)) else {
			return Err(PictureError::Decode("the image is too large".to_string()));
		};
		let image = RgbaImage::from_raw(w, h, rgba.to_vec()).ok_or(MapImageError::WrongLength {
			expected: width.saturating_mul(height).saturating_mul(4),
			actual: rgba.len(),
		})?;
		Self::from_image(&image, columns, dither)
	}

	fn from_image(image: &RgbaImage, columns: usize, dither: Dither) -> Result<Self, PictureError> {
		let (width, height) = (image.width() as usize, image.height() as usize);
		if width == 0 || height == 0 {
			return Err(MapImageError::Empty.into());
		}
		let rows = rows_for(width, height, columns);
		let (wall_width, wall_height) = (columns * MAP_SIZE, rows * MAP_SIZE);

		// Scale the image to fit the wall and keep its shape, then center it.
		let scale = f64::min(wall_width as f64 / width as f64, wall_height as f64 / height as f64);
		let fit_width = ((width as f64 * scale).round() as u32).clamp(1, wall_width as u32);
		let fit_height = ((height as f64 * scale).round() as u32).clamp(1, wall_height as u32);
		let filter = if scale < 1.0 { FilterType::Triangle } else { FilterType::Nearest };
		let scaled = imageops::resize(image, fit_width, fit_height, filter);
		let mut wall = RgbaImage::new(wall_width as u32, wall_height as u32);
		let x = (wall_width as u32 - fit_width) / 2;
		let y = (wall_height as u32 - fit_height) / 2;
		imageops::overlay(&mut wall, &scaled, i64::from(x), i64::from(y));

		let tiles = MapCanvas::tiles_from_rgba(wall_width, wall_height, wall.as_raw(), columns, rows, dither)?;
		Ok(Self {
			columns,
			rows,
			tiles,
		})
	}

	/// The width of the picture in maps.
	pub fn columns(&self) -> usize {
		self.columns
	}

	/// The height of the picture in maps.
	pub fn rows(&self) -> usize {
		self.rows
	}

	/// The canvases, in rows: the first one is at the top left, and canvas `column + row *
	/// columns` is at that column and row.
	pub fn tiles(&self) -> &[MapCanvas] {
		&self.tiles
	}

	/// The canvas at a column and a row, or `None` outside the picture.
	pub fn tile(&self, column: usize, row: usize) -> Option<&MapCanvas> {
		if column >= self.columns || row >= self.rows {
			return None;
		}
		self.tiles.get(column + row * self.columns)
	}

	pub fn into_tiles(self) -> Vec<MapCanvas> {
		self.tiles
	}
}

impl Maps {
	/// Add a locked map for each tile of a picture. The IDs are in the order of
	/// `MapPicture::tiles`: in rows, from the top left.
	pub fn create_picture(&mut self, picture: MapPicture) -> Vec<MapId> {
		picture.into_tiles().into_iter().map(|tile| self.create(MapData::with_canvas(tile).locked(true))).collect()
	}
}

fn check_columns(columns: usize) -> Result<(), PictureError> {
	if columns == 0 || columns > MAX_PICTURE_SIDE {
		return Err(PictureError::Columns(columns));
	}
	Ok(())
}

/// The row count that keeps the shape of a `width` x `height` image on `columns` maps.
fn rows_for(width: usize, height: usize, columns: usize) -> usize {
	let rows = (columns.saturating_mul(height) + width / 2) / width.max(1);
	rows.clamp(1, MAX_PICTURE_SIDE)
}

/// Download at most `MAX_IMAGE_BYTES` from an HTTP or HTTPS URL.
async fn download_bytes(url: &str) -> Result<Vec<u8>, PictureError> {
	let url = reqwest::Url::parse(url.trim()).map_err(|e| PictureError::Url(e.to_string()))?;
	if !matches!(url.scheme(), "http" | "https") {
		return Err(PictureError::Url(format!("the scheme must be http or https, not {}", url.scheme())));
	}
	let client = reqwest::Client::builder().timeout(DOWNLOAD_TIMEOUT).build().map_err(|e| PictureError::Download(e.to_string()))?;
	let mut response = client.get(url).send().await.map_err(|e| PictureError::Download(e.to_string()))?;
	if !response.status().is_success() {
		return Err(PictureError::Download(format!("the server sent {}", response.status())));
	}
	if response.content_length().is_some_and(|length| length > MAX_IMAGE_BYTES as u64) {
		return Err(PictureError::TooLarge);
	}
	let mut bytes = Vec::new();
	while let Some(chunk) = response.chunk().await.map_err(|e| PictureError::Download(e.to_string()))? {
		if bytes.len() + chunk.len() > MAX_IMAGE_BYTES {
			return Err(PictureError::TooLarge);
		}
		bytes.extend_from_slice(&chunk);
	}
	Ok(bytes)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::ui::map::MapColor;

	/// A PNG file of a `width` x `height` image of one color.
	fn png(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
		let image = RgbaImage::from_pixel(width, height, image::Rgba(rgba));
		let mut bytes = Vec::new();
		image.write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png).unwrap();
		bytes
	}

	#[test]
	fn rows_keep_the_shape() {
		assert_eq!(rows_for(100, 100, 1), 1);
		assert_eq!(rows_for(1920, 1080, 1), 1);
		assert_eq!(rows_for(1920, 1080, 4), 2);
		assert_eq!(rows_for(100, 300, 2), 6);
		assert_eq!(rows_for(1, 1000, 16), MAX_PICTURE_SIDE);
	}

	#[test]
	fn a_png_becomes_maps() {
		let picture = MapPicture::decode(&png(300, 150, [255, 255, 255, 255]), 2, Dither::None).unwrap();
		assert_eq!((picture.columns(), picture.rows()), (2, 1));
		assert_eq!(picture.tiles().len(), 2);
		let white = MapColor::nearest([255, 255, 255]);
		assert_eq!(picture.tile(0, 0).and_then(|t| t.get(0, 0)), Some(white));
		assert_eq!(picture.tile(1, 0).and_then(|t| t.get(127, 127)), Some(white));
		assert!(picture.tile(2, 0).is_none());
	}

	#[test]
	fn a_wide_image_is_centered() {
		// 2:1 on one map: the image fills the middle 64 rows. The rows above and below have no color.
		let picture = MapPicture::decode(&png(200, 100, [255, 0, 0, 255]), 1, Dither::None).unwrap();
		let tile = picture.tile(0, 0).unwrap();
		assert_eq!(tile.get(64, 0), Some(MapColor::NONE));
		assert_eq!(tile.get(64, 127), Some(MapColor::NONE));
		assert_eq!(tile.get(64, 64), Some(MapColor::nearest([255, 0, 0])));
	}

	#[test]
	fn bad_input_is_an_error() {
		assert!(matches!(MapPicture::decode(b"not an image", 1, Dither::None), Err(PictureError::Decode(_))));
		assert_eq!(MapPicture::decode(&png(1, 1, [0; 4]), 0, Dither::None), Err(PictureError::Columns(0)));
		assert_eq!(MapPicture::decode(&png(1, 1, [0; 4]), 17, Dither::None), Err(PictureError::Columns(17)));
		assert!(matches!(MapPicture::from_rgba(2, 2, &[0; 3], 1, Dither::None), Err(PictureError::Image(_))));
	}

	#[test]
	fn create_picture_adds_locked_maps() {
		let mut maps = Maps::default();
		let picture = MapPicture::decode(&png(256, 256, [0, 0, 255, 255]), 2, Dither::None).unwrap();
		let ids = maps.create_picture(picture);
		assert_eq!(ids.len(), 4);
		assert!(ids.iter().all(|id| maps.get(*id).is_some_and(|map| map.is_locked())));
	}

	#[tokio::test]
	async fn download_rejects_other_schemes() {
		assert!(matches!(MapPicture::download("file:///etc/passwd", 1, Dither::None).await, Err(PictureError::Url(_))));
		assert!(matches!(MapPicture::download("not a url", 1, Dither::None).await, Err(PictureError::Url(_))));
	}
}
