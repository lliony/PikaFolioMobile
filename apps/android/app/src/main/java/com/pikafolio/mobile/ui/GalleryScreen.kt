package com.pikafolio.mobile.ui

import uniffi.pika_core.OrderBy
import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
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

@Composable
fun GalleryScreen(
    state: StudioState, photos: List<Photo>, dark: Boolean, theme: () -> Unit, device: Boolean, message: String,
    switchSource: () -> Unit, permissions: () -> Unit, update: (Photo) -> Unit, open: (Photo) -> Unit
) {
    val c = Pika.current
    var multi by remember(device) { mutableStateOf(false) }
    var selected by remember(device) { mutableStateOf(setOf<String>()) }
    var quick by remember { mutableStateOf(false) }
    if (quick) QuickTransferSheet(state,photos.filter { it.uri in selected }) { quick = false }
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
    val visible = photos.filter {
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
    BackHandler(multi) { multi = false; selected = emptySet() }
    Column {
        Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically) {
            AsyncImage(LocalContext.current.applicationInfo.icon, null, Modifier.size(34.dp).clip(CircleShape))
            Column(Modifier.weight(1f).padding(start = 8.dp).clickable(onClick = switchSource)) {
                Text("PikaFolio", fontFamily = FontFamily.Serif, fontSize = 23.sp, color = c.text, fontWeight = FontWeight.SemiBold)
                Text("${if (device) "系统相册" else "示例画册"} · ${photos.size} 张", color = c.secondary, fontSize = 12.sp)
            }
            IconButton({ quick = true }) { Icon(Icons.Outlined.SwapHoriz,"局域网快传",tint = c.accent) }
            var settings by remember { mutableStateOf(false) }
            IconButton({ settings = true }) { Icon(Icons.Outlined.Settings,"设置", tint = c.accent) }
            if (settings) SettingsSheet(dark,theme) { settings = false }
            Capsule(if (multi) "完成" else "多选", selected = multi) { multi = !multi; selected = emptySet() }
        }
        SearchTools(state,photos.filter { it.uri in selected }) { selected = emptySet() }
        if (device) Rail {
            Text(message.ifEmpty { "系统相册" }, fontSize = 12.sp, color = c.secondary)
            Capsule("管理授权", onClick = permissions)
        }
        Rail {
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
        Box(Modifier.weight(1f).fillMaxWidth()) {
            if (visible.isEmpty()) Text("暂无照片 · 切换筛选或画册", Modifier.align(Alignment.Center), color = c.secondary)
            LazyColumn(contentPadding = PaddingValues(start = 14.dp, end = 14.dp, bottom = if (multi) 78.dp else 16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)) {
                visible.groupBy { if (state.sort == OrderBy.DATE) it.day else null }.forEach { (date, group) ->
                    if (date != null) item {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text("%02d".format(date.dayOfMonth), fontSize = 42.sp, fontFamily = FontFamily.Serif, color = c.text)
                            Text("${date.year} 年 ${date.monthValue} 月", Modifier.padding(start = 10.dp), fontSize = 13.sp, color = c.secondary)
                            Spacer(Modifier.weight(1f))
                            Text(group.first().location, fontSize = 13.sp, color = c.secondary)
                        }
                    }
                    val rows = listOf(group.take(1)) + group.drop(1).chunked(2)
                    itemsIndexed(rows) { index, row ->
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            row.forEach { p ->
                                val chosen = p.uri in selected
                                val shape = RoundedCornerShape(if (index == 0) 16.dp else 14.dp)
                                Box(Modifier.weight(1f).aspectRatio(if (index == 0) 1.57f else 1.08f).clip(shape)
                                    .background(c.subtle).then(if (chosen) Modifier.border(3.dp,c.accent,shape) else Modifier)
                                    .clickable {
                                        if (!multi) open(p)
                                        else selected = if (chosen) selected - p.uri else selected + p.uri
                                    }) {
                                    AsyncImage(p.uri,p.name,Modifier.fillMaxSize(),contentScale = ContentScale.Crop)
                                    if (p.queued) Icon(Icons.Outlined.Check,"待导出",Modifier.padding(9.dp)
                                        .background(c.accent,CircleShape).padding(4.dp).size(15.dp), c.onAccent)
                                    Text(if (filter == 5) p.camera else p.type, Modifier.align(Alignment.TopEnd).padding(9.dp)
                                        .background(Color.Black.copy(.56f),Pill).padding(horizontal = 8.dp, vertical = 3.dp),
                                        fontSize = 10.sp, color = Color.White)
                                    if (chosen || p.rating > 0 || p.flag != 0) Row(Modifier.align(Alignment.BottomStart).padding(8.dp).background(Color.Black.copy(.55f),Pill)
                                        .padding(horizontal = 6.dp, vertical = 3.dp)) {
                                        repeat(p.rating) { Icon(Icons.Outlined.Star,null, Modifier.size(14.dp), Color(0xFFDDBD8B)) }
                                        if (p.flag != 0) Icon(if (p.flag > 0) Icons.Outlined.Flag else Icons.Outlined.Close,
                                            if (p.flag > 0) "留旗" else "弃旗", Modifier.size(15.dp), if (p.flag > 0) Color(0xFF6CD3A1) else Color(0xFFFF817A))
                                        if (chosen) Text(" 已选", fontSize = 11.sp, color = Color.White)
                                    }
                                }
                            }
                            if (index > 0 && row.size == 1) Spacer(Modifier.weight(1f))
                        }
                    }
                }
            }
            if (multi && selected.isNotEmpty()) Row(Modifier.align(Alignment.BottomCenter).padding(8.dp)
                .background(Color(0xFF191715),Pill).padding(9.dp), Arrangement.spacedBy(8.dp)) {
                listOf("留旗","加入导出").forEachIndexed { i, label ->
                    Capsule("$label · ${selected.size}") {
                        photos.filter { it.uri in selected }.forEach { update(if (i == 0) it.copy(flag = 1) else it.copy(queued = true)) }
                        selected = emptySet()
                        multi = false
                    }
                }
            }
        }
    }
}
