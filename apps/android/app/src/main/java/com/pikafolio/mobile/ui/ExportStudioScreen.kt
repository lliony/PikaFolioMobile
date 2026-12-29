@file:OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
package com.pikafolio.mobile.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import java.io.File
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.foundation.shape.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.*
import androidx.compose.ui.unit.*
import coil.compose.AsyncImage
import com.pikafolio.mobile.media.*
import com.pikafolio.mobile.theme.*
import com.pikafolio.mobile.ffi.*
import kotlinx.coroutines.*

import androidx.compose.ui.geometry.*
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.semantics.*
import uniffi.pika_core.*
import kotlin.math.roundToInt

private enum class PngTarget { WATERMARK, MASK }

private val names = listOf("无边框","纯色","品牌","拍立得","胶片","海报","悬浮","撕边","胶片扫描","旅行","旅程","设备取景","富士配方","破框")

@Composable
fun ExportStudioScreen(
    state: StudioState,
    originals: List<Photo>, global: MutableState<Mat>, overrides: MutableMap<String,Mat>,
    update: (Photo) -> Unit, colorOnly: Boolean = false, gallery: () -> Unit
) {
    val c = Pika.current
    var resetting by remember { mutableStateOf(false) }
    if (resetting) AlertDialog(onDismissRequest = { resetting = false },
        text = { Text("重置装裱和输出设置？将保留已选照片。") },
        confirmButton = { TextButton({ state.resetDraft(); resetting = false }) { Text("重置草稿") } },
        dismissButton = { TextButton({ resetting = false }) { Text("取消") } })
    var selected by remember { mutableStateOf("") }
    val draft = state.draft
    var collageDraft by draft.collage
    val collage = !colorOnly && collageDraft
    var kind by draft.kind
    val ids = originals.map { it.uri }
    val order = draft.order.value.filter { it in ids } + ids.filterNot { it in draft.order.value }
    val turns = draft.turns
    val edits = draft.layers
    val queue = if (!collage) originals else order.map { id ->
        var item = originals.first { it.uri == id }
        repeat(turns[id] ?: 0) { item = item.rotated() }
        item
    }
    val layers = if (collage && kind == CollageKind.FREEFORM) {
        val cols = kotlin.math.ceil(kotlin.math.sqrt(queue.size.toDouble())).toInt().coerceAtLeast(1)
        queue.indices.map { i -> edits[i] ?: Layer((i%cols + 0.5)/cols,(i/cols + 0.5)/cols,0.92/cols,0.0) }
    } else null
    val photo = queue.firstOrNull { it.uri == selected } ?: queue.firstOrNull()
    if (photo == null) {
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Capsule("队列为空 · 前往图库选片", onClick = gallery)
        }
        return
    }
    val local = photo.uri in overrides
    val mat = overrides[photo.uri] ?: global.value
    fun change(value: Mat) {
        if (local) overrides[photo.uri] = value else global.value = value
    }
    DisposableEffect(Unit) { onDispose { state.resetToneUsageSession() } }
    val toneSessionKey = if (local) photo.uri else "global"
    fun changeTone(value: Mat) {
        change(value)
        if (value.hasColor) state.markToneUsed(toneSessionKey)
        else state.resetToneUsageSession(toneSessionKey)
    }
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var importError by remember { mutableStateOf<String?>(null) }
    var importTarget by remember { mutableStateOf(PngTarget.WATERMARK) }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        val target = importTarget
        if (uri != null) scope.launch {
            importError = null
            try {
                val path = withContext(Dispatchers.IO) {
                    val file = File.createTempFile("mark-", ".png",context.filesDir)
                    try {
                        checkNotNull(context.contentResolver.openInputStream(uri)).use { input ->
                            file.outputStream().use { output ->
                                val buffer = ByteArray(8192)
                                var size = 0
                                while (true) {
                                    val count = input.read(buffer)
                                    if (count < 0) break
                                    size += count
                                    require(size <= 10*1024*1024)
                                    output.write(buffer,0,count)
                                }
                            }
                        }
                        validateWatermark(file.path)
                        file.path
                    } catch (e: Exception) { file.delete(); throw e }
                }
                if (target == PngTarget.MASK) overrides[photo.uri] = mat.copy(mask = path)
                else change(mat.copy(png = path,watermark = ""))
            } catch (e: CancellationException) { throw e }
            catch (_: Exception) { importError = "请选择不超过 10 MiB、1600 万像素的 PNG" }
        }
    }
    var tab by remember { mutableIntStateOf(0) }
    var stage by remember { mutableIntStateOf(0) }
    var luts by remember { mutableStateOf(runCatching { listLuts(context.lutsDir()) }.getOrDefault(emptyList())) }
    var lutError by remember { mutableStateOf<String?>(null) }
    val lutPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) scope.launch {
            lutError = null
            try {
                val imported = withContext(Dispatchers.IO) {
                    val temp = File.createTempFile("lut-", ".cube", context.cacheDir)
                    try {
                        var displayName: String? = null
                        context.contentResolver.query(uri, arrayOf(android.provider.OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
                            if (cursor.moveToFirst()) displayName = cursor.getString(0)?.removeSuffix(".cube")?.removeSuffix(".CUBE")
                        }
                        checkNotNull(context.contentResolver.openInputStream(uri)).use { input ->
                            temp.outputStream().use { output ->
                                val buffer = ByteArray(8192)
                                var total = 0L
                                while (true) {
                                    val count = input.read(buffer)
                                    if (count < 0) break
                                    total += count
                                    require(total <= 20L * 1024 * 1024) { "滤镜文件超过 20 MiB" }
                                    output.write(buffer, 0, count)
                                }
                            }
                        }
                        importLut(context.lutsDir(), temp.path, displayName)
                    } finally { temp.delete() }
                }
                luts = withContext(Dispatchers.IO) { listLuts(context.lutsDir()) }
                changeTone(mat.copy(lutPath = imported.path, lutStrength = 100f))
                state.notice = "已导入滤镜：${imported.name}"
            } catch (e: CancellationException) { throw e }
            catch (e: Exception) { lutError = e.message ?: "请选择有效的 3D .cube 滤镜文件" }
        }
    }

    var all by remember { mutableStateOf(false) }
    var output by remember { mutableStateOf(false) }
    val stages = listOf(c.stage, Color.White, Color(0xFF797774), Color(0xFF101112))
    fun choose(i: Int) {
        change(mat.copy(kind = FrameKind.entries[i], caption = i == FrameKind.BRAND.ordinal))
        all = false
    }
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically) {
            Row(Modifier.weight(1f).horizontalScroll(rememberScrollState()), Arrangement.spacedBy(5.dp), Alignment.CenterVertically) {
                if (colorOnly) {
                    Text("调色工作台", style = MaterialTheme.typography.titleMedium, color = c.text, modifier = Modifier.padding(horizontal = 4.dp))
                } else {
                    Row(Modifier.background(c.subtle,Pill).padding(2.dp)) {
                        Capsule("单图装裱", selected = !collage) { collageDraft = false }
                        Capsule("拼图", selected = collage) { collageDraft = true }
                    }
                    Capsule("重置草稿") { resetting = true }
                }
                stages.forEachIndexed { i, color ->
                    Box(Modifier.size(19.dp).clip(CircleShape).border(1.dp, if (stage==i) c.accent else c.elevated,CircleShape)
                        .padding(3.dp).background(color,CircleShape).semantics { contentDescription = "舞台底色 ${i+1}" }
                        .clickable { stage = i })
                }
            }
            if (colorOnly) {
                Capsule(if (mat.hasColor) "重置调色" else "原图", selected = mat.hasColor) {
                    if (mat.hasColor) changeTone(mat.resetColor())
                }
            } else {
                Capsule("导出 ${queue.size}", primary = true) { output = true }
            }
        }
        Box(Modifier.weight(1f).fillMaxWidth().background(stages[stage]),contentAlignment = Alignment.Center) {
                val index = queue.indexOf(photo)
                val drag = if (layers == null) Modifier else Modifier.pointerInput(index,photo.uri) {
                    detectDragGestures { change,delta ->
                        change.consume()
                        val span = (minOf(size.width,size.height) * 0.95).coerceAtLeast(1.0)
                        val layer = edits[index] ?: layers[index]
                        edits[index] = layer.copy(x = (layer.x + delta.x/span).coerceIn(0.0,1.0),
                            y = (layer.y + delta.y/span).coerceIn(0.0,1.0))
                    }
                }
                if (collage && queue.size < 2) {
                    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        Text("拼图至少需要 2 张照片", color = c.secondary, fontSize = 13.sp)
                        Capsule("前往图库选片", primary = true, onClick = gallery)
                    }
                } else {
                    key(state.deviceRevision) { Artwork(if (collage) queue else listOf(photo),mat,kind.takeIf { collage },layers,drag) }
                }
                Row(Modifier.align(Alignment.TopCenter).fillMaxWidth().padding(10.dp), verticalAlignment = Alignment.CenterVertically) {
                    LazyRow(Modifier.weight(1f),horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                        items(queue, key = { it.uri }) { item ->
                            AsyncImage(item.uri,item.name,Modifier.size(35.dp).clip(CircleShape)
                                .border(2.dp, if (photo == item) c.accent else Color.White,CircleShape)
                                .clickable { selected = item.uri },contentScale = ContentScale.Crop)
                        }
                    }
                    if (!collage && !colorOnly) Capsule(names[mat.kind.ordinal]) { all = true }
                }
            }
        if (colorOnly) {
            Rail {
                Capsule(if (local) "单图覆写" else "全局生效", selected = local) {
                    if (local) overrides.remove(photo.uri) else overrides[photo.uri] = mat
                }
                Capsule("移出队列") {
                    update(photo.copy(queued = false))
                    state.notice = "已将当前照片移出导出队列"
                }
            }
            Column(Modifier.heightIn(max = 268.dp).verticalScroll(rememberScrollState())) {
                ColorControls(
                    mat = mat,
                    luts = luts,
                    error = lutError,
                    onChange = ::changeTone,
                    onImport = { lutPicker.launch(arrayOf("*/*")) },
                    onDelete = { item ->
                        scope.launch {
                            withContext(Dispatchers.IO) { deleteLut(context.lutsDir(), item.id) }
                            luts = withContext(Dispatchers.IO) { listLuts(context.lutsDir()) }
                            if (global.value.lutPath == item.path) global.value = global.value.copy(lutPath = null)
                            overrides.keys.toList().forEach { key ->
                                val ov = overrides[key]
                                if (ov?.lutPath == item.path) overrides[key] = ov.copy(lutPath = null)
                            }
                        }
                    }
                )
            }
        } else if (collage) {
            val i = queue.indexOf(photo)
            fun move(to: Int) {
                selected = photo.uri
                draft.order.value = order.toMutableList().apply { add(to, removeAt(i)) }
            }
            Rail {
                Text("第 ${i+1} 格")
                if (i > 0) Capsule("左移") { move(i-1) }
                if (i < queue.lastIndex) Capsule("右移") { move(i+1) }
                Capsule("顺转 90°") { turns[photo.uri] = ((turns[photo.uri] ?: 0) + 1) % 4 }
                if (layers != null) Capsule("复位") { edits.remove(i) }
            }
            if (layers != null) {
                val layer = layers[i]
                Adjustment(listOf("位置 X","位置 Y","缩放","角度"), listOf(layer.x,layer.y,layer.scale,layer.degrees),
                    listOf(0f..1f,0f..1f,0.05f..1f,-180f..180f)) { axis, value ->
                    edits[i] = when (axis) {
                        0 -> layer.copy(x = value)
                        1 -> layer.copy(y = value)
                        2 -> layer.copy(scale = value)
                        else -> layer.copy(degrees = value)
                    }
                }
            }
            Rail {
                listOf("等格网格","横向长图","纵向长图","自适应","瀑布流","1+2 杂志","自由画板","背景浮框").forEachIndexed { i,label ->
                    Capsule(label,selected = kind.ordinal == i) { kind = CollageKind.entries[i] }
                }
            }
        } else {
            Rail {
                if (mat.kind == FrameKind.POPOUT) {
                    Capsule(if (mat.mask == null) "导入主体蒙版" else "移除蒙版") {
                        if (mat.mask == null) { importTarget = PngTarget.MASK; picker.launch("image/png") }
                        else change(mat.copy(mask = null))
                    }
                    importError?.let { Text(it,color = c.reject) }
                }
                Capsule("旋转") { update(photo.rotated()) }
                var cropping by remember { mutableStateOf(false) }
                Capsule("裁切 · " + photo.cropLabel()) { cropping = true }
                if (cropping) CropSheet(photo, update, onCropChanged = { state.markUsageFeature(UsageFeature.CROP) }) { cropping = false }
                Capsule(if (local) "单图覆写" else "全局生效", selected = local) {
                    if (local) overrides.remove(photo.uri) else overrides[photo.uri] = mat
                }
                Capsule("移出队列") {
                    update(photo.copy(queued = false))
                    state.notice = "已将当前照片移出导出队列"
                }
            }
            BoxWithConstraints(Modifier.fillMaxWidth()) {
                val cell = maxWidth/4
                val x by animateDpAsState(cell * tab, if (ReduceMotion.current) snap() else spring(.74f), label = "工具栏")
                Row {
                    listOf("边框","信息条","水印","模板").forEachIndexed { i, name ->
                        Box(Modifier.width(cell).height(38.dp).clickable { tab=i },contentAlignment = Alignment.Center) {
                            Text(name,color = if (i==tab) c.accent else c.secondary,fontSize = 14.sp)
                        }
                    }
                }
                Box(Modifier.align(Alignment.BottomStart).offset(x=x+cell/2-14.dp).size(28.dp,2.dp).background(c.accent,Pill))
            }
            val toolHeight = if (tab == 0 && mat.kind in listOf(FrameKind.JOURNEY,FrameKind.CAMERA_FLIP) || tab == 2) 250.dp else 184.dp
            val scroll = key(tab) { rememberScrollState() }
            Column(Modifier.heightIn(max = toolHeight).verticalScroll(scroll)) {
                when (tab) {
                    0 -> {
                        Row(
                            Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 10.dp, vertical = 6.dp),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            featuredBorderKinds.forEach { fk ->
                                BorderStyleCard(fk, mat.kind == fk) { choose(fk.ordinal) }
                            }
                            BorderStyleCard(null, false) { all = true }
                        }
                        if (mat.kind == FrameKind.CAMERA_FLIP) DeviceControls(state,mat,photo.camera,::change)
                        else FrameControls(mat, ::change)
                    }
                    1 -> {
                        Rail { Capsule("信息条", selected = mat.caption) { change(mat.copy(caption = !mat.caption)) } }
                        Rail {
                            listOf("经典","分栏","居中","极简").forEachIndexed { i, label ->
                                Capsule(label,selected = mat.captionLayout.ordinal == i) {
                                    change(mat.copy(caption = true, captionLayout = CaptionLayout.entries[i]))
                                }
                            }
                        }
                        OutlinedTextField(mat.captionText,{ change(mat.copy(captionText = it.take(80))) },
                            label = { Text("主标题 / 机型") },enabled = mat.caption,singleLine = true)
                        OutlinedTextField(mat.subtitle,{ change(mat.copy(subtitle = it.take(80))) },
                            label = { Text("拍摄参数 / 地点日期") },enabled = mat.caption,singleLine = true)
                    }
                    2 -> {
                        var position by remember { mutableStateOf(false) }
                        if (position) StudioSheet({ position = false }) {
                            Rail {
                                Capsule("照片内", selected = !mat.outside) { change(mat.copy(outside = false)) }
                                Capsule("边框外", selected = mat.outside) { change(mat.copy(outside = true)) }
                            }
                            val names = listOf("左上","上中","右上") + (if (mat.outside) emptyList() else listOf("左中","居中","右中")) +
                                listOf("左下","下中","右下")
                            names.chunked(3).forEachIndexed { row, labels ->
                                Row(Modifier.fillMaxWidth(), Arrangement.SpaceEvenly) {
                                    labels.forEachIndexed { col, label ->
                                        val slot = row*3 + col
                                        Capsule(label,selected = slot == mat.watermarkSlot.coerceIn(names.indices)) {
                                            change(mat.copy(watermarkSlot = slot,
                                                watermark = if (mat.png == null) mat.watermark.ifBlank { "PikaFolio" } else ""))
                                            position = false
                                        }
                                    }
                                }
                            }
                            if (mat.outside) Text("边框不足时自动移到照片内")
                        }
                        Rail {
                            Capsule("文字水印", selected = mat.watermark.isNotBlank()) {
                                change(mat.copy(png = null,watermark = if (mat.watermark.isBlank()) "PikaFolio" else ""))
                            }
                            Capsule(if (mat.png == null) "导入 PNG" else "移除 PNG",selected = mat.png != null) {
                                if (mat.png == null) { importTarget = PngTarget.WATERMARK; picker.launch("image/png") } else change(mat.copy(png = null))
                            }
                            Capsule(if (mat.outside) "框外方位" else "照片内方位",selected = mat.outside) { position = true }
                        }
                        importError?.let { Text(it,color = c.reject) }
                        Rail {
                            listOf("文字","胶片日期","胶囊","印章","日历").forEachIndexed { i, label ->
                                Capsule(label, selected = mat.png == null && mat.watermarkStyle.ordinal == i) {
                                    change(mat.copy(png = null, watermark = mat.watermark.ifBlank { "PikaFolio" },
                                        watermarkStyle = WatermarkStyle.entries[i]))
                                }
                            }
                        }
                        if (mat.watermarkStyle in listOf(WatermarkStyle.FILM_DATE, WatermarkStyle.CALENDAR)) {
                            Text("使用拍摄日期", color = c.secondary)
                        } else {
                            Rail {
                                listOf("光影留白","胶片纪行","慢门时光").forEach { phrase ->
                                    Capsule(phrase) { change(mat.copy(png = null,watermark = phrase)) }
                                }
                            }
                            OutlinedTextField(mat.watermark, { change(mat.copy(png = null,watermark = it.take(40))) },
                                label = { Text("文字 · 自动反色") },singleLine = true)
                        }
                    }
                    3 -> Column {
                        CustomPresets(state,mat,::change)
                        Rail {
                            Capsule("极简白边") { change(Mat(FrameKind.SOLID,4f,false)) }
                            Capsule("经典拍立得") { change(Mat(FrameKind.POLAROID,8f,false)) }
                            Capsule("品牌留白") { change(Mat()) }
                        }
                    }
                }
            }
        }
    }
    if (all) StudioSheet({ all = false }) {
        var group by remember { mutableStateOf("全部") }
        val visibleBorders = if (group == "全部") borderCatalog else borderCatalog.filter { it.group == group }
        Text("全部边框 · ${visibleBorders.size}", style = MaterialTheme.typography.titleLarge, color = c.text)
        Rail {
            borderGroups.forEach { g ->
                Capsule(g, selected = group == g) { group = g }
            }
        }
        visibleBorders.chunked(3).forEach { row ->
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                row.forEach { meta ->
                    Box(Modifier.weight(1f)) {
                        BorderStyleCard(meta.kind, mat.kind == meta.kind, detailed = true) { choose(meta.kind.ordinal) }
                    }
                }
                repeat(3 - row.size) { Spacer(Modifier.weight(1f)) }
            }
        }
    }
    if (output) {
        if (collage && countIssue(kind,queue.size) != null) StudioSheet({ output = false }) { Text(countIssue(kind,queue.size).orEmpty()) }
        else OutputSheet(
            draft,
            queue,
            layers,
            kind.takeIf { collage },
            { overrides[it.uri] ?: global.value },
            { output = false; tab = 2 },
            { feature, category -> state.markUsageFeature(feature, category) }
        ) { output = false }
    }
}

