package com.pikafolio.mobile.ffi

import com.pikafolio.mobile.media.Photo
import uniffi.pika_core.*

fun Photo.edits(): AssetEdits {
    val w = if (rotation % 180 == 0) width else height
    val h = if (rotation % 180 == 0) height else width
    val cw = if (square) minOf(w,h).toDouble()/w else 1.0
    val ch = if (square) minOf(w,h).toDouble()/h else 1.0
    return AssetEdits(rotation.toUShort(), NormalizedRect((1-cw)/2,(1-ch)/2,cw,ch),
        rating.toUByte(),flag.toByte(),queued,true)
}

fun CatalogHandle.importPhoto(photo: Photo): Photo {
    val item = upsert(photo.uri,photo.name,photo.day.toEpochDay(),photo.edits())
    val edit = item.edits
    return photo.copy(catalogId = item.id, rotation = edit.rotationDeg.toInt(), rating = edit.rating.toInt(),
        flag = edit.flag.toInt(), queued = edit.queued, square = edit.crop.w < 1 || edit.crop.h < 1)
}

fun CatalogHandle.members(album: Long) =
    search(SearchFilter(0u,null,null,"",album,"",OrderBy.DATE,true)).map { it.sourceId }.toSet()

private fun Mat.encode() = org.json.JSONObject().apply {
    put("kind",kind.name)
    put("width",width.toDouble())
    put("caption",caption)
    put("captionText",captionText)
    put("watermark",watermark)
    put("outside",outside)
    put("png",png)
    put("mask",mask)
}

fun CatalogHandle.saveFrames(global: Mat, overrides: Map<String,Mat>) {
    val items = org.json.JSONObject()
    overrides.forEach { (key,value) -> items.put(key,value.encode()) }
    savePreference("frames",org.json.JSONObject().put("global",global.encode()).put("items",items).toString())
}

fun CatalogHandle.loadFrames(): Pair<Mat,Map<String,Mat>> {
    fun read(obj: org.json.JSONObject) = Mat(FrameKind.valueOf(obj.getString("kind")),obj.getDouble("width").toFloat(),
        obj.getBoolean("caption"),obj.getString("watermark"),obj.getBoolean("outside"),obj.getString("captionText"),obj.optString("png").ifBlank { null },obj.optString("mask").ifBlank { null })
    val json = preference("frames") ?: return Mat() to emptyMap()
    val data = org.json.JSONObject(json)
    val items = data.getJSONObject("items")
    return read(data.getJSONObject("global")) to items.keys().asSequence().associateWith { read(items.getJSONObject(it)) }
}
