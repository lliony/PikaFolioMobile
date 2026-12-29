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
fun CropSheet(photo: Photo, update: (Photo) -> Unit, onCropChanged: () -> Unit = {}, close: () -> Unit) {
    StudioSheet(close) {
        Text("居中裁切", style = MaterialTheme.typography.titleLarge)
        cropRatios.entries.chunked(3).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                row.forEach { (label,ratio) ->
                    Capsule(label, selected = label == photo.cropLabel()) {
                        val next = photo.cropped(ratio)
                        update(next)
                        if (next.crop != photo.crop) onCropChanged()
                        close()
                    }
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
    var confirmDeleteUsage by remember { mutableStateOf(false) }
    var usageDeleted by remember { mutableStateOf(false) }
    val usage = state.usageStatus
    LaunchedEffect(usage?.revoking, usage?.deleting) {
        while (state.usageStatus?.revoking == true || state.usageStatus?.deleting == true) {
            val wasDeleting = state.usageStatus?.deleting == true
            delay(1800)
            val next = state.refreshUsage()
            if (wasDeleting && next?.deleting == false) usageDeleted = true
        }
    }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Text("设置", style = PikaTypography.displaySmall, color = Pika.current.text)
        Text("PikaFolio  1.0.0", color = Pika.current.secondary)
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("深色主题", Modifier.weight(1f), color = Pika.current.text)
            Switch(dark,{ theme() })
        }
        DeviceCard(state)
        if (usage != null && usage.available) {
            HorizontalDivider(color = Pika.current.elevated)
            Text("使用统计", style = MaterialTheme.typography.titleMedium, color = Pika.current.text)
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text("基础使用统计", color = Pika.current.text)
                    Text("仅记录启动、前台活跃、版本与匿名设备型号/系统版本，不含照片、路径或个人信息", fontSize = 12.sp, color = Pika.current.secondary)
                }
                Switch(
                    checked = usage.basic,
                    enabled = !usage.deleting,
                    onCheckedChange = { enabled ->
                        usageDeleted = false
                        state.configureUsage(enabled, enabled && usage.features)
                    }
                )
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text("功能使用统计", color = Pika.current.text)
                    Text("仅统计看图、评分、裁切、调色、导出、拼图与快传的每日汇总次数", fontSize = 12.sp, color = Pika.current.secondary)
                }
                Switch(
                    checked = usage.features,
                    enabled = usage.basic && !usage.deleting,
                    onCheckedChange = { enabled ->
                        usageDeleted = false
                        state.configureUsage(usage.basic, enabled)
                    }
                )
            }
            Text("默认关闭，免登录使用，可随时关闭撤回授权或删除已上报数据。", fontSize = 12.sp, color = Pika.current.secondary)
            when {
                usage.deleting -> Text("正在提交删除请求…", fontSize = 12.sp, color = Pika.current.secondary)
                usage.revoking && !usage.basic -> Text("正在撤回上报授权…", fontSize = 12.sp, color = Pika.current.secondary)
                usageDeleted -> Text("已删除已上报统计数据", fontSize = 12.sp, color = Pika.current.keep)
            }
            if (usage.canDelete) {
                Capsule("删除已上报数据") { if (!usage.deleting) confirmDeleteUsage = true }
            }
            if (confirmDeleteUsage) AlertDialog(
                onDismissRequest = { confirmDeleteUsage = false },
                title = { Text("删除已上报数据？") },
                text = { Text("将关闭使用统计，撤销上报授权并请求服务器删除本设备已上报的统计记录。") },
                dismissButton = { TextButton({ confirmDeleteUsage = false }) { Text("取消") } },
                confirmButton = {
                    TextButton({
                        confirmDeleteUsage = false
                        usageDeleted = false
                        state.deleteUsage()
                    }) { Text("删除") }
                }
            )
        }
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
