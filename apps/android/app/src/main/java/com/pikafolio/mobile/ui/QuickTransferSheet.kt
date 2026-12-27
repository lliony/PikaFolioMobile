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
import uniffi.pika_core.QuickClient
import uniffi.pika_core.QuickFile

internal fun receivedPhoto(file: File): Photo {
    val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeFile(file.path, options)
    return Photo(Uri.fromFile(file).toString(),file.name,LocalDate.now(),type = file.extension.uppercase(),
        width = options.outWidth.coerceAtLeast(1),height = options.outHeight.coerceAtLeast(1))
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun QuickTransferSheet(state: StudioState, selected: List<Photo>, dismiss: () -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var address by remember { mutableStateOf("") }
    var pin by remember { mutableStateOf("") }
    var client by remember { mutableStateOf<QuickClient?>(null) }
    var canSend by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var message by remember { mutableStateOf("请在可信局域网使用，传输未经加密。") }
    var items by remember { mutableStateOf(emptyList<QuickFile>()) }
    DisposableEffect(client) {
        val session = client
        onDispose { session?.close() }
    }
    fun run(action: suspend () -> Unit) {
        if (busy) return
        busy = true
        scope.launch {
            try { action() }
            catch (e: CancellationException) { throw e }
            catch (_: Exception) { message = "操作失败，请检查局域网、PIN 和桌面授权" }
            finally { busy = false }
        }
    }
    ModalBottomSheet(onDismissRequest = { if (!busy) dismiss() },shape = SheetShape,containerColor = Pika.current.surface) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(18.dp),Arrangement.spacedBy(12.dp)) {
            Text("局域网快传",style = MaterialTheme.typography.titleLarge)
            Text(message)
            val session = client
            if (busy) CircularProgressIndicator()
            else if (session == null) {
                OutlinedTextField(address,{ address = it },label = { Text("桌面地址或二维码链接") },singleLine = true)
                OutlinedTextField(pin,{ pin = it },label = { Text("PIN · 二维码链接可留空") },
                    singleLine = true,visualTransformation = PasswordVisualTransformation())
                Capsule("请求配对",primary = true) { run {
                    client = withContext(Dispatchers.IO) { QuickClient(address,pin,null) }
                    address = ""; pin = ""
                    message = "请在桌面核对确认码并授权"
                } }
            } else {
                Text("确认码  " + session.pairingCode())
                Rail {
                    Capsule("刷新授权与列表") { run {
                        val status = withContext(Dispatchers.IO) { session.status() }
                        canSend = status.approved && status.upload
                        items = if (status.approved && status.download) withContext(Dispatchers.IO) { session.files() } else emptyList()
                        message = if (status.approved) "可接收 ${items.size} 张" else "等待桌面确认"
                    } }
                    Capsule("返回") { client = null; items = emptyList(); canSend = false }
                }
                if (canSend && selected.isNotEmpty()) Capsule("发送所选 ${selected.size} 张原文件") { run {
                    withContext(Dispatchers.IO) {
                        for (photo in selected) {
                            val tmp = File.createTempFile("send-", ".tmp",context.cacheDir)
                            try {
                                val asset = photo.uri.startsWith("file:///android_asset/")
                                val input = if (asset) context.assets.open(photo.uri.substringAfter("android_asset/"))
                                    else checkNotNull(context.contentResolver.openInputStream(Uri.parse(photo.uri)))
                                input.use { stream -> tmp.outputStream().use { stream.copyTo(it) } }
                                session.sendPhoto(tmp.path,if (asset) photo.uri.substringAfterLast('/') else photo.name)
                            } finally { tmp.delete() }
                        }
                    }
                    message = "已发送 ${selected.size} 张"
                } }
                items.forEach { item ->
                    Capsule("接收 · ${item.name}") { run {
                        val photo = withContext(Dispatchers.IO) {
                            val db = checkNotNull(state.catalog)
                            val file = File(session.receive(item,context.filesDir.resolve("received").path,db))
                            db.importPhoto(receivedPhoto(file).copy(name = item.name))
                        }
                        state.received[photo.uri] = photo
                        state.select(null)
                        state.filter = 0
                        items = items - item
                        message = "已加入图库 · ${item.name}"
                    } }
                }
            }
        }
    }
}