@Composable
private fun PikaSlider(
    value: Float,
    onValueChange: (Float) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    valueRange: ClosedFloatingPointRange<Float> = 0f..1f
) {
    val c = Pika.current
    Slider(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier.height(28.dp),
        enabled = enabled,
        valueRange = valueRange,
        thumb = {
            Box(
                Modifier.size(16.dp)
                    .shadow(3.dp, CircleShape)
                    .background(c.surface, CircleShape)
                    .border(2.dp, if (enabled) c.accent else c.secondary.copy(.4f), CircleShape)
            )
        },
        track = { sliderState ->
            SliderDefaults.Track(
                sliderState = sliderState,
                modifier = Modifier.height(4.dp),
                drawStopIndicator = null,
                thumbTrackGapSize = 0.dp,
                colors = SliderDefaults.colors(
                    activeTrackColor = c.accent,
                    inactiveTrackColor = c.elevated
                )
            )
        }
    )
}

@Composable
private fun ColorControls(
    mat: Mat,
    luts: List<LutItem>,
    error: String?,
    onChange: (Mat) -> Unit,
    onImport: () -> Unit,
    onDelete: (LutItem) -> Unit
) {
    val c = Pika.current
    var param by remember { mutableIntStateOf(0) }
    val activeLut = luts.firstOrNull { it.path == mat.lutPath }
    val params = listOf("曝光", "对比度", "高光", "阴影", "色温", "色调", "自然饱和度", "饱和度")
    val values = listOf(mat.exposure, mat.contrast, mat.highlights, mat.shadows, mat.temp, mat.tint, mat.vibrance, mat.saturation)
    val ranges = listOf(-2f..2f, -100f..100f, -100f..100f, -100f..100f, -100f..100f, -100f..100f, -100f..100f, -100f..100f)

    Column(Modifier.padding(horizontal = 10.dp, vertical = 4.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Rail {
            Capsule("原图", selected = mat.lutPath == null) { onChange(mat.copy(lutPath = null)) }
            luts.forEach { item ->
                Capsule(item.name, selected = mat.lutPath == item.path) {
                    onChange(mat.copy(lutPath = item.path))
                }
            }
            Capsule("+ 导入 .cube", onClick = onImport)
            if (activeLut != null) {
                Capsule("删除滤镜") { onDelete(activeLut) }
            }
            if (mat.hasColor) {
                Capsule("重置调色") { onChange(mat.resetColor()) }
            }
        }
        error?.let { Text(it, color = c.reject, fontSize = 12.sp) }
        if (mat.lutPath != null) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("滤镜强度", color = c.secondary, fontSize = 12.sp)
                PikaSlider(mat.lutStrength, { onChange(mat.copy(lutStrength = it.roundToInt().toFloat())) }, Modifier.weight(1f), valueRange = 0f..100f)
                Text("${mat.lutStrength.roundToInt()}%", color = c.text, style = MaterialTheme.typography.labelMedium)
            }
        }
        Rail {
            params.forEachIndexed { idx, label ->
                val v = values[idx]
                val tag = if (kotlin.math.abs(v) > 0.01f) {
                    if (idx == 0) "$label ${"%+.1f".format(v)}" else "$label ${if (v > 0) "+" else ""}${v.roundToInt()}"
                } else label
                Capsule(tag, selected = param == idx) { param = idx }
            }
        }
        val current = values[param]
        val formatted = if (param == 0) "%+.2f EV".format(current) else "${if (current > 0) "+" else ""}${current.roundToInt()}"
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(params[param], color = c.secondary, fontSize = 12.sp)
            PikaSlider(
                value = current,
                onValueChange = { raw ->
                    val v = if (param == 0) (raw * 20f).roundToInt() / 20f else raw.roundToInt().toFloat()
                    onChange(
                        when (param) {
                            0 -> mat.copy(exposure = v)
                            1 -> mat.copy(contrast = v)
                            2 -> mat.copy(highlights = v)
                            3 -> mat.copy(shadows = v)
                            4 -> mat.copy(temp = v)
                            5 -> mat.copy(tint = v)
                            6 -> mat.copy(vibrance = v)
                            else -> mat.copy(saturation = v)
                        }
                    )
                },
                modifier = Modifier.weight(1f),
                valueRange = ranges[param]
            )
            Text(formatted, color = c.text, style = MaterialTheme.typography.labelMedium)
        }
    }
}

