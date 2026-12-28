package com.pikafolio.mobile.ui

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.*
import androidx.compose.ui.geometry.*
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp
import com.pikafolio.mobile.ffi.Mat
import com.pikafolio.mobile.ffi.deviceStore
import com.pikafolio.mobile.theme.*
import java.io.File
import java.util.UUID
import kotlinx.coroutines.*
import uniffi.pika_core.*

private const val MIB = 1048576
private fun sizeLabel(bytes: ULong) = "%.2f MiB".format(bytes.toDouble() / MIB)
@Composable
private fun deviceRows(state: StudioState): List<DeviceEntry> {
    val context = LocalContext.current
    var rows by remember { mutableStateOf(emptyList<DeviceEntry>()) }
    LaunchedEffect(state.deviceRevision) {
        try {
            check(com.pikafolio.mobile.ffi.CoreBridge.linked)
            rows = withContext(Dispatchers.IO) { context.deviceStore().use { it.listDevices() } }
        } catch (e: CancellationException) { throw e }
        catch (_: Exception) { state.error = "机身库不可用，请检查空间后重试" }
    }
    return rows
}

@Composable
fun DeviceCard(state: StudioState) {
    val rows = deviceRows(state)
    val installed = rows.filter { it.status == DeviceStatus.INSTALLED }
    val count = installed.count { it.isCustom }
    val bytes = installed.sumOf { it.bytes }
    val c = Pika.current
    Column(Modifier.fillMaxWidth().background(c.surface,RoundedCornerShape(18.dp))
        .clickable { state.deviceFocus = "" }.padding(16.dp),Arrangement.spacedBy(9.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.Outlined.PhotoCamera,null,tint = c.accent)
            Text("设备边框素材库",Modifier.weight(1f).padding(start = 8.dp),style = PikaTypography.titleMedium)
            Icon(Icons.Outlined.ChevronRight,null,tint = c.accent)
        }
        Text("已装 ${installed.size - count} / 117 视图  ·  自定义 $count")
        LinearProgressIndicator(progress = { bytes.toFloat() / (71 * MIB) },modifier = Modifier.fillMaxWidth())
        Text("${sizeLabel(bytes)} / 71 MiB",style = PikaTypography.labelMedium,color = c.secondary)
    }
}

@Composable
fun DeviceControls(state: StudioState, mat: Mat, model: String, change: (Mat) -> Unit) {
    val rows = deviceRows(state)
    val context = LocalContext.current
    val c = Pika.current
    var current by remember { mutableStateOf<DeviceEntry?>(null) }
    var choosing by remember { mutableStateOf(false) }
    var margin by remember { mutableStateOf(false) }
    LaunchedEffect(rows,mat.selection,model) {
        if (rows.isNotEmpty()) {
            try {
                current = withContext(Dispatchers.IO) {
                    context.deviceStore().use { it.resolveDevice(mat.selection,model) }
                }
            } catch (e: CancellationException) { throw e }
            catch (_: Exception) { state.error = "无法识别机身" }
        }
    }
    fun choose(id: String, row: DeviceEntry? = null) {
        change(mat.copy(cameraId = id,bodyPng = null,finish = row?.finish,viewMode = row?.viewMode ?: "base"))
        choosing = false
    }
    val entry = current
    if (entry?.status == DeviceStatus.MISSING && mat.bodyPng == null) {
        Row(Modifier.padding(horizontal = 12.dp).fillMaxWidth().background(c.accent.copy(.10f),Pill)
            .padding(start = 10.dp,end = 4.dp),verticalAlignment = Alignment.CenterVertically) {
            Text("${entry.name} 未安装，已用通用图",Modifier.weight(1f),style = PikaTypography.bodySmall)
            Capsule("前往导入",primary = true) { state.deviceFocus = entry.asset }
        }
    }
    Row(Modifier.padding(horizontal = 12.dp),verticalAlignment = Alignment.CenterVertically) {
        if (margin) {
            Slider(mat.width,{ change(mat.copy(width = it)) },Modifier.weight(1f).semantics { contentDescription = "留白" },valueRange = 0f..20f)
        } else Row(Modifier.weight(1f).horizontalScroll(rememberScrollState()).padding(vertical = 6.dp),
            Arrangement.spacedBy(6.dp)) {
            val title = when {
                mat.bodyPng != null -> "旧机身"
                mat.selection.cameraId == "auto" -> "自动识别 · ${entry?.name ?: "相机"}"
                else -> entry?.name ?: "选择机型"
            }
            Capsule(title) { choosing = true }
            val variants = rows.filter { it.cameraId == entry?.cameraId }
            if (variants.size > 1) variants.forEach { v ->
                Capsule(v.viewTitle,selected = v.asset == entry?.asset) { choose(mat.selection.cameraId,v) }
            }
        }
        Capsule(if (margin) "完成" else "留白 %.1f%%".format(mat.width)) { margin = !margin }
    }
    if (choosing) StudioSheet({ choosing = false }) {
        var search by remember { mutableStateOf("") }
        OutlinedTextField(search,{ search = it },label = { Text("搜索品牌或机型") },singleLine = true)
        Capsule("自动识别",selected = mat.selection.cameraId == "auto") { choose("auto") }
        rows.filter { it.viewMode == "base" && "${it.brand} ${it.name}".contains(search,true) }.forEach { v ->
            TextButton({ choose(v.cameraId,v) }) { Text("${v.brand}  ·  ${v.name}") }
        }
    }
}

