package com.pikafolio.mobile.ffi

import com.pikafolio.mobile.media.Photo
import uniffi.pika_core.*

fun Photo.edits(): AssetEdits {
    return AssetEdits(rotation.toUShort(), crop,
        rating.toUByte(),flag.toByte(),queued,true)
}

fun CatalogHandle.importPhoto(photo: Photo): Photo {
    val item = upsert(photo.uri,photo.name,photo.takenAt,photo.edits())
    val edit = item.edits
    return photo.copy(catalogId = item.id, rotation = edit.rotationDeg.toInt(), rating = edit.rating.toInt(),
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
    put("recipe",recipe.name)
}

fun CatalogHandle.saveFrames(global: Mat, overrides: Map<String,Mat>) {
    val items = org.json.JSONObject()
    overrides.forEach { (key,value) -> items.put(key,value.encode()) }
    savePreference("frames",org.json.JSONObject().put("global",global.encode()).put("items",items).toString())
}

fun CatalogHandle.loadFrames(): Pair<Mat,Map<String,Mat>> {
    val json = preference("frames") ?: return Mat() to emptyMap()
    val data = org.json.JSONObject(json)
    val items = data.getJSONObject("items")
    return readFrame(data.getJSONObject("global")) to items.keys().asSequence().associateWith { readFrame(items.getJSONObject(it)) }
}

fun readFrame(obj: org.json.JSONObject) = Mat(FrameKind.valueOf(obj.getString("kind")),obj.getDouble("width").toFloat(),
        obj.getBoolean("caption"),obj.getString("watermark"),obj.getBoolean("outside"),obj.getString("captionText"),obj.optString("png").ifBlank { null },obj.optString("mask").ifBlank { null },
        brand = obj.optString("brand").ifBlank { null }, film120 = obj.optBoolean("film120"),
        phone = obj.optBoolean("phone"), zoom = obj.optDouble("zoom",1.0),
        recipe = FilmRecipe.valueOf(obj.optString("recipe","CHROME")), subtitle = obj.optString("subtitle"))