@Composable
private fun Adjustment(names: List<String>, values: List<Double>, ranges: List<ClosedFloatingPointRange<Float>>,
                       change: (Int,Double) -> Unit) {
    var axis by remember { mutableIntStateOf(0) }
    Rail {
        names.forEachIndexed { i, name -> Capsule(name, selected = i == axis) { axis = i } }
    }
    Row(Modifier.padding(horizontal = 14.dp),verticalAlignment = Alignment.CenterVertically) {
        PikaSlider(values[axis].toFloat(), { change(axis,it.toDouble()) },
            Modifier.weight(1f).semantics { contentDescription = names[axis] }, valueRange = ranges[axis])
        Text(if (axis == 3) "${values[axis].roundToInt()}°" else "${(values[axis]*100).roundToInt()}%",Modifier.width(54.dp))
    }
}

@Composable
private fun FrameControls(mat: Mat, change: (Mat) -> Unit) {
    val c = Pika.current
    var adjusting by remember(mat.kind) { mutableStateOf(false) }
    val advanced = mat.kind in listOf(FrameKind.FILM_SCAN,
        FrameKind.FUJI_RECIPE, FrameKind.JOURNEY, FrameKind.BRAND)
    val width = "%.1f%%".format(mat.width)
    Row(Modifier.padding(horizontal = 12.dp).fillMaxWidth().height(48.dp).background(c.surface, Pill)
        .padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        if (advanced && !adjusting) {
            key(mat.kind) {
                Row(Modifier.weight(1f).horizontalScroll(rememberScrollState()), Arrangement.spacedBy(6.dp)) {
                    when (mat.kind) {
                        FrameKind.FILM_SCAN -> {
                            Capsule("135 (3:2)", selected = !mat.film120) { change(mat.copy(film120 = false)) }
                            Capsule("120 (1:1)", selected = mat.film120) { change(mat.copy(film120 = true)) }
                        }
                        FrameKind.FUJI_RECIPE -> FilmRecipe.entries.forEach {
                            Capsule(it.title, selected = mat.recipe == it) { change(mat.copy(recipe = it)) }
                        }
                        FrameKind.JOURNEY -> {
                            Capsule("复位窗景") { change(mat.copy(zoom = 1.0,panX = 0.0,panY = 0.0)) }
                        }
                        FrameKind.BRAND -> listOf(null, "Leica", "Fujifilm", "Hasselblad", "Sony", "Canon", "Nikon", "Apple").forEach {
                            Capsule(it ?: "自动识别", selected = mat.brand == it) { change(mat.copy(brand = it, caption = true)) }
                        }
                        else -> Unit
                    }
                }
            }
            Spacer(Modifier.width(6.dp))
            Capsule("留白 $width") { adjusting = true }
        } else {
            Text("卡纸留白", color = c.secondary, fontSize = 12.sp)
            PikaSlider(mat.width, { change(mat.copy(width = it)) }, Modifier.weight(1f),
                enabled = mat.kind != FrameKind.NONE, valueRange = 0f..20f)
            Text(width, color = c.text, fontFamily = FontFamily.Monospace, fontSize = 12.sp)
            if (advanced) Capsule("完成", selected = true) { adjusting = false }
        }
    }
    if (mat.kind == FrameKind.JOURNEY && !adjusting) {
        Adjustment(listOf("缩放","平移 X","平移 Y"), listOf(mat.zoom,mat.panX,mat.panY),
            listOf(1f..2.3f,-1f..1f,-1f..1f)) { axis, value ->
            change(when (axis) {
                0 -> mat.copy(zoom = value)
                1 -> mat.copy(panX = value)
                else -> mat.copy(panY = value)
            })
        }
    }
}