private data class Draft(val row: DeviceEntry?, val bytes: ByteArray, val image: Bitmap)

private fun Context.stageDevice(uri: Uri,limit: Int): File {
    val file = File.createTempFile("device-", ".tmp",cacheDir)
    try {
        checkNotNull(contentResolver.openInputStream(uri)).use { input ->
            file.outputStream().use { output ->
                val buffer = ByteArray(65536)
                var size = 0
                while (true) {
                    val n = input.read(buffer)
                    if (n < 0) break
                    size += n
                    if (size > limit * MIB) throw CoreException.Invalid("文件超过 $limit MiB")
                    output.write(buffer,0,n)
                }
            }
        }
        return file
    } catch (e: Exception) { file.delete(); throw e }
}

private fun File.readDraft(row: DeviceEntry?): Draft {
    val info = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeFile(path,info)
    if (info.outMimeType != "image/png" || info.outWidth !in 2..2048 || info.outHeight !in 2..2048)
        throw CoreException.Invalid("请选择 2–2048 像素的透明 PNG")
    return Draft(row,readBytes(),checkNotNull(BitmapFactory.decodeFile(path)))
}

@Composable
fun DeviceLibraryScreen(state: StudioState,focus: String) {
    val context = LocalContext.current
    val c = Pika.current
    val rows = deviceRows(state)
    val scope = rememberCoroutineScope()
    var search by rememberSaveable { mutableStateOf("") }
    var installed by rememberSaveable { mutableStateOf(false) }
    var target by rememberSaveable { mutableStateOf<String?>(null) }
    var draft by remember { mutableStateOf<Draft?>(null) }
    var pending by remember { mutableStateOf<Pair<File,PackSummary>?>(null) }
    var deleting by remember { mutableStateOf<DeviceEntry?>(null) }
    var busy by remember { mutableStateOf(false) }
    var notice by remember { mutableStateOf("") }
    fun runTask(action: suspend () -> Unit) {
        if (busy) return
        busy = true
        notice = ""
        scope.launch {
            try { action() }
            catch (e: CancellationException) { throw e }
            catch (e: CoreException.Invalid) { state.error = e.detail }
            catch (_: Exception) { state.error = "操作失败，请检查文件格式与可用空间后重试" }
            finally { busy = false }
        }
    }
    fun discard() { pending?.first?.delete(); pending = null }
    DisposableEffect(Unit) { onDispose { discard() } }
    val pickPack = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) runTask {
            pending = withContext(Dispatchers.IO) {
                val file = context.stageDevice(uri,96)
                try { file to context.deviceStore().use { it.inspectPikabodies(file.path) } }
                catch (e: Exception) { file.delete(); throw e }
            }
        }
    }
    val pickPng = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        val asset = target
        if (uri != null) runTask {
            draft = withContext(Dispatchers.IO) {
                val file = context.stageDevice(uri,18)
                try {
                    val row = asset?.let { key -> context.deviceStore().use { it.listDevices().first { v -> v.asset == key } } }
                    file.readDraft(row)
                } finally { file.delete() }
            }
        }
    }
    val savePack = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri != null) runTask {
            val result = withContext(Dispatchers.IO) {
                val file = File(context.cacheDir,UUID.randomUUID().toString())
                try {
                    val result = context.deviceStore().use { it.exportPikabodies(file.path) }
                    checkNotNull(context.contentResolver.openOutputStream(uri,"wt")).use { out ->
                        file.inputStream().use { it.copyTo(out) }
                    }
                    result
                } finally { file.delete() }
            }
            notice = "已导出 ${result.exportedCount} 个视图，跳过 ${result.skippedCustomCount} 个本机私有机身"
        }
    }
    fun back() { if (!busy) state.deviceFocus = null }
    BackHandler { back() }
    val scroll = rememberLazyListState()
    LaunchedEffect(rows.isNotEmpty(),focus,search,installed) {
        val index = rows.indexOfFirst { it.asset == focus }
        if (index >= 0 && search.isEmpty() && !installed) scroll.scrollToItem(index + 1)
        else if (search.isNotEmpty() || installed) scroll.scrollToItem(0)
    }
    val filtered = rows.filter { (!installed || it.status == DeviceStatus.INSTALLED) &&
        "${it.brand} ${it.name} ${it.asset}".contains(search,true) }
    Column(Modifier.fillMaxSize().background(c.bg).padding(horizontal = 14.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconButton(::back) { Icon(Icons.AutoMirrored.Outlined.ArrowBack,"返回") }
            Text("设备边框素材库",style = PikaTypography.titleLarge)
        }
        OutlinedTextField(search,{ search = it },Modifier.fillMaxWidth(),singleLine = true,label = { Text("搜索品牌或机型") })
        if (busy) LinearProgressIndicator(Modifier.fillMaxWidth())
        if (notice.isNotEmpty()) TextButton({ notice = "" }) { Text("$notice  ×") }
        LazyColumn(Modifier.weight(1f),state = scroll,verticalArrangement = Arrangement.spacedBy(6.dp)) {
            item {
                Row(Modifier.horizontalScroll(rememberScrollState()).padding(vertical = 10.dp),Arrangement.spacedBy(8.dp)) {
                    Capsule("导入素材包",primary = true) { if (!busy) pickPack.launch(arrayOf("*/*")) }
                    Capsule("自定义机身") { if (!busy) { target = null; pickPng.launch(arrayOf("image/png")) } }
                    if (rows.any { it.status == DeviceStatus.INSTALLED && !it.isCustom })
                        Capsule("导出素材包") { if (!busy) savePack.launch("PikaFolio.pikabodies") }
                }
                Text("桌面 .pikabodies 仅包含登记视图，自定义机身仅保留在本机。",style = PikaTypography.bodySmall,color = c.secondary)
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("只看已装",Modifier.weight(1f))
                    Switch(installed,{ installed = it })
                }
                if (filtered.isEmpty()) Text("没有符合条件的机身")
            }
            items(filtered,key = { it.asset }) { row ->
                val bg = if (row.asset == focus) c.accent.copy(.12f) else c.surface
                Row(Modifier.fillMaxWidth().background(bg,RoundedCornerShape(16.dp)).padding(10.dp),
                    verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(row.name,style = PikaTypography.titleMedium)
                        Text("${row.brand} · ${row.viewTitle}",style = PikaTypography.bodySmall,color = c.secondary)
                    }
                    when {
                        row.status == DeviceStatus.BUILTIN -> Text("内置",color = c.secondary)
                        row.isCustom -> Text("私有",color = c.accent)
                        else -> TextButton({ target = row.asset; pickPng.launch(arrayOf("image/png")) },enabled = !busy) {
                            Text(if (row.status == DeviceStatus.MISSING) "未装 · 导入" else "已装 · 替换")
                        }
                    }
                    if (row.status == DeviceStatus.INSTALLED) IconButton({ deleting = row },enabled = !busy) {
                        Icon(Icons.Outlined.Delete,"删除 ${row.name} ${row.viewTitle}",tint = c.reject)
                    }
                }
            }
        }
    }
    pending?.let { (file,s) ->
        AlertDialog(onDismissRequest = ::discard,title = { Text("确认导入素材包？") },
            text = { Text("新增 ${s.added} · 覆盖 ${s.replaced} · 导入后占用 ${sizeLabel(s.netBytes)}") },
            dismissButton = { TextButton(::discard) { Text("取消") } },
            confirmButton = { TextButton({
                pending = null
                runTask {
                    try {
                        withContext(Dispatchers.IO) { context.deviceStore().use { it.importPikabodies(file.path) } }
                        state.deviceRevision++
                        notice = "已导入 ${s.added + s.replaced} 个视图"
                    } finally { file.delete() }
                }
            }) { Text("导入") } })
    }
    deleting?.let { row ->
        AlertDialog(onDismissRequest = { deleting = null },text = { Text("删除 ${row.name} · ${row.viewTitle}？") },
            dismissButton = { TextButton({ deleting = null }) { Text("取消") } },
            confirmButton = { TextButton({
                deleting = null
                runTask {
                    withContext(Dispatchers.IO) { context.deviceStore().use { it.removeDeviceBody(row.asset) } }
                    state.deviceRevision++
                    notice = "已删除 ${row.name}"
                }
            }) { Text("删除",color = c.reject) } })
    }
    draft?.let { d ->
        CalibrationSheet(d,busy,{ draft = null }) { name,family,rect ->
            runTask {
                withContext(Dispatchers.IO) {
                    context.deviceStore().use { it.importDevicePng(d.row?.asset.orEmpty(),rect,d.bytes,name,family) }
                }
                state.deviceRevision++
                notice = "机身已保存"
                draft = null
            }
        }
    }
}

