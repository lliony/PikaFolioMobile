package com.pikafolio.mobile.ui

import androidx.compose.runtime.*
import com.pikafolio.mobile.ffi.*
import org.json.JSONArray
import org.json.JSONObject
import uniffi.pika_core.*

class StudioDraft {
    val collage = mutableStateOf(false)
    val kind = mutableStateOf(CollageKind.GRID)
    val order = mutableStateOf(emptyList<String>())
    val turns = mutableStateMapOf<String,Int>()
    val layers = mutableStateMapOf<Int,Layer>()
    val format = mutableStateOf(FileFormat.JPG)
    val p3 = mutableStateOf(false)
    val adobe = mutableStateOf(false)
    val template = mutableStateOf("{name}-PikaFolio")
    val preserve = mutableStateOf(true)
    val edge = mutableIntStateOf(2048)
    val quality = mutableFloatStateOf(92f)
    var device by mutableStateOf(false)
    var queue by mutableStateOf(emptyList<String>())
    var lastSaved: String? = null

    fun encode(global: Mat, overrides: Map<String,Mat>) = JSONObject().apply {
        put("device", device)
        put("queue", JSONArray(queue))
        put("global", global.encode())
        put("items", JSONObject().also { items -> overrides.forEach { (id,mat) -> items.put(id,mat.encode()) } })
        put("collage", collage.value)
        put("kind", kind.value.name)
        put("order", JSONArray(order.value))
        put("turns", JSONObject(turns.toMap()))
        put("layers", JSONObject().also { items ->
            layers.forEach { (i,v) ->
                items.put(i.toString(), JSONArray(listOf(v.x,v.y,v.scale,v.degrees)))
            }
        })
        put("format", format.value.name)
        put("p3", p3.value)
        put("adobe", adobe.value)
        put("template", template.value)
        put("preserve", preserve.value)
        put("edge", edge.intValue)
        put("quality", quality.floatValue.toDouble())
    }.toString()

    fun restore(data: JSONObject) {
        fun ids(key: String) = data.getJSONArray(key).let { list ->
            (0 until list.length()).map { list.getString(it) }.distinct()
        }
        device = data.getBoolean("device")
        queue = ids("queue")
        order.value = ids("order")
        collage.value = data.getBoolean("collage")
        kind.value = CollageKind.valueOf(data.getString("kind"))
        data.getJSONObject("turns").let { values ->
            values.keys().forEach { turns[it] = values.getInt(it).coerceIn(0,3) }
        }
        data.getJSONObject("layers").let { values ->
            values.keys().forEach { key ->
                val v = values.getJSONArray(key)
                layers[key.toInt()] = Layer(v.getDouble(0),v.getDouble(1),v.getDouble(2),v.getDouble(3))
            }
        }
        format.value = FileFormat.valueOf(data.getString("format"))
        p3.value = data.getBoolean("p3")
        adobe.value = data.getBoolean("adobe")
        template.value = data.getString("template")
        preserve.value = data.getBoolean("preserve")
        edge.intValue = data.getInt("edge")
        quality.floatValue = data.getDouble("quality").toFloat()
    }
}
