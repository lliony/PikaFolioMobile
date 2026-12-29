package com.pikafolio.mobile.ui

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
import androidx.compose.ui.semantics.*
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.foundation.selection.selectable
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
import kotlinx.coroutines.flow.collectLatest

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.ViewModel
import androidx.compose.runtime.saveable.rememberSaveable

import uniffi.pika_core.CatalogHandle
import uniffi.pika_core.Album
import uniffi.pika_core.UsageFeature
import uniffi.pika_core.UsageHandle
import uniffi.pika_core.UsagePlatform
import uniffi.pika_core.UsageStatus

internal fun anonymousDeviceModel(
    manufacturer: String? = android.os.Build.MANUFACTURER,
    model: String? = android.os.Build.MODEL,
): String? {
    val mfg = manufacturer.orEmpty().trim()
    val mdl = model.orEmpty().trim()
    if (mdl.isEmpty()) return mfg.ifEmpty { null }
    if (mfg.isEmpty()) return mdl
    return if (mdl.startsWith(mfg, ignoreCase = true)) mdl else "$mfg $mdl"
}

internal fun anonymousOsVersion(release: String? = android.os.Build.VERSION.RELEASE): String? {
    val ver = release.orEmpty().trim()
    return if (ver.isEmpty()) null else "Android $ver"
}

class StudioState : ViewModel() {
    var deviceFocus by mutableStateOf<String?>(null)
    var deviceRevision by mutableIntStateOf(0)
    var multiSelect by mutableStateOf(false)
    var notice by mutableStateOf("")
    var catalog by mutableStateOf<CatalogHandle?>(null)
    var usage by mutableStateOf<UsageHandle?>(null)
    var usageStatus by mutableStateOf<UsageStatus?>(null)
    var usageEpoch by mutableIntStateOf(0)
    private val toneMarked = mutableSetOf<String>()
    var tags by mutableStateOf(emptyList<Album>())
    var tagIds by mutableStateOf(emptySet<Long>())
    var tagged by mutableStateOf(emptySet<String>())
    var keyword by mutableStateOf("")
    var sort by mutableStateOf(uniffi.pika_core.OrderBy.DATE)
    var descending by mutableStateOf(true)
    var presets by mutableStateOf(emptyList<uniffi.pika_core.SavedPreset>())

    fun refreshTags(db: CatalogHandle, ids: Set<Long> = tagIds) {
        tags = db.tags(null)
        tagIds = ids.intersect(tags.map { it.id }.toSet())
        tagged = if (tagIds.isEmpty()) emptySet() else db.search(uniffi.pika_core.SearchFilter(
            0u,null,null,"",null,"",tagIds.toList(),sort,descending)).map { it.id }.toSet()
    }
    var albums by mutableStateOf(emptyList<Album>())
    var album by mutableStateOf<Long?>(null)
    var members by mutableStateOf(emptySet<String>())
    var filter by mutableIntStateOf(0)
    var error by mutableStateOf("")
    var client by mutableStateOf<uniffi.pika_core.QuickClient?>(null)
    var online by mutableStateOf(false)
    var busy by mutableStateOf(false)
    var sheet by mutableStateOf(false)
    var delivery by mutableStateOf(uniffi.pika_core.Delivery.ORIGINAL)
    val sendQueue = mutableStateMapOf<String,Photo>()
    val failedDownloads = mutableStateMapOf<String,uniffi.pika_core.QuickFile>()
    val failedUploads = mutableStateMapOf<String,Photo>()
    var timeline by mutableStateOf(true)
    var columns by mutableIntStateOf(2)
    var fill by mutableStateOf(true)
    var hideRejected by mutableStateOf(false)
    var collapse by mutableStateOf(true)
    var camera by mutableStateOf("")
    var lens by mutableStateOf("")
    var kind by mutableStateOf("all")
    fun enqueue(items: List<Photo>) {
        items.forEach { sendQueue[it.uri] = it }
        sheet = true
    }
    override fun onCleared() {
        usage?.close()
        client?.close()
        catalog?.close()
    }

    private fun applyUsage(next: UsageStatus) {
        if (usageStatus?.basic != next.basic || usageStatus?.features != next.features) {
            usageEpoch++
            toneMarked.clear()
        }
        usageStatus = next
    }

    fun refreshUsage(): UsageStatus? {
        val handle = usage ?: return null
        return runCatching { handle.status() }.onSuccess(::applyUsage).getOrNull()
    }

    fun configureUsage(basic: Boolean, features: Boolean) {
        val handle = usage ?: return
        runCatching { handle.configure(basic, features) }
            .onSuccess(::applyUsage)
            .onFailure { error = "无法更新统计设置，请稍后重试" }
    }

