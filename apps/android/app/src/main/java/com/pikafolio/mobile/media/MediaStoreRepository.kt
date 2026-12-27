package com.pikafolio.mobile.media

import uniffi.pika_core.NormalizedRect
import android.Manifest.permission.*
import android.content.ContentUris
import android.content.Context
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.os.Build
import android.provider.MediaStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId

enum class Access { Full, Selected, Denied }
data class Photo(
    val uri: String, val name: String, val day: LocalDate, val location: String = "",
    val camera: String = "", val exif: String = "", val logo: String = "",
    val type: String = "JPG", val rating: Int = 0, val flag: Int = 0, val queued: Boolean = false,
    val rotation: Int = 0, val crop: NormalizedRect = fullCrop(), val takenAt: Long = day.toEpochDay() * 86400000L,
    val width: Int = 960, val height: Int = 720, val catalogId: String = "",
    val lens: String = "", val dhash: Long? = null, val video: String? = null,
    val embedded: Boolean = false, val kind: String = "photo"
)

class MediaStoreRepository(private val context: Context) {
    val permissions: Array<String> get() = when {
        Build.VERSION.SDK_INT >= 34 -> arrayOf(READ_MEDIA_IMAGES, READ_MEDIA_VIDEO, READ_MEDIA_VISUAL_USER_SELECTED)
        Build.VERSION.SDK_INT >= 33 -> arrayOf(READ_MEDIA_IMAGES, READ_MEDIA_VIDEO)
        else -> arrayOf(READ_EXTERNAL_STORAGE)
    }
    fun access(): Access = when {
        context.checkSelfPermission(permissions.first()) == PERMISSION_GRANTED &&
            (Build.VERSION.SDK_INT < 33 || context.checkSelfPermission(READ_MEDIA_VIDEO) == PERMISSION_GRANTED) -> Access.Full
        Build.VERSION.SDK_INT >= 33 && (context.checkSelfPermission(READ_MEDIA_IMAGES) == PERMISSION_GRANTED ||
            context.checkSelfPermission(READ_MEDIA_VIDEO) == PERMISSION_GRANTED) -> Access.Selected
        Build.VERSION.SDK_INT >= 34 && context.checkSelfPermission(READ_MEDIA_VISUAL_USER_SELECTED) == PERMISSION_GRANTED -> Access.Selected
        else -> Access.Denied
    }

    // 每次恢复前台重新查询授权范围。无权访问的行不可据此判定被删除。
    suspend fun photos(): List<Photo> = withContext(Dispatchers.IO) {
        if (access() == Access.Denied) return@withContext emptyList()
        val videos = if (Build.VERSION.SDK_INT < 33 || context.checkSelfPermission(READ_MEDIA_VIDEO) == PERMISSION_GRANTED ||
            (Build.VERSION.SDK_INT >= 34 && context.checkSelfPermission(READ_MEDIA_VISUAL_USER_SELECTED) == PERMISSION_GRANTED)) {
            query(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, true)
        } else emptyList()
        val images = if (Build.VERSION.SDK_INT < 33 || context.checkSelfPermission(READ_MEDIA_IMAGES) == PERMISSION_GRANTED ||
            (Build.VERSION.SDK_INT >= 34 && context.checkSelfPermission(READ_MEDIA_VISUAL_USER_SELECTED) == PERMISSION_GRANTED)) {
            query(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, false)
        } else emptyList()
        val byStem = videos.groupBy { it.first }
        images.map { (key,p) ->
            val clip = byStem[key]?.singleOrNull()?.second
            if (clip == null) p else p.copy(video = clip.uri, type = "LIVE")
        } + videos.map { it.second }
    }

    private fun query(base: android.net.Uri, video: Boolean): List<Pair<String,Photo>> {
        val columns = arrayOf("_id", "_display_name", "datetaken", "date_added", "mime_type", "width", "height", "orientation","bucket_id")
        val cursor = context.contentResolver.query(base, columns, null, null, "datetaken DESC, _id DESC")
            ?: error("相册暂时不可用")
        return cursor.use {
            buildList {
                while (it.moveToNext()) {
                    val millis = if (it.isNull(2)) it.getLong(3) * 1000L else it.getLong(2)
                    val swap = it.getInt(7) % 180 != 0
                    val name = it.getString(1) ?: "照片"
                    val key = it.getString(8).orEmpty() + "/" + name.substringBeforeLast('.').lowercase()
                    add(key to Photo(ContentUris.withAppendedId(base, it.getLong(0)).toString(),
                        it.getString(1) ?: "照片", Instant.ofEpochMilli(millis).atZone(ZoneId.systemDefault()).toLocalDate(),
                        kind = if (video) "video" else "photo", takenAt = millis, width = it.getInt(if (swap) 6 else 5).coerceAtLeast(1),
                        height = it.getInt(if (swap) 5 else 6).coerceAtLeast(1),
                        type = it.getString(4)?.substringAfter('/')?.uppercase() ?: "照片"))
                }
            }
        }
    }
}

fun fullCrop() = NormalizedRect(0.0,0.0,1.0,1.0)
fun Photo.rotated() = copy(rotation = (rotation + 90) % 360,
    crop = NormalizedRect((1 - crop.y - crop.h).coerceAtLeast(0.0), crop.x, crop.h, crop.w))

val cropRatios = linkedMapOf("原图" to 0.0, "1:1" to 1.0, "4:5" to 0.8,
    "3:2" to 1.5, "16:9" to 16.0/9, "2.35:1" to 2.35)

fun Photo.cropped(ratio: Double): Photo {
    if (ratio == 0.0) return copy(crop = fullCrop())
    val aspect = if (rotation % 180 == 0) width.toDouble()/height else height.toDouble()/width
    val w = minOf(1.0, ratio/aspect)
    val h = minOf(1.0, aspect/ratio)
    return copy(crop = NormalizedRect((1-w)/2,(1-h)/2,w,h))
}

fun Photo.cropLabel() = cropRatios.entries.firstOrNull {
    val target = cropped(it.value).crop
    kotlin.math.abs(target.w-crop.w) < 1e-6 && kotlin.math.abs(target.h-crop.h) < 1e-6
}?.key ?: "已裁切"

fun samples() = listOf("alpine", "kyoto", "arch", "coast").mapIndexed { i, id ->
    val camera = i % 3
    Photo("file:///android_asset/photo-$id.jpg", "PF_00${31-i}.JPG",
        LocalDate.of(2026, 10, 18-i/3), if (i < 3) "山间漫游" else "沿海日记",
        listOf("Hasselblad X2D", "FUJIFILM X-T5", "Leica Q3")[camera],
        "35 mm   ƒ/2.8   1/500 s   ISO 100",
        "file:///android_asset/logo-${listOf("hasselblad","fuji","leica")[camera]}.svg",
        listOf("RAW+JPG", "LIVE", "JPG")[camera], 5-i%3, if (i%2==0) 1 else 0, i < 2)
}