@Composable
private fun CalibrationSheet(draft: Draft, busy: Boolean, close: () -> Unit, save: (String?,String,ScreenRect) -> Unit) {
    val c = Pika.current
    var name by remember { mutableStateOf("") }
    var family by remember { mutableStateOf(draft.row?.family ?: "camera") }
    val start = remember(family) { draft.row?.rect ?: deviceRegistry().first { it.family == family }.rect }
    var rect by remember(start) { mutableStateOf(start) }
    StudioSheet({ if (!busy) close() }) {
        Text(draft.row?.name ?: "自定义机身",style = PikaTypography.titleLarge)
        if (draft.row == null) {
            OutlinedTextField(name,{ name = it.take(64) },singleLine = true,label = { Text("自定义机身名称") })
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Capsule("相机",selected = family == "camera") { family = "camera" }
                Capsule("手机",selected = family == "phone") { family = "phone" }
            }
        }
        Box(Modifier.fillMaxWidth().height(180.dp).background(c.stage),contentAlignment = Alignment.Center) {
            val ratio = draft.image.width.toFloat() / draft.image.height
            Box(Modifier.aspectRatio(ratio)) {
                Image(draft.image.asImageBitmap(),"屏幕标定预览",Modifier.fillMaxSize())
                Canvas(Modifier.fillMaxSize()) {
                    val origin = Offset(size.width * rect.x.toFloat(),size.height * rect.y.toFloat())
                    val bounds = Size(size.width * rect.w.toFloat(),size.height * rect.h.toFloat())
                    val radius = CornerRadius(bounds.minDimension * rect.radius.toFloat())
                    drawRoundRect(c.accent.copy(.28f),origin,bounds,radius)
                    drawRoundRect(c.accent,origin,bounds,radius,style = Stroke(2.dp.toPx()))
                }
            }
        }
        Axis("横向 X",rect.x,0.0,1-rect.w) { rect = rect.copy(x = it) }
        Axis("纵向 Y",rect.y,0.0,1-rect.h) { rect = rect.copy(y = it) }
        Axis("宽度",rect.w,0.02,1-rect.x) { rect = rect.copy(w = it) }
        Axis("高度",rect.h,0.02,1-rect.y) { rect = rect.copy(h = it) }
        Axis("圆角",rect.radius,0.0,0.5) { rect = rect.copy(radius = it) }
        Row(Modifier.fillMaxWidth(),Arrangement.SpaceBetween) {
            TextButton({ rect = start }) { Text("重置标定") }
            Button({ save(name.takeIf { draft.row == null },family,rect) },enabled = !busy && (draft.row != null || name.isNotBlank())) {
                Text(if (busy) "保存中" else "保存")
            }
        }
    }
}

@Composable
private fun Axis(label: String,value: Double,min: Double,max: Double,change: (Double) -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(label,Modifier.width(50.dp),style = PikaTypography.bodySmall)
        Slider(value.toFloat(),{ change(it.toDouble()) },Modifier.weight(1f).semantics { contentDescription = label },
            valueRange = min.toFloat()..max.coerceAtLeast(min).toFloat())
        Text("%.1f%%".format(value * 100),Modifier.width(54.dp),style = PikaTypography.labelMedium)
    }
}
