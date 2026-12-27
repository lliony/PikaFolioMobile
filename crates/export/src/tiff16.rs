use super::*;
use moxcms::{ColorProfile, Layout};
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
    let cms = |e: moxcms::CmsError| PikaError::Encode(e.to_string());
    if opts.color_space != ColorSpace::Srgb {
        let transform = ColorProfile::new_srgb()
            .create_transform_16bit(Layout::Rgb, &profile, Layout::Rgb, Default::default())
            .map_err(cms)?;
        let mut buf = vec![0; w as usize * 3];
        for row in rgb.chunks_exact_mut(buf.len()) {
            token.check()?;
            buf.copy_from_slice(row);
            transform.transform(&buf, row).map_err(cms)?;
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
