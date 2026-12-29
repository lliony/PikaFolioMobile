package com.pikafolio.mobile.ffi

import android.content.ContentValues
import android.content.Context
import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.graphics.Matrix
import android.net.Uri
import android.provider.MediaStore
import com.pikafolio.mobile.media.Photo
import kotlinx.coroutines.*
import uniffi.pika_core.*
import java.io.File
import java.util.UUID

enum class FilmRecipe(val title: String, val parameters: String) {
    CHROME("CLASSIC CHROME", "DR 400    /    H -1    S +2    COLOR +1    WB 5200K"),
    NEGATIVE("CLASSIC NEG.", "DR 200    /    H -2    S +1    COLOR +2    WB 5600K"),
    PROVA("PROVA", "DR 100    /    H 0    S 0    COLOR 0    WB AUTO"),
    ACROS("ACROS+R", "DR 200    /    H +1    S +2    GRAIN STRONG    R")
}

private val chineseFontPath by lazy {
    listOf("NotoSansCJK-Regular.ttc", "NotoSansCJK-VF.ttc", "NotoSansSC-Regular.otf",
        "DroidSansFallback.ttf").map { File("/system/fonts", it) }
        .firstOrNull { it.isFile && it.canRead() }?.path
}

data class Mat(val kind: FrameKind = FrameKind.BRAND, val width: Float = 6f, val caption: Boolean = true,
    val watermark: String = "", val outside: Boolean = false, val captionText: String = "", val png: String? = null, val mask: String? = null,
    val brand: String? = null, val film120: Boolean = false, val phone: Boolean = false,
    val zoom: Double = 1.0, val recipe: FilmRecipe = FilmRecipe.CHROME, val subtitle: String = "",
    val panX: Double = 0.0, val panY: Double = 0.0, val bodyPng: String? = null,
    val captionLayout: CaptionLayout = CaptionLayout.CLASSIC, val watermarkStyle: WatermarkStyle = WatermarkStyle.TEXT,
    val watermarkSlot: Int = 8, val cameraId: String? = null, val finish: String? = null,
    val viewMode: String = "base",
    val lutPath: String? = null, val lutStrength: Float = 100f,
    val exposure: Float = 0f, val contrast: Float = 0f,
    val highlights: Float = 0f, val shadows: Float = 0f,
    val temp: Float = 0f, val tint: Float = 0f,
    val vibrance: Float = 0f, val saturation: Float = 0f) {
    val selection get() = DeviceSelection(cameraId ?: if (phone) "pikafolio-phone" else "auto",finish,viewMode)
    val position get() = WatermarkPosition.entries[if (outside) 9 + watermarkSlot.coerceIn(0,5) else watermarkSlot.coerceIn(0,8)]
    val film get() = kind == FrameKind.FILM
    val hasColor get() = lutPath != null || exposure != 0f || contrast != 0f || highlights != 0f ||
        shadows != 0f || temp != 0f || tint != 0f || vibrance != 0f || saturation != 0f
    fun resetColor() = copy(lutPath = null, lutStrength = 100f, exposure = 0f, contrast = 0f,
        highlights = 0f, shadows = 0f, temp = 0f, tint = 0f, vibrance = 0f, saturation = 0f)
    fun spec() = FrameSpec(kind, width.toDouble(), if (film) 0x191919ffu else 0xffffffffu, 2.2, caption)
}

fun Context.deviceStore() = DeviceStoreHandle(filesDir.resolve("devices.sqlite").path)
fun Context.lutsDir(): String = filesDir.resolve("luts").apply { mkdirs() }.path

object CoreBridge {
    val linked by lazy {
        try { pikaCoreVersion().isNotBlank() } catch (_: LinkageError) { false }
    }

    // ImageDecoder 先应用 EXIF 方向，手动编辑在显示坐标系完成。
    suspend fun bitmap(context: Context, photo: Photo, edge: Int): Bitmap = withContext(Dispatchers.IO) {
        val source = if (photo.uri.startsWith("file:///android_asset/"))
            ImageDecoder.createSource(context.assets, photo.uri.substringAfter("android_asset/"))
        else ImageDecoder.createSource(context.contentResolver, Uri.parse(photo.uri))
        val raw = ImageDecoder.decodeBitmap(source) { decoder, info, _ ->
            val w = info.size.width
            val h = info.size.height
            if (edge == 0) require(w.toLong() * h <= 50_000_000L) { "源图超出内存上限" }
            val scale = if (edge == 0) 1.0 else minOf(1.0, edge.toDouble() / maxOf(w, h))
            decoder.setTargetSize(maxOf(1, (w * scale).toInt()), maxOf(1, (h * scale).toInt()))
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            decoder.setTargetColorSpace(android.graphics.ColorSpace.get(android.graphics.ColorSpace.Named.SRGB))
        }
        val swapped = photo.rotation % 180 != 0
        val width = (raw.width * if (swapped) photo.crop.h else photo.crop.w).toInt().coerceIn(1,raw.width)
        val height = (raw.height * if (swapped) photo.crop.w else photo.crop.h).toInt().coerceIn(1,raw.height)
        Bitmap.createBitmap(raw, (raw.width-width)/2, (raw.height-height)/2, width, height,
            Matrix().apply { postRotate(photo.rotation.toFloat()) }, true)
    }

