package com.pikafolio.mobile.ffi

import com.pikafolio.mobile.media.Photo
import uniffi.pika_core.*

fun Photo.edits(): AssetEdits {
    return AssetEdits(rotation.toUShort(), crop,
        rating.toUByte(),flag.toByte(),queued,true)
}

suspend fun CatalogHandle.importPhoto(context: android.content.Context, photo: Photo): Photo {
    val item = upsert(photo.uri,photo.name,photo.takenAt,photo.edits())
    val edit = item.edits
    val hash = item.dhash ?: if (photo.kind == "video") null else try {
        val bitmap = CoreBridge.bitmap(context,photo.copy(rotation = 0,crop = com.pikafolio.mobile.media.fullCrop()),96)
        val bytes = java.io.ByteArrayOutputStream()
        bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG,100,bytes)
        computeDhash(bytes.toByteArray())
    } catch (e: kotlinx.coroutines.CancellationException) { throw e }
    catch (_: Exception) { null }
    var camera = photo.camera
    var lens = photo.lens
    var embedded = false
    if (photo.kind != "video" && !photo.uri.startsWith("file:///android_asset/")) {
        runCatching {
            context.contentResolver.openInputStream(android.net.Uri.parse(photo.uri))?.use {
                val exif = android.media.ExifInterface(it)
                camera = exif.getAttribute("Model").orEmpty()
                lens = exif.getAttribute("LensModel").orEmpty()
                val xmp = exif.getAttribute("Xmp").orEmpty()
                embedded = "MotionPhoto" in xmp || "MicroVideoOffset" in xmp
            }
        }
        if (!embedded && photo.uri.startsWith("file:")) embedded = runCatching {
            inspectMotionPhoto(checkNotNull(android.net.Uri.parse(photo.uri).path)).videoLength > 0uL
        }.getOrDefault(false)
    }
    val kind = when {
        photo.kind == "video" -> "video"
        photo.video != null || photo.type == "LIVE" || embedded -> "live"
        photo.type.contains("RAW") -> "raw"
        else -> mediaKind(item.filename)
    }
    setMetadata(item.id,camera,lens,kind,hash)
    return photo.copy(catalogId = item.id, name = item.filename, camera = camera, lens = lens, dhash = hash,
        embedded = embedded, kind = kind, type = if (kind == "live") "LIVE" else photo.type, rotation = edit.rotationDeg.toInt(), rating = edit.rating.toInt(),
        flag = edit.flag.toInt(), queued = edit.queued, crop = edit.crop)
}

fun CatalogHandle.members(album: Long) =
    search(SearchFilter(0u,null,null,"",album,"",emptyList(),OrderBy.DATE,true)).map { it.sourceId }.toSet()

fun Mat.encode() = org.json.JSONObject().apply {
    put("kind",kind.name)
    put("width",width.toDouble())
    put("caption",caption)
    put("captionText",captionText)
    put("watermark",watermark)
    put("outside",outside)
    put("png",png)
    put("mask",mask)
    put("subtitle",subtitle)
    put("brand",brand)
    put("film120",film120)
    put("phone",phone)
    put("zoom",zoom)
    put("panX",panX)
    put("panY",panY)
    put("bodyPng",bodyPng)
    put("cameraId",cameraId)
    put("finish",finish)
    put("viewMode",viewMode)
    put("captionLayout",captionLayout.name)
    put("watermarkStyle",watermarkStyle.name)
    put("watermarkSlot",watermarkSlot)
    put("recipe",recipe.name)
    if (lutPath != null) put("lutPath",lutPath)
    put("lutStrength",lutStrength.toDouble())
    put("exposure",exposure.toDouble())
    put("contrast",contrast.toDouble())
    put("highlights",highlights.toDouble())
    put("shadows",shadows.toDouble())
    put("temp",temp.toDouble())
    put("tint",tint.toDouble())
    put("vibrance",vibrance.toDouble())
    put("saturation",saturation.toDouble())
}

fun CatalogHandle.loadFrames(draft: String?): Pair<Mat,Map<String,Mat>> {
    val json = draft ?: preference("frames") ?: return Mat() to emptyMap()
    val data = org.json.JSONObject(json)
    val items = data.getJSONObject("items")
    return readFrame(data.getJSONObject("global")) to items.keys().asSequence().associateWith { readFrame(items.getJSONObject(it)) }
}

fun readFrame(obj: org.json.JSONObject) = Mat(FrameKind.valueOf(obj.getString("kind")),obj.getDouble("width").toFloat(),
        obj.getBoolean("caption"),obj.getString("watermark"),obj.getBoolean("outside"),obj.getString("captionText"),obj.optString("png").ifBlank { null },obj.optString("mask").ifBlank { null },
        brand = obj.optString("brand").ifBlank { null }, film120 = obj.optBoolean("film120"),
        phone = obj.optBoolean("phone"), zoom = obj.optDouble("zoom",1.0),
        panX = obj.optDouble("panX",0.0), panY = obj.optDouble("panY",0.0),
        bodyPng = obj.optString("bodyPng").ifBlank { null },
        cameraId = obj.optString("cameraId").ifBlank { null }, finish = obj.optString("finish").ifBlank { null },
        viewMode = obj.optString("viewMode","base"),
        captionLayout = CaptionLayout.valueOf(obj.optString("captionLayout","CLASSIC")),
        watermarkStyle = WatermarkStyle.valueOf(obj.optString("watermarkStyle","TEXT")),
        watermarkSlot = obj.optInt("watermarkSlot",8),
        recipe = FilmRecipe.valueOf(obj.optString("recipe","CHROME")), subtitle = obj.optString("subtitle"),
        lutPath = obj.optString("lutPath").takeIf { it.isNotBlank() && it != "null" },
        lutStrength = obj.optDouble("lutStrength", 100.0).toFloat(),
        exposure = obj.optDouble("exposure", 0.0).toFloat(),
        contrast = obj.optDouble("contrast", 0.0).toFloat(),
        highlights = obj.optDouble("highlights", 0.0).toFloat(),
        shadows = obj.optDouble("shadows", 0.0).toFloat(),
        temp = obj.optDouble("temp", 0.0).toFloat(),
        tint = obj.optDouble("tint", 0.0).toFloat(),
        vibrance = obj.optDouble("vibrance", 0.0).toFloat(),
        saturation = obj.optDouble("saturation", 0.0).toFloat())