    fun deleteUsage() {
        val handle = usage ?: return
        runCatching { handle.requestDelete() }
            .onSuccess(::applyUsage)
            .onFailure { error = "无法提交删除请求，请稍后重试" }
    }

    fun markUsageReady() {
        val handle = usage ?: return
        runCatching { handle.markReady() }.onSuccess(::applyUsage)
    }

    fun markUsageActive() {
        val handle = usage ?: return
        runCatching { handle.markActive() }.onSuccess(::applyUsage)
    }

    fun flushUsage() {
        runCatching { usage?.flush() }
    }

    fun markUsageFeature(feature: UsageFeature, category: String? = null) {
        val handle = usage ?: return
        if (usageStatus?.features != true) return
        runCatching { handle.markFeature(feature, category) }.onSuccess(::applyUsage)
    }

    fun markToneUsed(key: String) {
        if (usageStatus?.features != true) return
        val token = "$usageEpoch:$key"
        if (toneMarked.add(token)) markUsageFeature(UsageFeature.TONE)
    }

    fun resetToneUsageSession(key: String? = null) {
        if (key == null) toneMarked.clear()
        else toneMarked.remove("$usageEpoch:$key")
    }

    fun select(id: Long?) {
        val db = catalog ?: return
        members = id?.let { db.members(it) }.orEmpty()
        album = id
        db.savePreference("album", id?.toString().orEmpty())
    }
    fun change(block: (CatalogHandle) -> Unit) {
        try { catalog?.let(block) }
        catch (_: Exception) { error = "目录更新失败，请重试" }
    }
    val received = mutableStateMapOf<String,Photo>()
    val edits = mutableStateMapOf<String, Photo>()
    var draft by mutableStateOf(StudioDraft())

    fun saveDraft() = change { db ->
        val json = draft.encode(global.value,overrides)
        if (json != draft.lastSaved) {
            db.saveStudioDraft(json)
            draft.lastSaved = json
        }
    }

    fun resetDraft() = change { db ->
        db.savePreference("frames", org.json.JSONObject().put("global", Mat().encode()).put("items", org.json.JSONObject()).toString())
        db.clearStudioDraft()
        global.value = Mat()
        overrides.clear()
        val next = StudioDraft()
        next.device = draft.device
        next.queue = draft.queue
        next.lastSaved = next.encode(global.value,overrides)
        draft = next
    }

    val global = mutableStateOf(Mat())
    val overrides = mutableStateMapOf<String, Mat>()
}