    private fun metadata(file: File, p: Photo): Pair<String, String> {
        if (p.uri.startsWith("file:///android_asset/") && p.camera.isNotEmpty()) return p.camera to "${p.camera}  35mm\n${p.exif.replace("ƒ","f")}"
        return runCatching {
            val exif = android.media.ExifInterface(file.path)
            fun attr(key: String) = exif.getAttribute(key).orEmpty()
            val camera = listOf(attr("Model"),attr("LensModel")).filter { it.isNotBlank() }.joinToString("  ")
            val focal = exif.getAttributeDouble("FocalLength",0.0)
            val time = exif.getAttributeDouble("ExposureTime",0.0)
            val params = listOfNotNull(
                if (focal > 0) "${focal.toInt()}mm" else null,
                attr("FNumber").takeIf { it.isNotEmpty() }?.let { "f/$it" },
                if (time in 0.000001..0.5) "1/${kotlin.math.round(1/time).toInt()}s" else if (time>0) "${time}s" else null,
                attr("ISOSpeedRatings").takeIf { it.isNotEmpty() }?.let { "ISO $it" }
            ).joinToString("  ")
            val brand = attr("Make").ifBlank { attr("Model") }
            brand to listOf(camera,params).filter { it.isNotEmpty() }.joinToString("\n")
        }.getOrDefault("" to "")
    }

    private suspend fun stage(context: Context, dir: File, index: Int, p: Photo, edge: Int): PhotoSource {
        val file = File(dir,"input-$index")
        val edits = p.edits()
        if (p.uri.startsWith("file:///android_asset/") || p.type in listOf("JPEG","JPG","PNG","WEBP")) {
            val stream = if (p.uri.startsWith("file:///android_asset/")) context.assets.open(p.uri.substringAfter("android_asset/"))
                else checkNotNull(context.contentResolver.openInputStream(Uri.parse(p.uri)))
            stream.use { input -> file.outputStream().use { input.copyTo(it) } }
            edits.exifOriented = false
        } else {
            file.outputStream().use {
                check(bitmap(context,p.copy(rotation = 0,crop = com.pikafolio.mobile.media.fullCrop()),edge).compress(Bitmap.CompressFormat.PNG,100,it))
            }
        }
        return PhotoSource(file.path,edits)
    }

    private fun frameJob(context: Context, photo: Photo, src: PhotoSource, mat: Mat): FrameJob {
        // 旧草稿仅可引用本应用当年导入的机身副本。
        val legacyBody = mat.bodyPng?.let { path ->
            val file = File(path).canonicalFile
            require(file.parentFile == context.filesDir.canonicalFile && file.name.startsWith("mark-") &&
                file.extension == "png") { "旧机身路径无效，请重新选择" }
            file.path
        }
        val (brand, caption) = metadata(File(src.path), photo)
        val auto = caption.ifBlank { "${photo.day}   ${photo.type}" }
        val title = mat.captionText.ifBlank { auto.substringBefore('\n') }
        val detail = mat.subtitle.ifBlank { auto.substringAfter('\n',"") }
        val text = listOf(title,detail).filter { it.isNotBlank() }.joinToString("\n")
        return FrameJob("photo",src,mat.spec(),text,mat.watermark,mat.outside,
            FrameStyle(mat.brand ?: brand, chineseFontPath, mat.png, false, photo.day.toString(),
                mat.recipe.title, mat.recipe.parameters, mat.film120, mat.phone, legacyBody, mat.mask, mat.zoom, mat.panX, mat.panY,
                mat.captionLayout, mat.watermarkStyle.takeIf { mat.watermark.isNotBlank() }, mat.position,
                mat.selection.takeIf { mat.bodyPng == null }, photo.camera,
                mat.lutPath, mat.lutStrength.toDouble(), mat.exposure.toDouble(), mat.contrast.toDouble(),
                mat.highlights.toDouble(), mat.shadows.toDouble(), mat.temp.toDouble(), mat.tint.toDouble(),
                mat.vibrance.toDouble(), mat.saturation.toDouble()), photo.name)
    }

