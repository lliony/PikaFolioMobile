use pika_domain::{PikaError, Result};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
};
const XMP: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const INVALID: PikaError = PikaError::Invalid("JPEG 或动态照片容器无效");
fn check_video(f: &mut File, len: u64) -> Result<()> {
    let mut header = [0; 12];
    f.read_exact(&mut header)?;
    let size = u32::from_be_bytes(header[..4].try_into().unwrap()) as u64;
    if &header[4..8] != b"ftyp" || size < 12 || size >= len {
        return Err(PikaError::Invalid("需要含 ftyp 的 MP4"));
    }
    f.seek(SeekFrom::Current(-12))?;
    Ok(())
}
fn write(jpeg: &Path, out: &Path, description: &str, video: Option<File>) -> Result<()> {
    let mut src = File::open(jpeg)?;
    let mut sig = [0; 2];
    src.read_exact(&mut sig)?;
    if sig != [255, 216] {
        return Err(INVALID);
    }
    src.seek(SeekFrom::End(-2))?;
    src.read_exact(&mut sig)?;
    if sig != [255, 217] {
        return Err(INVALID);
    }
    src.seek(SeekFrom::Start(2))?;
    let xml = format!(
        r##"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" {description}</rdf:Description></rdf:RDF></x:xmpmeta>"##
    );
    let n = u16::try_from(xml.len() + XMP.len() + 2).map_err(|_| INVALID)?;
    let mut tmp = tempfile::NamedTempFile::new_in(out.parent().unwrap_or(Path::new(".")))?;
    tmp.write_all(&[255, 216, 255, 225])?;
    tmp.write_all(&n.to_be_bytes())?;
    tmp.write_all(XMP)?;
    tmp.write_all(xml.as_bytes())?;
    // 仅替换旧 XMP，保留原 JPEG 压缩数据、EXIF 及 ICC。
    loop {
        let mut head = [0; 4];
        src.read_exact(&mut head)?;
        if head[0] != 255 {
            return Err(INVALID);
        }
        if head[1] == 218 {
            tmp.write_all(&head)?;
            io::copy(&mut src, &mut tmp)?;
            break;
        }
        let size = u16::from_be_bytes([head[2], head[3]])
            .checked_sub(2)
            .ok_or(INVALID)?;
        let mut buf = vec![0; size as usize];
        src.read_exact(&mut buf)?;
        if head[1] != 225 || !buf.starts_with(XMP) {
            tmp.write_all(&head)?;
            tmp.write_all(&buf)?
        }
    }
    if let Some(mut f) = video {
        io::copy(&mut f, &mut tmp)?;
    }
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(out).map_err(|e| e.error)?;
    Ok(())
}
pub fn pack_motion_photo(jpeg: &Path, mp4: &Path, out: &Path, ts: i64) -> Result<()> {
    if ts < -1 {
        return Err(PikaError::Invalid("时间戳"));
    }
    let mut video = File::open(mp4)?;
    let len = video.metadata()?.len();
    check_video(&mut video, len)?;
    write(
        jpeg,
        out,
        &format!(
            r#"xmlns:Camera="http://ns.google.com/photos/1.0/camera/" xmlns:Container="http://ns.google.com/photos/1.0/container/" xmlns:Item="http://ns.google.com/photos/1.0/container/item/" Camera:MotionPhoto="1" Camera:MotionPhotoVersion="1" Camera:MotionPhotoPresentationTimestampUs="{ts}"><Container:Directory><rdf:Seq><rdf:li rdf:parseType="Resource"><Container:Item Item:Mime="image/jpeg" Item:Semantic="Primary"/></rdf:li><rdf:li rdf:parseType="Resource"><Container:Item Item:Mime="video/mp4" Item:Semantic="MotionPhoto" Item:Length="{len}"/></rdf:li></rdf:Seq></Container:Directory>"#
        ),
        Some(video),
    )
}
pub fn inspect_motion_photo(path: &Path) -> Result<(u64, i64)> {
    let mut f = File::open(path)?;
    let mut h = [0; 6];
    f.read_exact(&mut h)?;
    if h[..4] != [255, 216, 255, 225] {
        return Err(INVALID);
    }
    let mut data = vec![
        0;
        u16::from_be_bytes([h[4], h[5]])
            .checked_sub(2)
            .ok_or(INVALID)? as usize
    ];
    f.read_exact(&mut data)?;
    let xml = std::str::from_utf8(data.strip_prefix(XMP).ok_or(INVALID)?).map_err(|_| INVALID)?;
    let attr = |key: &str| {
        xml.split_once(&format!("{key}=\""))
            .and_then(|x| x.1.split_once('"'))
            .map(|x| x.0)
            .ok_or(INVALID)
    };
    if attr("Camera:MotionPhoto")? != "1"
        || attr("Camera:MotionPhotoVersion")? != "1"
        || !xml.contains("video/mp4")
    {
        return Err(INVALID);
    }
    let len: u64 = attr("Item:Length")?.parse().map_err(|_| INVALID)?;
    let ts: i64 = attr("Camera:MotionPhotoPresentationTimestampUs")?
        .parse()
        .map_err(|_| INVALID)?;
    let off = f.metadata()?.len().checked_sub(len).ok_or(INVALID)?;
    if off < f.stream_position()? + 2 || ts < -1 {
        return Err(INVALID);
    }
    f.seek(SeekFrom::Start(off - 2))?;
    let mut end = [0; 2];
    f.read_exact(&mut end)?;
    if end != [255, 217] {
        return Err(INVALID);
    }
    check_video(&mut f, len)?;
    Ok((len, ts))
}
pub fn tag_live_photo_still(jpeg: &Path, out: &Path, id: &str) -> Result<()> {
    if id.is_empty()
        || id.len() > 128
        || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err(PikaError::Invalid("配对标识"));
    }
    write(
        jpeg,
        out,
        &format!(
            r#"xmlns:apple="http://ns.apple.com/quicktime/1.0/" apple:com.apple.quicktime.content.identifier="{id}">"#
        ),
        None,
    )
}