@Composable
private fun Artwork(photos: List<Photo>, mat: Mat, layout: CollageKind?, layers: List<Layer>?, drag: Modifier) {
    val context = LocalContext.current
    if (!CoreBridge.linked || countIssue(layout,photos.size) != null) {
        Text(countIssue(layout,photos.size) ?: "缺少 Rust 核心",color = Pika.current.secondary)
        return
    }
    var bitmap by remember(photos,layout) { mutableStateOf<android.graphics.Bitmap?>(null) }
    var failure by remember { mutableStateOf(false) }
    LaunchedEffect(photos,mat,layout,layers) {
        delay(90)
        failure = false
        val token = ExportToken()
        try {
            bitmap = CoreBridge.render(context,photos,mat,layout,1080,FileFormat.PNG,95,token,true,layers = layers)
        } catch (e: CancellationException) { throw e }
        catch (_: Exception) { failure = true }
        finally { token.close() }
    }
    val image = bitmap
    if (failure || image == null) Text(if (failure) "预览失败，请检查照片权限或尺寸" else "正在装裱…", color = Pika.current.secondary)
    else Image(image.asImageBitmap(),"作品预览",Modifier.fillMaxWidth(.98f).fillMaxHeight().padding(top = 53.dp,bottom = 12.dp).then(drag))
}

