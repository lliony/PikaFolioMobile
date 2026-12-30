@file:OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
package com.pikafolio.mobile.ui

import uniffi.pika_core.OrderBy
import uniffi.pika_core.groupBursts
import uniffi.pika_core.BurstInput
import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.foundation.shape.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.*
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.*
import coil.compose.AsyncImage
import com.pikafolio.mobile.media.*
import com.pikafolio.mobile.theme.*
import com.pikafolio.mobile.ffi.*
import kotlinx.coroutines.*

@Composable
fun GalleryScreen(
    state: StudioState, photos: List<Photo>, device: Boolean, message: String,
    switchSource: () -> Unit, permissions: () -> Unit, importPhotos: () -> Unit, update: (Photo) -> Unit, open: (Photo) -> Unit
) {
    val c = Pika.current
    var multi by state::multiSelect
    var selected by remember(device) { mutableStateOf(setOf<String>()) }
    DisposableEffect(device) { onDispose { state.multiSelect = false } }
    val tagsOpen = remember { mutableStateOf(false) }
    var expanded by remember { mutableStateOf(emptySet<String>()) }
    var dialog by remember { mutableStateOf("") }
    var template by remember { mutableStateOf("{date}-{index}") }
    val filter = state.filter
    var adding by remember { mutableStateOf(false) }
    var name by remember { mutableStateOf("") }
    if (adding) AlertDialog(onDismissRequest = { adding = false }, title = { Text("新建集合") },
        text = { OutlinedTextField(name, { name = it }, singleLine = true) },
        confirmButton = { TextButton(enabled = name.isNotBlank(), onClick = {
            state.change { db ->
                val id = db.createCollection(name)
                state.albums = db.collections()
                selected.forEach { uri -> photos.find { it.uri == uri }?.let { db.membership(id,it.catalogId,true) } }
                state.select(id)
                selected = emptySet()
                adding = false
                name = ""
            }
        }) { Text("创建") } })
    
    val comparator = when (state.sort) {
        OrderBy.DATE -> compareBy<Photo> { it.takenAt }
        OrderBy.NAME -> compareBy { it.name.lowercase() }
        OrderBy.RATING -> compareBy { it.rating }
    }
    val query = state.keyword.trim()
    val filtered = photos.filter {
        (!state.hideRejected || it.flag != -1) &&
        (state.camera.isEmpty() || state.camera == it.camera) &&
        (state.lens.isEmpty() || state.lens == it.lens) &&
        (state.kind == "all" || state.kind == it.kind) &&
        (state.tagIds.isEmpty() || it.catalogId in state.tagged) &&
            (query.isEmpty() || it.name.contains(query,true) || it.location.contains(query,true) || it.camera.contains(query,true))
    }.sortedWith(if (state.descending) comparator.reversed() else comparator).filter { state.album == null || it.uri in state.members }.filter {
        when (filter) {
            1 -> it.flag == 1
            2 -> it.rating >= 4
            3 -> it.queued
            4 -> it.type == "RAW+JPG"
            5 -> it.camera.isNotEmpty()
            else -> true
        }
    }
    val bursts = remember(filtered,state.collapse) {
        if (!state.collapse || !CoreBridge.linked) emptyList() else groupBursts(filtered.map {
            BurstInput(it.uri,it.takenAt / 1000,it.dhash,it.flag == 1,it.kind == "video")
        })
    }
    val counts = bursts.associate { it.cover to it.ids.size }
    val hidden = bursts.filter { it.cover !in expanded }.flatMap { it.ids - it.cover }.toSet()
    val visible = filtered.filterNot { it.uri in hidden }
    val chosenPhotos = filtered.filter { it.uri in selected }
    LaunchedEffect(filtered) { selected = chosenPhotos.map { it.uri }.toSet() }
    if (dialog == "筛选") StudioSheet({ dialog = "" }) {
        Text("视图与筛选",style = MaterialTheme.typography.titleLarge)
        Rail {
            Capsule(if (state.timeline) "时间轴" else "网格") { state.timeline = !state.timeline }
            Capsule(if (state.fill) "填满" else "完整") { state.fill = !state.fill }
            (2..4).forEach { n -> Capsule("$n 列",selected = state.columns == n) { state.columns = n } }
        }
        Rail {
            Capsule("隐藏淘汰片",selected = state.hideRejected) { state.hideRejected = !state.hideRejected }
            Capsule("折叠连拍",selected = state.collapse) { state.collapse = !state.collapse; expanded = emptySet() }
        }
        Rail {
            mapOf("all" to "全部","photo" to "照片","raw" to "RAW","live" to "实况","video" to "视频").forEach { (key,label) ->
                Capsule(label,selected = state.kind == key) { state.kind = key }
            }
        }
        Rail {
            Capsule("全部相机",selected = state.camera.isEmpty()) { state.camera = "" }
            photos.map { it.camera }.filter { it.isNotBlank() }.distinct().sorted().forEach { name ->
                Capsule(name,selected = state.camera == name) { state.camera = name }
            }
        }
        Rail {
            Capsule("全部镜头",selected = state.lens.isEmpty()) { state.lens = "" }
            photos.map { it.lens }.filter { it.isNotBlank() }.distinct().sorted().forEach { name ->
                Capsule(name,selected = state.lens == name) { state.lens = name }
            }
        }
        Capsule("查看 ${filtered.size} 项",primary = true) { dialog = "" }
    }
    if (dialog == "评分") StudioSheet({ dialog = "" }) {
        Rail { (0..5).forEach { n -> Capsule("$n 星") {
            val changed = chosenPhotos.any { it.rating != n }
            chosenPhotos.forEach { update(it.copy(rating = n)) }
            if (changed) state.markUsageFeature(uniffi.pika_core.UsageFeature.RATE)
            dialog = ""
        } } }
    }
    if (dialog == "集合") StudioSheet({ dialog = "" }) {
        Capsule("新建集合") { adding = true; dialog = "" }
        state.albums.forEach { album ->
            Capsule("加入 " + album.name) { state.change { db ->
                chosenPhotos.forEach { db.membership(album.id,it.catalogId,true) }
                state.select(state.album)
                selected = emptySet(); dialog = ""
            } }
        }
    }
    if (dialog == "模板重命名" || dialog == "移除导入") {
        val rename = dialog == "模板重命名"
        val imports = chosenPhotos.filter { it.uri in state.received }
        AlertDialog(onDismissRequest = { dialog = "" },title = { Text(dialog) },text = {
            if (rename) OutlinedTextField(template,{ template = it },singleLine = true,label = { Text("{date}-{name}-{index}") })
            else Text("从图库移除 ${imports.size} 项本地导入记录，保留文件和系统相册。")
        },dismissButton = { TextButton({ dialog = "" }) { Text("取消") } },
            confirmButton = { TextButton(enabled = if (rename) template.isNotBlank() else imports.isNotEmpty(), onClick = {
                state.change { db ->
                    if (rename) {
                        val names = db.batchRename(chosenPhotos.map { it.catalogId },template)
                        chosenPhotos.zip(names).forEach { (photo,newName) -> state.edits[photo.uri] = photo.copy(name = newName) }
                    } else imports.forEach { p ->
                        db.savePreference("removed:" + p.uri.substringAfterLast('/'),"1")
                        state.received.remove(p.uri); state.sendQueue.remove(p.uri); state.failedUploads.remove(p.uri)
                    }
                    selected = emptySet(); dialog = ""
                }
            }) { Text("确定") } })
    }
    BackHandler(multi) { multi = false; selected = emptySet() }
    Column {
        Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically) {
            AsyncImage(LocalContext.current.applicationInfo.icon, null, Modifier.size(36.dp).clip(RoundedCornerShape(10.dp)))
            Column(Modifier.weight(1f).padding(start = 8.dp).clickable(onClick = switchSource)) {
                Text("PikaFolio", style = MaterialTheme.typography.headlineSmall, color = c.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("${if (device) "系统相册" else "示例画册"} · ${photos.size} 张", color = c.secondary, fontSize = 11.sp, lineHeight = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Icon(Icons.Outlined.KeyboardArrowDown, "切换图库来源", Modifier.size(14.dp), tint = c.secondary)
                }
            }
            IconButton(importPhotos) {
                Icon(Icons.Outlined.AddPhotoAlternate, "从相册导入多张照片", tint = c.accent)
            }
            IconButton({ state.enqueue(chosenPhotos) }) {
                Box {
                    Icon(Icons.Outlined.SwapHoriz,"局域网快传",tint = c.accent)
                    if (state.busy) CircularProgressIndicator(Modifier.size(12.dp).align(Alignment.TopEnd))
                    else if (state.online) Box(Modifier.size(8.dp).align(Alignment.TopEnd).background(c.keep,CircleShape))
                }
            }
            Capsule(if (multi) "完成" else "多选", selected = multi) { multi = !multi; selected = emptySet() }
        }
        SearchTools(state,chosenPhotos,tagsOpen) { selected = emptySet() }
        if (device) Rail {
            Text(message.ifEmpty { "系统相册" }, fontSize = 12.sp, color = c.secondary)
            Capsule("管理授权", onClick = permissions)
        }
        Rail {
            Capsule("视图与筛选",selected = state.hideRejected || state.kind != "all" || state.camera.isNotEmpty() || state.lens.isNotEmpty()) { dialog = "筛选" }
            if (multi) {
                val allSelected = filtered.isNotEmpty() && selected.size >= filtered.size
                Capsule(if (allSelected) "取消全选" else "全选", selected = allSelected) {
                    selected = if (allSelected) emptySet() else filtered.map { it.uri }.toSet()
                }
            }
            listOf("全部", "留旗", "四星+", "待导出", "RAW+JPG", "器材").forEachIndexed { i, label ->
                Capsule(label, selected = filter == i) { state.filter = i; state.change { it.savePreference("filter",i.toString()) } }
            }
        }
        if (state.catalog != null) Rail {
            Capsule("全部画册", selected = state.album == null) { state.change { state.select(null) } }
            state.albums.forEach { album ->
                val active = album.id == state.album
                val action = if (selected.isEmpty()) "" else if (active) "移出 · " else "加入 · "
                Capsule(action + album.name, selected = active) {
                    state.change { db ->
                        if (selected.isEmpty()) state.select(album.id)
                        else {
                            photos.filter { it.uri in selected }.forEach { db.membership(album.id,it.catalogId,!active) }
                            state.select(state.album)
                            selected = emptySet()
                        }
                    }
                }
            }
            Capsule("新建集合") { adding = true }
        }
        val tileBounds = remember { mutableStateMapOf<String, Rect>() }
        var gridOrigin by remember { mutableStateOf(Offset.Zero) }
        var dragSelecting by remember { mutableStateOf(false) }
        val latestVisible by rememberUpdatedState(visible)
        val latestSelected by rememberUpdatedState(selected)
        val latestMulti by rememberUpdatedState(multi)
        fun hitIndex(localOffset: Offset): Int {
            val rootPos = gridOrigin + localOffset
            val list = latestVisible
            for (idx in list.indices) {
                val rect = tileBounds[list[idx].uri] ?: continue
                if (rect.contains(rootPos)) return idx
            }
            return -1
        }
        Box(
            Modifier.weight(1f).fillMaxWidth()
                .onGloballyPositioned { gridOrigin = it.positionInRoot() }
                .pointerInput(Unit) {
                    val slop = viewConfiguration.touchSlop
                    val longPressMs = viewConfiguration.longPressTimeoutMillis
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
                        val startIdx = hitIndex(down.position)
                        if (startIdx < 0) return@awaitEachGesture
                        var activeDrag = false
                        var dragSelectMode = true
                        var baseSelection = latestSelected
                        val startPos = down.position
                        val startTime = System.currentTimeMillis()
                        try {
                            while (true) {
                                val event = awaitPointerEvent(PointerEventPass.Initial)
                                val change = event.changes.firstOrNull { it.id == down.id } ?: break
                                if (!change.pressed) break
                                val dx = change.position.x - startPos.x
                                val dy = change.position.y - startPos.y
                                val elapsed = System.currentTimeMillis() - startTime
                                if (!activeDrag) {
                                    val moved = kotlin.math.hypot(dx.toDouble(), dy.toDouble()) > slop
                                    if (latestMulti && moved && kotlin.math.abs(dx) > kotlin.math.abs(dy) * 0.8f) {
                                        activeDrag = true
                                    } else if (!moved && elapsed >= longPressMs) {
                                        activeDrag = true
                                    } else if (moved && !latestMulti) {
                                        break
                                    } else if (moved && latestMulti && kotlin.math.abs(dy) > kotlin.math.abs(dx) * 1.4f) {
                                        break
                                    }
                                    if (activeDrag) {
                                        multi = true
                                        dragSelecting = true
                                        baseSelection = latestSelected
                                        val uri = latestVisible[startIdx].uri
                                        dragSelectMode = uri !in baseSelection
                                        selected = if (dragSelectMode) baseSelection + uri else baseSelection - uri
                                        change.consume()
                                    }
                                } else {
                                    change.consume()
                                    val idx = hitIndex(change.position)
                                    if (idx >= 0) {
                                        val lo = minOf(startIdx, idx)
                                        val hi = maxOf(startIdx, idx)
                                        val rangeUris = latestVisible.subList(lo, hi + 1).map { it.uri }.toSet()
                                        selected = if (dragSelectMode) baseSelection + rangeUris else baseSelection - rangeUris
                                    }
                                }
                            }
                        } finally {
                            dragSelecting = false
                        }
                    }
                }
        ) {
            if (visible.isEmpty()) Text("暂无照片 · 切换筛选或画册", Modifier.align(Alignment.Center), color = c.secondary)
            LazyColumn(
                userScrollEnabled = !dragSelecting,
                contentPadding = PaddingValues(start = 14.dp, end = 14.dp, bottom = if (multi) 78.dp else 16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                visible.groupBy { if (state.timeline) it.day else null }.forEach { (date, group) ->
                    if (date != null) item {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text("%02d".format(date.dayOfMonth), style = MaterialTheme.typography.displaySmall, color = c.text)
                            Text("${date.year} 年 ${date.monthValue} 月", Modifier.padding(start = 10.dp), fontSize = 13.sp, color = c.secondary)
                            Spacer(Modifier.weight(1f))
                            Text(group.first().location, fontSize = 13.sp, color = c.secondary)
                        }
                    }
                    val rows = group.chunked(state.columns)
                    items(rows) { row ->
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            row.forEach { p ->
                                val chosen = p.uri in selected
                                val shape = RoundedCornerShape(12.dp)
                                Box(Modifier.weight(1f).aspectRatio(1.08f).clip(shape)
                                    .onGloballyPositioned { tileBounds[p.uri] = it.boundsInRoot() }
                                    .background(c.subtle).then(if (chosen) Modifier.border(3.dp,c.accent,shape) else Modifier)
                                    .clickable {
                                        if (!multi) open(p)
                                        else selected = if (chosen) selected - p.uri else selected + p.uri
                                    }) {
                                    MediaThumbnail(p,Modifier.fillMaxSize(),state.fill)
                                    if (p.kind == "video") Icon(Icons.Outlined.PlayArrow,"播放视频",Modifier.align(Alignment.Center)
                                        .background(Color.Black.copy(.5f),CircleShape).padding(5.dp),Color.White)
                                    counts[p.uri]?.let { n ->
                                        Text(if (p.uri in expanded) "收起" else "连拍 $n",Modifier.align(Alignment.Center)
                                            .background(Color.Black.copy(.7f),Pill).clickable {
                                                expanded = if (p.uri in expanded) expanded - p.uri else expanded + p.uri
                                            }.padding(6.dp),color = Color.White,fontSize = 12.sp)
                                    }
                                    if (multi) {
                                        Box(
                                            Modifier.align(Alignment.TopEnd).padding(8.dp).size(24.dp).clip(CircleShape)
                                                .background(if (chosen) c.accent else Color.Black.copy(.42f))
                                                .border(1.5.dp, if (chosen) c.accent else Color.White.copy(.9f), CircleShape),
                                            contentAlignment = Alignment.Center
                                        ) {
                                            if (chosen) Icon(Icons.Outlined.Check, "已选中", Modifier.size(15.dp), c.onAccent)
                                        }
                                    }
                                    if (!multi && p.queued && state.columns < 4) Icon(Icons.Outlined.Check,"待导出",Modifier.padding(9.dp)
                                        .background(c.accent,CircleShape).padding(4.dp).size(15.dp), c.onAccent)
                                    if (!multi && state.columns < 4) Text(if (filter == 5) p.camera else p.type, Modifier.align(Alignment.TopEnd).padding(9.dp)
                                        .background(Color.Black.copy(.56f),Pill).padding(horizontal = 8.dp, vertical = 3.dp),
                                        fontSize = 10.sp, color = Color.White,maxLines = 1)
                                    if (state.columns < 4 && (chosen || p.rating > 0 || p.flag != 0)) Row(Modifier.align(Alignment.BottomStart).padding(8.dp).background(Color.Black.copy(.55f),Pill)
                                        .padding(horizontal = 6.dp, vertical = 3.dp)) {
                                        if (state.columns == 3 && p.rating > 0) Text("${p.rating}★",fontSize = 10.sp,color = Color(0xFFDDBD8B))
                                        else repeat(p.rating) { Icon(Icons.Outlined.Star,null, Modifier.size(14.dp), Color(0xFFDDBD8B)) }
                                        if (p.flag != 0) Icon(if (p.flag > 0) Icons.Outlined.Flag else Icons.Outlined.Close,
                                            if (p.flag > 0) "留旗" else "弃旗", Modifier.size(15.dp), if (p.flag > 0) Color(0xFF6CD3A1) else Color(0xFFFF817A))
                                        if (chosen && state.columns == 2) Text(" 已选", fontSize = 11.sp, color = Color.White)
                                    }
                                }
                            }
                            repeat(state.columns - row.size) { Spacer(Modifier.weight(1f)) }
                        }
                    }
                }
            }
            if (multi && selected.isNotEmpty()) Row(Modifier.align(Alignment.BottomCenter).padding(8.dp)
                .background(c.surface,Pill).horizontalScroll(rememberScrollState()).padding(9.dp), Arrangement.spacedBy(8.dp)) {
                Capsule("快传 · ${chosenPhotos.size}",primary = true) { state.enqueue(chosenPhotos) }
                Capsule("打标") { tagsOpen.value = true }
                listOf("评分","集合","模板重命名","移除导入").forEach { action -> Capsule(action) { dialog = action } }
                listOf("留旗","加入导出","移出导出").forEachIndexed { i, label ->
                    Capsule("$label · ${selected.size}") {
                        val targets = photos.filter { it.uri in selected }
                        val flagChanged = i == 0 && targets.any { it.flag != 1 }
                        targets.forEach {
                            update(when (i) {
                                0 -> it.copy(flag = 1)
                                1 -> it.copy(queued = it.kind != "video")
                                else -> it.copy(queued = false)
                            })
                        }
                        if (flagChanged) state.markUsageFeature(uniffi.pika_core.UsageFeature.RATE)
                        state.notice = when (i) {
                            0 -> "已留旗 ${targets.size} 张"
                            1 -> "已加入 ${targets.count { it.kind != "video" }} 张到导出队列"
                            else -> "已从导出队列移出 ${targets.size} 张"
                        }
                        selected = emptySet()
                        multi = false
                    }
                }
            }
        }
    }
}

@Composable
internal fun MediaThumbnail(photo: Photo, modifier: Modifier, fill: Boolean) {
    val scale = if (fill) ContentScale.Crop else ContentScale.Fit
    if (photo.kind == "video") {
        val resolver = LocalContext.current.contentResolver
        key(photo.uri) {
            val still by produceState<android.graphics.Bitmap?>(null) {
                value = withContext(Dispatchers.IO) {
                    runCatching { resolver.loadThumbnail(android.net.Uri.parse(photo.uri),android.util.Size(512,512),null) }.getOrNull()
                }
            }
            AsyncImage(still,photo.name,modifier,contentScale = scale)
        }
    } else AsyncImage(photo.uri,photo.name,modifier,contentScale = scale)
}