@Composable
fun MainScreen(dark: Boolean, state: StudioState, toggleTheme: () -> Unit) {
    val context = LocalContext.current
    val repo = remember(context) { MediaStoreRepository(context) }
    var device by state.draft::device
    var refresh by remember { mutableIntStateOf(0) }
    var message by remember { mutableStateOf("") }
    var source by remember { mutableStateOf(emptyList<Photo>()) }
    val edits = state.edits
    var viewing by rememberSaveable { mutableStateOf<String?>(null) }
    var tab by rememberSaveable { mutableIntStateOf(0) }
    val global = state.global
    val overrides = state.overrides
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { refresh++ }
    val scope = rememberCoroutineScope()
    val multiPicker = rememberLauncherForActivityResult(ActivityResultContracts.PickMultipleVisualMedia(20)) { uris ->
        if (uris.isEmpty()) return@rememberLauncherForActivityResult
        scope.launch {
            val imported = withContext(Dispatchers.IO) {
                val dir = context.filesDir.resolve("received").apply { mkdirs() }
                uris.mapNotNull { uri ->
                    runCatching {
                        val mime = context.contentResolver.getType(uri).orEmpty()
                        val ext = when {
                            mime.contains("png", true) -> "png"
                            mime.contains("webp", true) -> "webp"
                            else -> "jpg"
                        }
                        val target = java.io.File(dir, "import-${System.currentTimeMillis()}-${java.util.UUID.randomUUID().toString().take(6)}.$ext")
                        checkNotNull(context.contentResolver.openInputStream(uri)).use { input ->
                            target.outputStream().use { input.copyTo(it) }
                        }
                        val base = receivedPhoto(target)
                        state.catalog?.importPhoto(context, base) ?: base
                    }.getOrNull()
                }
            }
            imported.forEach { state.received[it.uri] = it }
            if (imported.isNotEmpty()) state.notice = "已导入 ${imported.size} 张照片"
            else state.error = "未能导入所选照片，请重试"
        }
    }
    LaunchedEffect(state.notice) {
        if (state.notice.isNotEmpty()) {
            delay(2400)
            state.notice = ""
        }
    }
    LifecycleResumeEffect(Unit) {
        refresh++
        state.markUsageActive()
        onPauseOrDispose {
            state.saveDraft()
            state.flushUsage()
        }
    }
    LaunchedEffect(Unit) {
        withContext(Dispatchers.IO) {
            val cutoff = System.currentTimeMillis() - 24 * 60 * 60 * 1000L
            context.cacheDir.resolve("shared-exports").listFiles()?.filter { it.lastModified() < cutoff }
                ?.forEach { it.deleteRecursively() }
        }
    }
    LaunchedEffect(device, refresh) {
        if (state.catalog == null && CoreBridge.linked) {
            try {
                val db = withContext(Dispatchers.IO) { CatalogHandle(context.filesDir.resolve("pika.sqlite").path) }
                val json = db.loadStudioDraft()
                val restored = StudioDraft()
                val (base,items) = try {
                    if (json != null) restored.restore(org.json.JSONObject(json))
                    db.loadFrames(json)
                } catch (_: Exception) {
                    state.error = "上次草稿无法读取，请重置草稿"
                    db.loadFrames(null)
                }
                global.value = base
                overrides.putAll(items)
                val received = withContext(Dispatchers.IO) {
                    context.filesDir.resolve("received").listFiles().orEmpty()
                        .filter { it.isFile && !it.name.startsWith(".") && db.preference("removed:" + it.name) == null }.map { db.importPhoto(context,receivedPhoto(it)) }
                }
                state.received.putAll(received.associateBy { it.uri })
                if (state.error.isEmpty()) state.draft = restored
                state.catalog = db
                state.filter = db.preference("filter")?.toIntOrNull() ?: 0
                state.albums = db.collections()
                state.refreshTags(db)
                state.presets = db.listPresets()
                state.select(db.preference("album")?.toLongOrNull())
                if (state.usage == null) {
                    val tracker = withContext(Dispatchers.IO) {
                        runCatching {
                            UsageHandle(
                                context.filesDir.resolve("usage.json").path,
                                UsagePlatform.ANDROID,
                                anonymousDeviceModel(),
                                anonymousOsVersion(),
                            )
                        }.getOrNull()
                    }
                    state.usage = tracker
                    state.markUsageReady()
                }
            } catch (e: CancellationException) { throw e }
            catch (_: Exception) { state.error = "目录不可用，编辑暂存于内存" }
        }
        suspend fun restore(rows: List<Photo>): List<Photo> = withContext(Dispatchers.IO) {
            val db = state.catalog ?: return@withContext rows
            rows.map { ensureActive(); db.importPhoto(context,it) }
        }
        if (!state.draft.device) {
            source = try { restore(samples()) } catch (e: CancellationException) { throw e }
            catch (_: Exception) { state.error = "读取画册失败"; emptyList() }
            message = ""
        } else {
            if (repo.access() != Access.Full) source = emptyList()
            message = "正在载入相册…"
            try {
                source = restore(repo.photos())
                message = when (repo.access()) {
                    Access.Denied -> "请授权读取照片，或切回示例画册"
                    Access.Selected -> "仅显示已授权照片"
                    Access.Full -> ""
                }
            } catch (e: CancellationException) { throw e }
            catch (_: Exception) { source = emptyList(); message = "读取失败，请重新授权或重试" }
        }
    }
    val photos = (state.received.values.toList() + source).map { edits[it.uri] ?: it }
    val available = photos.filter { it.queued && it.kind != "video" }.associateBy { it.uri }.toMutableMap()
    val queue = state.draft.queue.mapNotNull { available.remove(it) } + available.values
    LaunchedEffect(state.catalog,source,queue) {
        if (source.isNotEmpty()) state.draft.queue = queue.map { it.uri }
    }
    LaunchedEffect(state.catalog,state.draft) {
        if (state.catalog == null) return@LaunchedEffect
        snapshotFlow { state.draft.encode(global.value,overrides) }.collectLatest {
            delay(300)
            state.saveDraft()
        }
    }
    val update: (Photo) -> Unit = { photo ->
        if (state.catalog == null) edits[photo.uri] = photo
        else state.change {
            it.saveEdits(photo.catalogId,photo.edits())
            edits[photo.uri] = photo
        }
    }
    if (state.error.isNotEmpty()) AlertDialog(onDismissRequest = { state.error = "" },
        text = { Text(state.error) }, confirmButton = { TextButton({state.error = ""}) { Text("关闭") } })
    if (state.sheet) QuickTransferSheet(state) { state.sheet = false }
    val current = photos.firstOrNull { it.uri == viewing }
    if (current != null) {
        ViewerScreen(
            current,
            photos,
            update,
            { viewing = it.uri },
            { viewing = null },
            onView = { state.markUsageFeature(UsageFeature.VIEW) },
            onRate = { state.markUsageFeature(UsageFeature.RATE) },
            onCrop = { state.markUsageFeature(UsageFeature.CROP) },
        )
        return
    }
    val c = Pika.current
    BackHandler(tab != 0 && state.deviceFocus == null) { tab = 0 }
    Box(Modifier.fillMaxSize().background(c.bg).safeDrawingPadding()) {
        val focus = state.deviceFocus
        val hideIsland = focus != null || (tab == 0 && state.multiSelect)
        val hidden = if (focus == null) Modifier else Modifier.clearAndSetSemantics {}.alpha(0f)
        Box(hidden.fillMaxSize().padding(bottom = if (hideIsland) 0.dp else 74.dp)) {
            when (tab) {
                3 -> SettingsScreen(state, dark, toggleTheme)
                2 -> ExportStudioScreen(state, queue, global, overrides, update, colorOnly = false) { tab = 0 }
                1 -> ExportStudioScreen(state, queue, global, overrides, update, colorOnly = true) { tab = 0 }
                else -> GalleryScreen(state, photos, device, message, {
                    viewing = null
                    device = !device
                    source = emptyList()
                    if (device && repo.access() == Access.Denied) launcher.launch(repo.permissions)
                }, { launcher.launch(repo.permissions) }, {
                    multiPicker.launch(androidx.activity.result.PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
                }, update) { viewing = it.uri }
            }
        }
        if (state.notice.isNotEmpty()) {
            Box(Modifier.align(Alignment.TopCenter).padding(top = 12.dp)
                .shadow(6.dp, Pill).background(c.text, Pill).padding(horizontal = 14.dp, vertical = 8.dp)) {
                Text(state.notice, color = c.bg, fontSize = 12.sp, maxLines = 1)
            }
        }
        if (focus != null) {
            Box(Modifier.fillMaxSize().pointerInput(Unit) {
                awaitPointerEventScope { while (true) awaitPointerEvent() }
            }) {
                DeviceLibraryScreen(state,focus)
            }
        } else if (!hideIsland) BoxWithConstraints(Modifier.align(Alignment.BottomCenter).padding(horizontal = 10.dp, vertical = 9.dp)
            .widthIn(max = 420.dp).shadow(10.dp, Pill).background(c.surface).padding(5.dp)) {
            val cell = maxWidth / 4
            val compact = cell < 94.dp
            val x by animateDpAsState(cell * tab, if (ReduceMotion.current) snap() else spring(.74f), label = "导航")
            Box(Modifier.offset(x = x).size(cell, 46.dp).background(c.accent.copy(.12f), Pill))
            Row {
                val icons = listOf(Icons.Outlined.PhotoLibrary, Icons.Outlined.Tune, Icons.Outlined.IosShare, Icons.Outlined.Settings)
                listOf("图库", "调色", "导出", "设置").forEachIndexed { index, label ->
                    val tint = if (tab == index) c.accent else c.secondary
                    Row(Modifier.size(cell, 46.dp).clip(Pill)
                        .selectable(tab == index,role = Role.Tab) { tab = index },
                        Arrangement.spacedBy(if (compact) 2.dp else 4.dp, Alignment.CenterHorizontally),
                        Alignment.CenterVertically) {
                        if (!compact || androidx.compose.ui.platform.LocalDensity.current.fontScale <= 1.15f)
                            Icon(icons[index],null,Modifier.size(if (compact) 15.dp else 18.dp),tint)
                        Text(label,color = tint,fontSize = if (compact) 12.sp else 13.sp,maxLines = 1)
                        if (index == 2 && queue.isNotEmpty()) Box(Modifier.background(c.accent,Pill).defaultMinSize(18.dp,18.dp)
                            .padding(horizontal = 3.dp).clearAndSetSemantics { contentDescription = "队列 ${queue.size} 张" },
                            contentAlignment = Alignment.Center) {
                            Text(if (queue.size > 99) "99+" else queue.size.toString(),color = c.onAccent,
                                style = PikaTypography.labelMedium,maxLines = 1)
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun Rail(content: @Composable RowScope.() -> Unit) {
    Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp, vertical = 6.dp),
        Arrangement.spacedBy(7.dp), Alignment.CenterVertically, content)
}
