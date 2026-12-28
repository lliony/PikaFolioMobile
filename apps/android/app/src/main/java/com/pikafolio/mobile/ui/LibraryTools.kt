package com.pikafolio.mobile.ui

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.Sort
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.*
import com.pikafolio.mobile.ffi.*
import com.pikafolio.mobile.media.*
import com.pikafolio.mobile.theme.*
import kotlinx.coroutines.*
import uniffi.pika_core.OrderBy

@Composable
fun CropSheet(photo: Photo, update: (Photo) -> Unit, close: () -> Unit) {
    StudioSheet(close) {
        Text("居中裁切", style = MaterialTheme.typography.titleLarge)
        cropRatios.entries.chunked(3).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                row.forEach { (label,ratio) ->
                    Capsule(label, selected = label == photo.cropLabel()) { update(photo.cropped(ratio)); close() }
                }
            }
        }
    }
}

@Composable
private fun DeleteButton(name: String, remove: () -> Unit) {
    var confirm by remember(name) { mutableStateOf(false) }
    IconButton({ confirm = true }) { Icon(Icons.Outlined.Delete,"删除 $name") }
    if (confirm) AlertDialog(onDismissRequest = { confirm = false },
        text = { Text("删除「$name」？照片会保留。") },
        dismissButton = { TextButton({ confirm = false }) { Text("取消") } },
        confirmButton = { TextButton({ confirm = false; remove() }) { Text("删除") } })
}

@Composable
fun CustomPresets(state: StudioState, mat: Mat, apply: (Mat) -> Unit) {
    var saving by remember { mutableStateOf(false) }
    var name by remember { mutableStateOf("") }
    Rail {
        Capsule("＋ 保存当前为预设") { saving = true }
        state.presets.forEach { item ->
            Capsule(item.name) { state.change { apply(readFrame(org.json.JSONObject(item.spec))) } }
            DeleteButton(item.name) { state.change { db ->
                db.deletePreset(item.id)
                state.presets = db.listPresets()
            } }
        }
    }
    if (saving) AlertDialog(onDismissRequest = { saving = false }, title = { Text("保存边框预设") },
        text = { OutlinedTextField(name,{ name = it.take(30) },singleLine = true,label = { Text("预设名称") }) },
        confirmButton = { TextButton(enabled = name.isNotBlank(),onClick = {
            state.change { db ->
                db.savePreset(name,mat.encode().toString())
                state.presets = db.listPresets()
                name = ""
                saving = false
            }
        }) { Text("保存") } })
}

@Composable
fun SearchTools(state: StudioState, selected: List<Photo>, tagsOpen: MutableState<Boolean>, clear: () -> Unit) {
    val c = Pika.current
    var ordering by remember { mutableStateOf(false) }
    var tagging by tagsOpen
    val labels = mapOf(OrderBy.DATE to "拍摄时间",OrderBy.NAME to "名称",OrderBy.RATING to "星级")
    Row(Modifier.padding(horizontal = 12.dp),verticalAlignment = Alignment.CenterVertically) {
        OutlinedTextField(state.keyword,{ state.keyword = it }, Modifier.weight(1f), singleLine = true,
            shape = Pill,placeholder = { Text("搜索照片",fontSize = 13.sp) },
            trailingIcon = { if (state.keyword.isNotEmpty()) IconButton({ state.keyword = "" }) {
                Icon(Icons.Outlined.Close,"清除搜索")
            } else Icon(Icons.Outlined.Search,"搜索") })
        Box {
            IconButton({ ordering = true }) { Icon(Icons.AutoMirrored.Outlined.Sort,"排序",tint = c.accent) }
            DropdownMenu(ordering,{ ordering = false }) {
                labels.forEach { (order,label) ->
                    listOf(false,true).forEach { desc ->
                        val active = state.sort == order && state.descending == desc
                        DropdownMenuItem(text = { Text((if (active) "✓ " else "") + label + if (desc) " ↓" else " ↑") },
                            onClick = { state.sort = order; state.descending = desc; ordering = false })
                    }
                }
            }
        }
        if (state.catalog != null) Capsule(if (selected.isEmpty()) "标签 · ${state.tagIds.size}" else "打标 · ${selected.size}",
            selected = state.tagIds.isNotEmpty() || selected.isNotEmpty()) { tagging = true }
    }
    if (tagging) StudioSheet({ tagging = false }) {
        var name by remember { mutableStateOf("") }
        Text(if (selected.isEmpty()) "筛选同时含有这些标签的照片" else "为 ${selected.size} 张照片打标")
        Row(verticalAlignment = Alignment.CenterVertically) {
            OutlinedTextField(name,{ name = it.take(30) },Modifier.weight(1f),singleLine = true,label = { Text("标签名称") })
            TextButton(enabled = name.isNotBlank(), onClick = {
                state.change { db ->
                    db.createTag(name)
                    state.refreshTags(db)
                    name = ""
                }
            }) { Text("新建") }
        }
        if (state.tagIds.isNotEmpty()) TextButton({ state.change { state.refreshTags(it,emptySet()) } }) { Text("清除标签筛选") }
        state.tags.forEach { tag ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                val active = tag.id in state.tagIds
                if (selected.isEmpty()) Capsule(tag.name,Modifier.weight(1f),selected = active) {
                    state.change { state.refreshTags(it,if (active) state.tagIds-tag.id else state.tagIds+tag.id) }
                } else {
                    Text(tag.name,Modifier.weight(1f))
                    listOf(true,false).forEach { include ->
                        TextButton({ state.change { db ->
                            db.tagAssets(tag.id,selected.map { it.catalogId },include)
                            state.refreshTags(db)
                            clear()
                            tagging = false
                        } }) { Text(if (include) "添加" else "移除") }
                    }
                }
                DeleteButton(tag.name) { state.change { it.deleteTag(tag.id); state.refreshTags(it) } }
            }
        }
    }
}