@Composable
fun StudioSheet(dismiss: () -> Unit, body: @Composable ColumnScope.() -> Unit) {
    val c = Pika.current
    ModalBottomSheet(onDismissRequest = dismiss,shape = SheetShape,containerColor = c.surface,
        dragHandle = { Box(Modifier.padding(12.dp).size(38.dp,4.dp).background(c.elevated,Pill)) }) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 10.dp),
            Arrangement.spacedBy(9.dp), content = body)
    }
}

private fun frameCategory(kind: FrameKind): String = when (kind) {
    FrameKind.NONE -> "none"
    FrameKind.SOLID -> "solid"
    FrameKind.BRAND -> "brand"
    FrameKind.POLAROID -> "polaroid"
    FrameKind.FILM -> "film"
    FrameKind.POSTER -> "poster"
    FrameKind.FLOATING -> "floating"
    FrameKind.TORN -> "torn"
    FrameKind.FILM_SCAN -> "film-scan"
    FrameKind.TRAVEL -> "travel"
    FrameKind.JOURNEY -> "journey"
    FrameKind.CAMERA_FLIP -> "camera-flip"
    FrameKind.FUJI_RECIPE -> "fuji-recipe"
    FrameKind.POPOUT -> "popout"
}

private fun layoutCategory(kind: CollageKind): String = when (kind) {
    CollageKind.GRID -> "grid"
    CollageKind.HORIZONTAL, CollageKind.VERTICAL -> "strip"
    CollageKind.AUTO -> "auto"
    CollageKind.MASONRY -> "masonry"
    CollageKind.FREEFORM -> "freeform"
    CollageKind.MAGAZINE -> "magazine"
    CollageKind.BACKDROP_STRIP -> "backdrop-strip"
}