    suspend fun send(context: Context, session: QuickClient, db: CatalogHandle, photo: Photo, mat: Mat,
                     delivery: Delivery): Boolean = withContext(Dispatchers.IO) {
        val dir = File(context.cacheDir,UUID.randomUUID().toString())
        try {
            check(dir.mkdirs())
            val src = if (delivery == Delivery.ORIGINAL) {
                val file = File(dir,"source")
                val input = if (photo.uri.startsWith("file:///android_asset/")) context.assets.open(photo.uri.substringAfter("android_asset/"))
                    else checkNotNull(context.contentResolver.openInputStream(Uri.parse(photo.uri)))
                input.use { stream -> file.outputStream().use { stream.copyTo(it) } }
                PhotoSource(file.path,photo.edits())
            } else stage(context,dir,0,photo,if (delivery == Delivery.PREVIEW2048) 2048 else 0)
            val devices = if (delivery == Delivery.RENDERED_JPG && mat.kind == FrameKind.CAMERA_FLIP) context.deviceStore() else null
            devices.use {
                val item = QuickUpload(photo.name,frameJob(context,photo,src,mat),delivery,it)
                session.sendBatch(listOf(item),dir.path,db).single().error == null
            }
        } catch (e: CancellationException) { throw e }
        catch (_: Exception) {
            db.recordQuickTransfer("send",session.peer(),photo.name,0uL,"failed","原文件不可用，请检查授权")
            false
        } finally { dir.deleteRecursively() }
    }

    // 预览和导出共享同一个 Rust 合成入口。每次只发布成功完成的副本。
    suspend fun render(context: Context, photos: List<Photo>, mat: Mat, layout: CollageKind?, edge: Int,
        format: FileFormat, quality: Int, token: ExportToken, preview: Boolean, displayP3: Boolean = false,
        preserveExif: Boolean = true, adobe: Boolean = false, movie: Uri? = null,
        layers: List<Layer>? = null, nameTemplate: String? = null, sequence: UInt? = null,
        retain: ((File) -> Unit)? = null): Bitmap? = withContext(Dispatchers.IO) {
        check(linked)
        val dir = File(if (preview) context.cacheDir.resolve("previews") else context.cacheDir, UUID.randomUUID().toString())
        check(dir.mkdirs())
        try {
            val sources = photos.mapIndexed { i,p -> ensureActive(); stage(context,dir,i,p,edge) }
            ensureActive()
            val output = if (layout == null) {
                val src = sources.single()
                val photo = photos.single()
                val job = frameJob(context,photo,src,mat).copy(sequence = sequence)
                val devices = if (mat.kind == FrameKind.CAMERA_FLIP) context.deviceStore() else null
                val row = devices.use {
                    exportBatch(listOf(job),dir.path,mat.spec(),OutputSpec(format,quality.toUByte(),edge.toUInt(),
                        displayP3,preserveExif && !preview,adobe),null,token,nameTemplate,it).single()
                }
                File(checkNotNull(row.outputPath) { row.failure ?: "渲染失败" })
            } else {
                val file = File(dir,"collage")
                val spec = CollageSpec(layout,edge.toUInt(),(edge/40).toUInt(),(edge/100).toUInt(),0xffffffffu,displayP3,layers)
                renderCollageToFile(sources,file.path,spec,format,quality.toUByte(),token)
                file
            }
            ensureActive()
            if (preview) checkNotNull(android.graphics.BitmapFactory.decodeFile(output.path))
            else {
                val result = if (movie != null && format == FileFormat.JPG && layout == null) {
                    val clip = File(dir,"clip.mp4")
                    checkNotNull(context.contentResolver.openInputStream(movie)).use { stream ->
                        clip.outputStream().use { stream.copyTo(it) }
                    }
                    val packed = File(dir,"motion.jpg")
                    packMotionPhoto(output.path,clip.path,packed.path,-1L)
                    check(inspectMotionPhoto(packed.path).videoLength == clip.length().toULong())
                    packed
                } else output
                ensureActive()
                val name = if (layout == null) output.name else "PikaFolio-${dir.name}.${format.name.lowercase()}"
                publish(context,result,format,name)
                if (retain != null) {
                    val root = context.cacheDir.resolve("shared-exports")
                    val share = root.resolve(dir.name).resolve(name)
                    if (share.parentFile?.mkdirs() == true && result.renameTo(share)) retain(share)
                }
                null
            }
        } finally {
            dir.deleteRecursively()
        }
    }

    private fun publish(context: Context, output: File, format: FileFormat, name: String) {
        val resolver = context.contentResolver
        val ext = when (format) { FileFormat.JPG -> "jpeg"; FileFormat.TIFF16 -> "tiff"; else -> format.name.lowercase() }
        val values = ContentValues().apply {
            put(MediaStore.Images.Media.DISPLAY_NAME, name)
            put(MediaStore.Images.Media.MIME_TYPE, "image/$ext")
            put(MediaStore.Images.Media.RELATIVE_PATH, "Pictures/PikaFolio")
            put(MediaStore.Images.Media.IS_PENDING, 1)
        }
        val uri = checkNotNull(resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values))
        try {
            checkNotNull(resolver.openOutputStream(uri)).use { out -> output.inputStream().use { it.copyTo(out) } }
            values.clear()
            values.put(MediaStore.Images.Media.IS_PENDING, 0)
            check(resolver.update(uri, values, null, null) == 1)
        } catch (e: Exception) {
            resolver.delete(uri, null, null)
            throw e
        }
    }
}
