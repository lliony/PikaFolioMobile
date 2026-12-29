package com.pikafolio.mobile.ui

import android.graphics.BitmapFactory
import android.net.Uri
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import com.pikafolio.mobile.ffi.importPhoto
import com.pikafolio.mobile.media.Photo
import com.pikafolio.mobile.theme.*
import java.io.File
import java.time.LocalDate
import kotlinx.coroutines.*
import uniffi.pika_core.*
import com.pikafolio.mobile.ffi.CoreBridge

internal fun receivedPhoto(file: File): Photo {
    val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeFile(file.path, options)
    return Photo(Uri.fromFile(file).toString(),file.name,LocalDate.now(),type = file.extension.uppercase(), takenAt = file.lastModified(),
        width = options.outWidth.coerceAtLeast(1),height = options.outHeight.coerceAtLeast(1))
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun QuickTransferSheet(state: StudioState, dismiss: () -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var address by remember { mutableStateOf("") }
    var pin by remember { mutableStateOf("") }
    var tab by remember { mutableIntStateOf(if (state.client == null) 0 else if (state.sendQueue.isEmpty()) 1 else 2) }
    var canSend by remember { mutableStateOf(false) }
    var message by remember { mutableStateOf("") }
    var items by remember { mutableStateOf(emptyList<QuickFile>()) }
    var selected by remember { mutableStateOf(emptySet<String>()) }
    var history by remember { mutableStateOf(emptyList<QuickHistory>()) }
    val session = state.client

    fun run(action: suspend (CatalogHandle) -> Unit) {
        if (state.busy) return
        val db = state.catalog ?: kotlin.run { message = "图库暂不可用"; return }
        state.busy = true
        scope.launch {
            try { action(db) }
            catch (e: CancellationException) { throw e }
            catch (_: Exception) {
                state.online = false
                canSend = false
                message = "操作失败，请检查局域网、PIN 和桌面授权"
            } finally {
                state.busy = false
                history = runCatching { db.listQuickHistory() }.getOrDefault(emptyList())
            }
        }
    }
    fun refresh() {
        if (session == null) return
        run {
            val status = withContext(Dispatchers.IO) { session.status() }
            state.online = status.approved
            canSend = status.approved && status.upload
            items = if (status.approved && status.download) withContext(Dispatchers.IO) { session.files() } else emptyList()
            selected = selected.intersect(items.map { it.id }.toSet())
            message = if (status.approved) "已授权 · 可接收 ${items.size} 张" else "等待桌面确认"
        }
    }
    LaunchedEffect(Unit) {
        state.change { history = it.listQuickHistory() }
        refresh()
    }
    LaunchedEffect(tab) {
        while (tab == 1) { delay(6000); refresh() }
    }
    fun receive(files: List<QuickFile>) {
        if (session == null) return
        run { db ->
            var failed = 0
            files.forEachIndexed { i,item ->
                message = "正在接收 ${i+1} / ${files.size}"
                try {
                    val photo = withContext(Dispatchers.IO) {
                        val file = File(session.receive(item,context.filesDir.resolve("received").path,db))
                        db.importPhoto(context,receivedPhoto(file).copy(name = item.name))
                    }
                    state.received[photo.uri] = photo
                    state.failedDownloads.remove(item.id)
                    selected = selected - item.id
                    items = items - item
                } catch (e: CancellationException) { throw e }
                catch (_: Exception) { state.failedDownloads[item.id] = item; failed++ }
            }
            state.albums = db.collections()
            state.select(null)
            state.filter = 0
            state.refreshTags(db, emptySet())
            state.keyword = ""; state.camera = ""; state.lens = ""; state.kind = "all"
            if (files.size - failed > 0) state.markUsageFeature(UsageFeature.TRANSFER)
            message = "已入收件箱 ${files.size-failed} 张 · 失败 $failed 张"
            if (failed > 0) tab = 3
        }
    }
    fun send(photos: List<Photo>) {
        if (session == null || !canSend) return
        val delivery = state.delivery
        run { db ->
            var failed = 0
            photos.forEachIndexed { i,p ->
                message = "正在发送 ${i+1} / ${photos.size}"
                val mat = state.overrides[p.uri] ?: state.global.value
                if (CoreBridge.send(context,session,db,state.edits[p.uri] ?: p,mat,delivery)) {
                    state.sendQueue.remove(p.uri)
                    state.failedUploads.remove(p.uri)
                } else { failed++; state.failedUploads[p.uri] = p }
            }
            if (photos.size - failed > 0) state.markUsageFeature(UsageFeature.TRANSFER)
            message = "已发送 ${photos.size-failed} 项 · 失败 $failed 项"
            if (failed > 0) tab = 3
        }
    }
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true,
        confirmValueChange = { it != SheetValue.Hidden || !state.busy })
    ModalBottomSheet(onDismissRequest = { if (!state.busy) dismiss() },sheetState = sheetState,
        shape = SheetShape,containerColor = Pika.current.surface) {
        Column(Modifier.fillMaxWidth().padding(16.dp),Arrangement.spacedBy(12.dp)) {
            Text("局域网快传",style = MaterialTheme.typography.titleLarge)
            Rail {
                listOf("连接","接收","发送 · ${state.sendQueue.size}","历史").forEachIndexed { index,title ->
                    Capsule(title,selected = tab == index) { tab = index }
                }
            }
            Text("局域网明文传输，仅在可信网络使用",style = MaterialTheme.typography.bodySmall)
            if (message.isNotEmpty()) Text(message)
            if (state.busy) LinearProgressIndicator()
            else Column(Modifier.verticalScroll(rememberScrollState()),Arrangement.spacedBy(10.dp)) {
                when (tab) {
                    0 -> if (session == null) {
                        NearbyDesktops { address = it; pin = "" }
                        OutlinedTextField(address,{ address = it },label = { Text("桌面地址或二维码链接") },singleLine = true)
                        OutlinedTextField(pin,{ pin = it },label = { Text("PIN · 二维码链接可留空") },
                            singleLine = true,visualTransformation = PasswordVisualTransformation())
                        Capsule("请求配对",primary = true) { run {
                            state.client = withContext(Dispatchers.IO) { QuickClient(address,pin,null) }
                            address = ""; pin = ""
                            message = "请在桌面核对确认码并授权"
                        } }
                    } else {
                        Text(session.peer() + " · 确认码  " + session.pairingCode())
                        Capsule("刷新授权与列表",primary = true) { refresh() }
                        Capsule("断开连接") {
                            session.close(); state.client = null; state.online = false
                            items = emptyList(); canSend = false; selected = emptySet()
                            state.failedUploads.clear(); state.failedDownloads.clear(); message = ""
                        }
                    }
                    1 -> {
                        if (session == null) Capsule("前往连接") { tab = 0 }
                        else Capsule("刷新列表") { refresh() }
                        if (items.isEmpty()) Text("暂时没有可接收的照片")
                        else {
                            Capsule(if (selected.size == items.size) "取消全选" else "全选") {
                                selected = if (selected.size == items.size) emptySet() else items.map { it.id }.toSet()
                            }
                            Button({ receive(items.filter { it.id in selected }) },enabled = selected.isNotEmpty()) {
                                Text("接收 ${selected.size} 张至快传收件箱")
                            }
                            items.forEach { file ->
                                val checked = file.id in selected
                                Capsule(file.name,selected = checked) {
                                    selected = if (checked) selected - file.id else selected + file.id
                                }
                            }
                        }
                    }
                    2 -> {
                        Rail {
                            listOf("原片","当前成片","2048 预览").forEachIndexed { i,title ->
                                Capsule(title,selected = state.delivery.ordinal == i) { state.delivery = Delivery.entries[i] }
                            }
                        }
                        if (!canSend) Capsule("前往连接与授权") { tab = 0 }
                        Capsule("返回图库追加选片",onClick = dismiss)
                        Button({ send(state.sendQueue.values.toList()) },enabled = canSend && state.sendQueue.isNotEmpty()) {
                            Text("发送 ${state.sendQueue.size} 项")
                        }
                        state.sendQueue.values.forEach { p ->
                            Row {
                                Text(p.name,Modifier.weight(1f),maxLines = 1)
                                TextButton({ state.sendQueue.remove(p.uri); state.failedUploads.remove(p.uri) }) { Text("移除") }
                            }
                        }
                    }
                    3 -> {
                        Text("最近 30 条")
                        if (state.failedDownloads.isNotEmpty()) Capsule("重试失败接收") { receive(state.failedDownloads.values.toList()) }
                        if (state.failedUploads.isNotEmpty() && canSend) Capsule("重试失败发送") { send(state.failedUploads.values.toList()) }
                        if (history.isEmpty()) Text("暂无传输记录")
                        else TextButton({ run { it.clearQuickHistory() } }) { Text("清空历史") }
                        history.forEach { row ->
                            Text((if (row.direction == "send") "↑ " else "↓ ") + row.filename,maxLines = 1)
                            val status = when (row.status) { "success" -> "成功"; "failed" -> "失败"; else -> "已取消" }
                            Text("${row.peer} · ${row.bytes} B · $status",style = MaterialTheme.typography.bodySmall)
                            row.error?.let { Text(it,color = Pika.current.reject) }
                            HorizontalDivider()
                        }
                    }
                }
            }
        }
    }
}