@Composable
private fun OutputSheet(
    draft: StudioDraft,
    queue: List<Photo>,
    layers: List<Layer>?,
    layout: CollageKind?,
    mat: (Photo) -> Mat,
    editWatermark: () -> Unit,
    onExported: (UsageFeature, String) -> Unit,
    dismiss: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var edge by draft.edge
    var format by draft.format
    val clean = layout == null && queue.all { p ->
        val item = mat(p)
        item.kind == FrameKind.NONE && !item.caption && item.png == null && item.watermark.isEmpty()
    }
    var preserve by draft.preserve
    var adobe by draft.adobe
    var clip by remember { mutableStateOf<android.net.Uri?>(null) }
    val pickMovie = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { clip = it }
    var p3 by draft.p3
    var quality by draft.quality
    LaunchedEffect(clean,layout) {
        if ((!clean && format == FileFormat.TIFF16) || (layout != null && format == FileFormat.WEBP)) {
            format = FileFormat.JPG
            adobe = false
        }
        if (layout != null && edge == 0) edge = 2048
    }
    var running by remember { mutableStateOf(false) }
    val items = remember { if (layout == null) queue.map { listOf(it) } else listOf(queue) }
    val shared = remember { mutableStateMapOf<String,File>() }
    val completed = remember { mutableStateMapOf<String,Boolean>() }
    val failures = remember { mutableStateMapOf<String,String>() }
    val done = completed.size
    var token by remember { mutableStateOf<ExportToken?>(null) }
    var cancelled by remember { mutableStateOf(false) }
    var recordedOutput by remember { mutableStateOf(false) }
    var template by draft.template
    var status by remember { mutableStateOf("") }
    StudioSheet({ if (!running) dismiss() }) {
        Text("输出设置", style = MaterialTheme.typography.titleLarge, color = Pika.current.text)
        if (done == 0 && !running) {
            Rail {
                Capsule("小红书 · 2048px · P3") { edge = 2048; p3 = true; adobe = false }
                Capsule("微信 · 2560px · sRGB") { edge = 2560; p3 = false; adobe = false }
                if (layout == null) Capsule("原画归档 · 原尺寸 · P3", selected = edge == 0 && p3) {
                    edge = 0; p3 = true; adobe = false
                }
            }
            Rail { listOf(1080,2048,2560,4096).forEach { Capsule("$it px",selected = edge==it) { edge=it } } }
            Rail {
                FileFormat.entries.filter { when(it) {
                    FileFormat.TIFF16 -> clean
                    FileFormat.WEBP -> layout == null
                    else -> true
                } }.forEach {
                    Capsule(if (it == FileFormat.TIFF16) "16-bit TIFF" else it.name,selected = it==format) {
                        format=it
                        adobe = false
                        clip = null
                    }
                }
            }
            if (layout == null && format != FileFormat.TIFF16) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("保留 EXIF（可能含位置）",Modifier.weight(1f))
                    Switch(preserve,{ preserve = it })
                }
            }
            if (queue.size == 1 && layout == null && format == FileFormat.JPG) {
                Capsule(if (clip == null) "动态照片 · 选择 MP4" else "移除配对视频") {
                    if (clip == null) pickMovie.launch("video/mp4") else clip = null
                }
            }
            if (format == FileFormat.JPG) {
                Text("JPG 质量   ${quality.roundToInt()}", fontSize = 13.sp)
                PikaSlider(quality,{ quality=it },Modifier.fillMaxWidth(),valueRange = 50f..100f)
            }
            if (layout == null) {
                OutlinedTextField(template, { template = it.take(256) }, singleLine = true,
                    label = { Text("命名模板 · {name} {date} {index}") })
                Rail {
                    listOf("{name}-PikaFolio","{date}-{index}","{name}-{index}").forEach { pattern ->
                        Capsule(pattern,selected = template == pattern) { template = pattern }
                    }
                }
                Capsule("文字或 PNG 水印", onClick = editWatermark)
            }
            Rail {
                Capsule("sRGB",selected = !p3 && !adobe) { p3 = false; adobe = false }
                Capsule("Display P3",selected = p3 && !adobe) { p3 = true; adobe = false }
                if (format == FileFormat.TIFF16) Capsule("Adobe RGB",selected = adobe) { adobe = true; p3 = false }
            }
        }
        if (running || done > 0) LinearProgressIndicator(progress = { done.toFloat()/items.size },modifier = Modifier.fillMaxWidth())
        if (status.isNotEmpty()) Text(status)
        if (!running && done > 0) {
            if (shared.size == done) Capsule("分享",Modifier.fillMaxWidth(),primary = true) {
                runCatching {
                    shareExports(context,items.mapNotNull { shared[it.first().uri] })
                }.onFailure { status = "分享失败，请从系统相册分享已保存的副本" }
            } else Text("临时副本不可用，请从系统相册分享")
        }
        when {
            !CoreBridge.linked -> Text("缺少 Rust 动态库，请安装包含核心的构建。")
            running -> Capsule("停止 · 已保存 $done / ${items.size}") { cancelled = true; token?.cancel() }
            done == items.size -> Capsule("完成",Modifier.fillMaxWidth(),primary = false,onClick = dismiss)
            else -> Capsule(if (status.isEmpty()) "保存 ${items.size} 张副本" else "继续 / 重试未完成项",Modifier.fillMaxWidth(),primary = true) {
                running = true
                status = ""
                cancelled = false
                scope.launch {
                    val active = ExportToken()
                    token = active
                    try {
                        for ((index,batch) in items.withIndex()) {
                            val p = batch.first()
                            if (completed.containsKey(p.uri)) continue
                            if (cancelled) break
                            try {
                                var retained: File? = null
                                CoreBridge.render(context,batch,mat(p),layout,edge,format,quality.roundToInt(),active,false,p3,preserve,adobe,clip,
                                    layers,template,(index+1).toUInt()) { retained = it }
                                retained?.let { shared[p.uri] = it }
                                completed[p.uri] = true
                                failures.remove(p.uri)
                                if (!recordedOutput) {
                                    recordedOutput = true
                                    if (layout != null) {
                                        onExported(UsageFeature.COLLAGE, layoutCategory(layout))
                                    } else {
                                        val frames = queue.map { frameCategory(mat(it).kind) }.toSet()
                                        onExported(UsageFeature.EXPORT, if (frames.size == 1) frames.first() else "mixed")
                                    }
                                }
                            } catch (e: CancellationException) { throw e }
                            catch (e: Exception) { failures[p.uri] = p.name + " · " + (e.message ?: "保存失败") }
                        }
                        status = "已保存 ${completed.size} 张至 Pictures/PikaFolio" + if (cancelled) " · 已停止" else ""
                    } finally {
                        token = null
                        active.close()
                        running = false
                    }
                }
            }
        }
        items.forEach { batch ->
            val p = batch.first()
            if (completed.containsKey(p.uri)) Text(if (layout == null) "已保存 · ${p.name}" else "拼图已保存")
            if (cancelled && p.uri !in completed && p.uri !in failures) Text("待处理 · ${p.name}")
            failures[p.uri]?.let { Text(it, color = Pika.current.reject) }
        }
    }
}

private fun countIssue(layout: CollageKind?, count: Int): String? = when {
    layout == null -> null
    layout == CollageKind.MAGAZINE && count != 3 -> "杂志版式需要 3 张照片"
    layout == CollageKind.BACKDROP_STRIP && count !in 2..7 -> "背景浮框需要 2 至 7 张照片"
    count !in 2..20 -> "拼图需 2 至 20 张"
    else -> null
}
