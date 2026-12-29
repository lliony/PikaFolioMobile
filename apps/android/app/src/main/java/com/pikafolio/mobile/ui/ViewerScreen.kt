package com.pikafolio.mobile.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.ui.viewinterop.AndroidView
import android.net.Uri
import android.widget.VideoView
import android.widget.MediaController
import java.io.File
import uniffi.pika_core.inspectMotionPhoto
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.foundation.shape.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.RotateRight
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

import android.graphics.Bitmap
import androidx.compose.foundation.gestures.*
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import kotlin.math.max

@Composable
fun rememberPhoto(photo: Photo): State<Result<Bitmap>?> {
    val context = LocalContext.current
    return key(photo.uri, photo.rotation, photo.crop) {
        produceState<Result<Bitmap>?>(null) {
            value = try { Result.success(CoreBridge.bitmap(context, photo, 0)) }
            catch (e: CancellationException) { throw e }
            catch (e: Exception) { Result.failure(e) }
        }
    }
}

@Composable
fun ViewerScreen(
    p: Photo,
    photos: List<Photo>,
    update: (Photo) -> Unit,
    select: (Photo) -> Unit,
    close: () -> Unit,
    onView: () -> Unit = {},
    onRate: () -> Unit = {},
    onCrop: () -> Unit = {},
) {
    BackHandler(onBack = close)
    val c = Pika.current
    var immersive by remember { mutableStateOf(false) }
    var playing by remember(p.uri) { mutableStateOf(p.kind == "video") }
    var compare by remember { mutableStateOf(false) }
    var info by remember { mutableStateOf(true) }
    var cropping by remember { mutableStateOf(false) }
    var recordedView by remember { mutableStateOf(false) }
    if (cropping) CropSheet(p, update, onCropChanged = onCrop) { cropping = false }
    val result = if (p.kind != "video") rememberPhoto(p).value else null
    val bitmap = result?.getOrNull()
    LaunchedEffect(bitmap) {
        if (bitmap != null && !recordedView) {
            recordedView = true
            onView()
        }
    }
    val current = photos.indexOf(p)
    val strip = rememberLazyListState()
    LaunchedEffect(current) { strip.scrollToItem(current.coerceAtLeast(0)) }
    Column(Modifier.fillMaxSize().background(c.bg).safeDrawingPadding()) {
        AnimatedVisibility(!immersive) {
        Row(Modifier.fillMaxWidth().padding(10.dp), verticalAlignment = Alignment.CenterVertically) {
            Capsule("返回", onClick = close)
            Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                Text(p.name, color = c.text, fontSize = 13.sp, maxLines = 1)
                Text("${current+1} / ${photos.size}", color = c.secondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
            }
            if (p.kind != "video") Capsule(if (p.queued) "✓ 待导出" else "加入导出", selected = p.queued) { update(p.copy(queued = !p.queued)) }
        }
        }
        if (playing) Box(Modifier.weight(1f).fillMaxWidth(),contentAlignment = Alignment.Center) {
            key(p.uri) { MoviePlayer(p) }
        } else key(p.uri, p.crop, p.rotation, bitmap) {
            var scale by remember { mutableFloatStateOf(1f) }
            var pan by remember { mutableStateOf(Offset.Zero) }
            var original by remember { mutableStateOf(false) }
            var held by remember { mutableStateOf(false) }
            var focus by remember { mutableFloatStateOf(1f) }
            var viewport by remember { mutableStateOf(IntSize.Zero) }
            var touching by remember { mutableStateOf(false) }
            val reduced = ReduceMotion.current
            fun bounded(point: Offset): Offset {
                if (bitmap == null) return Offset.Zero
                val x = max(0f,(bitmap.width * scale / focus - viewport.width)/2f)
                val y = max(0f,(bitmap.height * scale / focus - viewport.height)/2f)
                return Offset(point.x.coerceIn(-x,x),point.y.coerceIn(-y,y))
            }
            val offset by androidx.compose.animation.core.animateOffsetAsState(pan,
                if (touching || reduced) snap() else spring(.85f), label = "查焦回弹")
            Box(Modifier.weight(1f).fillMaxWidth().clipToBounds()
                .onSizeChanged { s ->
                    viewport = s
                    if (bitmap != null && s.width > 0 && s.height > 0) {
                        focus = max(bitmap.width/s.width.toFloat(), bitmap.height/s.height.toFloat())
                        pan = bounded(pan)
                    }
                }
                .pointerInput(bitmap) {
                    detectTapGestures(onDoubleTap = {
                        scale = if (scale != 1f) 1f else focus
                        pan = bounded((Offset(size.width/2f,size.height/2f)-it)*(scale-1f))
                    }, onTap = { if (!held) immersive = !immersive }, onPress = {
                        held = false
                        try {
                            if (scale == 1f && withTimeoutOrNull(220L) { tryAwaitRelease() } == null) {
                                held = true
                                original = true
                                tryAwaitRelease()
                            }
                        } finally { original = false }
                    })
                }.pointerInput(bitmap,reduced) {
                    awaitEachGesture {
                        awaitFirstDown(requireUnconsumed = false)
                        var travel = Offset.Zero
                        do {
                            val event = awaitPointerEvent()
                            val delta = event.calculatePan()
                            val zoom = event.calculateZoom()
                            travel += delta
                            if (touching || zoom != 1f || travel.getDistance() > viewConfiguration.touchSlop) {
                                touching = true
                                original = false
                                val old = scale
                                scale = (old*zoom).coerceIn(minOf(1f,focus),max(8f,focus))
                                val center = event.calculateCentroid(useCurrent = false)
                                if (center != Offset.Unspecified) {
                                    val anchor = center - Offset(size.width/2f,size.height/2f)
                                    val proposed = anchor + (pan-anchor)*(scale/old) + delta
                                    val limit = bounded(proposed)
                                    pan = if (reduced) limit else limit + (proposed-limit)*.25f
                                }
                                event.changes.forEach { it.consume() }
                            }
                        } while (event.changes.any { it.pressed })
                        touching = false
                        pan = bounded(pan)
                    }
                }, contentAlignment = Alignment.Center) {
                if (bitmap == null) Text(if (result == null) "载入中…" else "照片不可用，请检查授权", color = c.secondary)
                else {
                    Box(Modifier.fillMaxSize().graphicsLayer {
                        scaleX = scale; scaleY = scale; translationX = offset.x; translationY = offset.y
                    }, contentAlignment = Alignment.Center) {
                        Image(bitmap.asImageBitmap(), p.name, Modifier.fillMaxSize())
                        if (compare || original) AsyncImage(p.uri, "原图", Modifier.fillMaxSize().then(if (original) Modifier.background(c.stage) else Modifier).drawWithContent {
                            clipRect(right = if (original) size.width else size.width/2) { this@drawWithContent.drawContent() }
                        })
                    }
                    if (compare && !original) Box(Modifier.width(1.dp).fillMaxHeight().background(Color.White))
                    if (p.crop != fullCrop() && !immersive && !original && scale == 1f) Canvas(Modifier.aspectRatio(bitmap.width.toFloat()/bitmap.height).fillMaxSize()) {
                        for (n in 1..2) {
                            val v = size.width*n/3
                            drawLine(Color.White.copy(.7f), Offset(v,0f), Offset(v,size.height))
                            drawLine(Color.White.copy(.7f), Offset(0f,size.height*n/3), Offset(size.width,size.height*n/3))
                        }
                    }
                }
            }
        }
        AnimatedVisibility(!immersive) {
        Column {
        if (p.video != null || p.embedded) Capsule(if (playing) "返回照片" else "LIVE 播放",Modifier.align(Alignment.CenterHorizontally)) { playing = !playing }
        if (info && bitmap != null) Row(Modifier.padding(10.dp).fillMaxWidth().background(c.surface,RoundedCornerShape(18.dp))
            .padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
            if (p.logo.isNotEmpty()) AsyncImage(p.logo, p.camera, Modifier.padding(end = 8.dp).size(36.dp))
            Column(Modifier.weight(1f)) {
                Text(p.camera.ifEmpty { p.day.toString() },color = c.text,fontSize = 13.sp)
                Text(p.exif.ifEmpty { p.type },color = c.secondary,fontFamily = FontFamily.Monospace,fontSize = 10.sp)
            }
            Histogram(bitmap)
        }
        if (p.kind != "video") Row(
            Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 14.dp, vertical = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Row(
                Modifier.height(34.dp).background(c.surface, Pill).border(1.dp, c.elevated, Pill).padding(horizontal = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(2.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                (1..5).forEach { rating ->
                    Icon(if (rating <= p.rating) Icons.Outlined.Star else Icons.Outlined.StarBorder, "$rating 星",
                        Modifier.clip(CircleShape).clickable {
                            update(p.copy(rating = if (rating == p.rating) 0 else rating))
                            onRate()
                        }.padding(3.dp).size(16.dp), c.accent)
                }
            }
            val icons = listOf(Icons.Outlined.Flag, Icons.Outlined.Close, Icons.AutoMirrored.Outlined.RotateRight,
                Icons.Outlined.Crop, Icons.Outlined.Compare, Icons.Outlined.Info)
            val labels = listOf("留旗","弃旗","旋转","居中裁切","照片对比","拍摄信息")
            icons.forEachIndexed { i, icon ->
                val active = listOf(p.flag==1,p.flag == -1,p.rotation!=0,p.crop != fullCrop(),compare,info)[i]
                val tint = when (i) { 0 -> c.keep; 1 -> c.reject; else -> c.accent }
                Box(
                    Modifier.size(34.dp).clip(CircleShape).background(c.surface)
                        .border(1.dp, if (active) tint else c.elevated, CircleShape)
                        .clickable {
                            when (i) {
                                0,1 -> {
                                    update(p.copy(flag = if (active) 0 else if (i == 0) 1 else -1))
                                    onRate()
                                }
                                2 -> update(p.rotated())
                                3 -> cropping = true
                                4 -> compare = !compare
                                else -> info = !info
                            }
                        },
                    contentAlignment = Alignment.Center
                ) {
                    Icon(icon, labels[i], Modifier.size(16.dp), if (active) tint else c.text)
                }
            }
        }
        LazyRow(state = strip, contentPadding = PaddingValues(10.dp), horizontalArrangement = Arrangement.spacedBy(5.dp)) {
            items(photos, key = { it.uri }) { photo ->
                MediaThumbnail(photo, Modifier.size(58.dp).clip(RoundedCornerShape(10.dp))
                    .border(2.dp,if (p == photo) c.accent else Color.Transparent,RoundedCornerShape(10.dp))
                    .clickable { select(photo) }, true)
            }
        }
    }
    }
    }
}

@Composable
private fun Histogram(bitmap: Bitmap) {
    val bins = remember(bitmap) {
        val counts = Array(3) { IntArray(64) }
        for (y in 0 until bitmap.height step max(1,bitmap.height/80))
            for (x in 0 until bitmap.width step max(1,bitmap.width/100)) {
                val rgb = bitmap.getPixel(x,y)
                for (k in 0..2) counts[k][(rgb shr (18-k*8)) and 63]++
            }
        counts
    }
    Canvas(Modifier.size(74.dp,34.dp)) {
        val peak = bins.maxOf { it.max() }.toFloat()
        listOf(Color.Red, Color.Green, Color.Cyan).forEachIndexed { k, color ->
            bins[k].forEachIndexed { j, n ->
                val x = size.width*j/64
                drawLine(color.copy(.55f), Offset(x,size.height), Offset(x,size.height*(1-n/peak)), size.width/64)
            }
        }
    }
}

@Composable
private fun MoviePlayer(photo: Photo) {
    val context = LocalContext.current
    var uri by remember { mutableStateOf<Uri?>(null) }
    var failed by remember { mutableStateOf(false) }
    var view by remember { mutableStateOf<VideoView?>(null) }
    LaunchedEffect(photo.uri) {
        var clip: File? = null
        try {
            uri = if (photo.video != null || !photo.embedded) Uri.parse(photo.video ?: photo.uri) else withContext(Dispatchers.IO) {
                val source = File.createTempFile("motion-", ".jpg",context.cacheDir)
                try {
                    checkNotNull(context.contentResolver.openInputStream(Uri.parse(photo.uri))).use { input ->
                        source.outputStream().use { input.copyTo(it) }
                    }
                    val size = inspectMotionPhoto(source.path).videoLength.toLong()
                    val file = File.createTempFile("clip-", ".mp4",context.cacheDir)
                    clip = file
                    source.inputStream().use { input ->
                        input.channel.position(source.length()-size)
                        file.outputStream().use { input.copyTo(it) }
                    }
                    Uri.fromFile(file)
                } finally { source.delete() }
            }
            awaitCancellation()
        } catch (e: CancellationException) { throw e }
        catch (_: Exception) { failed = true }
        finally { clip?.delete() }
    }
    DisposableEffect(Unit) { onDispose { view?.stopPlayback() } }
    val source = uri
    if (failed) Text("视频不可用，请检查相册权限",color = Color.White)
    else if (source == null) CircularProgressIndicator()
    else AndroidView(factory = { ctx ->
        VideoView(ctx).apply {
            view = this
            setMediaController(MediaController(ctx))
            setOnErrorListener { _,_,_ -> failed = true; true }
            setVideoURI(source)
            start()
        }
    },modifier = Modifier.fillMaxSize())
}