@Composable
fun SettingsScreen(state: StudioState, dark: Boolean, theme: () -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var feedback by remember { mutableStateOf("") }
    var license by remember { mutableStateOf("") }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Text("设置", style = PikaTypography.displaySmall, color = Pika.current.text)
        Text("PikaFolio  1.0.0", color = Pika.current.secondary)
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("深色主题", Modifier.weight(1f), color = Pika.current.text)
            Switch(dark,{ theme() })
        }
        DeviceCard(state)
        var summary by remember { mutableStateOf("") }
        Capsule("运行诊断与日志", selected = summary.isNotEmpty()) {
            summary = if (summary.isNotEmpty()) "" else runCatching { state.catalog?.diagnosticSummary() }.getOrNull() ?: "图库暂不可用"
        }
        if (summary.isNotEmpty()) {
            Text(summary, fontSize = 14.sp)
            Text("仅在本机生成，已移除路径、凭据和文件名。", color = Pika.current.secondary)
            Capsule("复制诊断摘要") {
                val clipboard = context.getSystemService(android.content.ClipboardManager::class.java)
                clipboard?.setPrimaryClip(android.content.ClipData.newPlainText("PikaFolio",summary))
                feedback = if (clipboard == null) "剪贴板不可用" else "诊断摘要已复制"
            }
        }
        Capsule("清理预览与临时导出") {
            scope.launch {
                feedback = withContext(Dispatchers.IO) {
                    runCatching {
                        val bytes = listOf("previews","shared-exports").sumOf { folder ->
                            context.cacheDir.resolve(folder).walkBottomUp().sumOf { file ->
                                val size = if (file.isFile) file.length() else 0L
                                if (file.exists()) check(file.delete())
                                size
                            }
                        }
                        "已释放 $bytes 字节，原图、素材与草稿已保留"
                    }.getOrDefault("清理未完成，请稍后重试")
                }
            }
        }
        if (feedback.isNotEmpty()) Text(feedback)
        HorizontalDivider(color = Pika.current.elevated)
        Text("隐私", style = MaterialTheme.typography.titleMedium, color = Pika.current.text)
        Text("照片在本机处理。仅在主动快传时发送所选文件。导出时关闭「保留 EXIF」可移除拍摄信息与位置，画面中的信息条需单独关闭。", color = Pika.current.secondary)
        Text("开源许可", style = MaterialTheme.typography.titleMedium, color = Pika.current.text)
        listOf("Rust-Licenses.txt" to "Rust 依赖与许可证", "OFL.txt" to "Lato 字体 · SIL OFL 1.1").forEach { (file,title) ->
            TextButton({ license = if (license == file) "" else file }) { Text(title) }
            if (license == file) Text(remember(file) {
                context.assets.open(file).bufferedReader().use { it.readText() }
            },fontSize = 12.sp)
        }
        Text("相机品牌、名称及标识归各权利人所有，仅用于识别器材，不代表合作或背书。",color = Pika.current.secondary)
    }
}
