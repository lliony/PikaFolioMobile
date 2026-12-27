use super::*;
use moxcms::ColorProfile;
use tiff::{
    encoder::{colortype::RGB16, TiffEncoder},
    tags::Tag,
};
pub(super) fn save(
    src: DynamicImage,
    spec: &BorderSpec,
    path: &Path,
    opts: &ExportOptions,
    token: &CancelToken,
) -> Result<RenderPlan> {
    let plan =
        pika_render::compute_render_plan(src.width(), src.height(), spec, opts.target_long_edge)?;
    let (w, h) = (plan.canvas_width, plan.canvas_height);
    let mut rgb = if (w, h) == (src.width(), src.height()) {
        src.into_rgb16()
    } else {
        src.resize_exact(w, h, image::imageops::FilterType::Lanczos3)
            .into_rgb16()
    };
    let profile = match opts.color_space {
        ColorSpace::Srgb => ColorProfile::new_srgb(),
        ColorSpace::DisplayP3 => ColorProfile::new_display_p3(),
        ColorSpace::AdobeRgb => ColorProfile::new_adobe_rgb(),
    };
    if opts.color_space != ColorSpace::Srgb {
        for row in rgb.rows_mut() {
            token.check()?;
            for pixel in row {
                pixel.0 = pika_render::convert_srgb(
                    pixel.0.map(|v| f64::from(v) / 65535.),
                    opts.color_space,
                )
                .map(|v| (v * 65535.).round() as u16);
            }
        }
    }
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    let err = |e: tiff::TiffError| PikaError::Encode(e.to_string());
    let icc = profile_bytes(profile)?;
    let mut enc = TiffEncoder::new(tmp.as_file_mut()).map_err(err)?;
    let mut img = enc.new_image::<RGB16>(w, h).map_err(err)?;
    img.encoder()
        .write_tag(Tag::IccProfile, icc.as_slice())
        .map_err(err)?;
    img.write_data(&rgb).map_err(err)?;
    tmp.as_file().sync_all()?;
    token.check()?;
    tmp.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(plan)
}
