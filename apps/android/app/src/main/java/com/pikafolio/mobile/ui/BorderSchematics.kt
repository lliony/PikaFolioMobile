package com.pikafolio.mobile.ui

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.GridView
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.*
import com.pikafolio.mobile.theme.Pika
import uniffi.pika_core.FrameKind

internal data class BorderCardMeta(
    val kind: FrameKind,
    val name: String,
    val subtitle: String,
    val group: String
)

internal val borderGroups = listOf("全部", "经典", "胶片", "创意", "设备")

internal val borderCatalog: List<BorderCardMeta> = listOf(
    BorderCardMeta(FrameKind.NONE, "无边框", "纯画面无留白", "经典"),
    BorderCardMeta(FrameKind.BRAND, "品牌画框", "底部徽标与参数", "经典"),
    BorderCardMeta(FrameKind.SOLID, "纯色画框", "四边画廊卡纸", "经典"),
    BorderCardMeta(FrameKind.POLAROID, "拍立得", "宽底留白手写感", "经典"),
    BorderCardMeta(FrameKind.FILM_SCAN, "胶片扫描", "底片轨齿孔边码", "胶片"),
    BorderCardMeta(FrameKind.FILM, "胶片", "经典黑边双排孔", "胶片"),
    BorderCardMeta(FrameKind.POSTER, "海报", "展览标题排版", "胶片"),
    BorderCardMeta(FrameKind.FLOATING, "悬浮模糊", "毛玻璃背景浮影", "经典"),
    BorderCardMeta(FrameKind.TRAVEL, "旅行", "票根打孔与邮戳", "创意"),
    BorderCardMeta(FrameKind.TORN, "撕拉相纸", "手撕锯齿纸边缘", "创意"),
    BorderCardMeta(FrameKind.POPOUT, "破框画框", "主体跃出上边界", "创意"),
    BorderCardMeta(FrameKind.FUJI_RECIPE, "富士配方", "胶片模拟参数卡", "胶片"),
    BorderCardMeta(FrameKind.JOURNEY, "旅途窗景", "车窗与舷窗取景", "创意"),
    BorderCardMeta(FrameKind.CAMERA_FLIP, "设备取景", "真实相机/手机机身", "设备"),
)

internal val featuredBorderKinds: List<FrameKind> = listOf(
    FrameKind.BRAND,
    FrameKind.POLAROID,
    FrameKind.FILM_SCAN,
    FrameKind.JOURNEY,
    FrameKind.CAMERA_FLIP,
    FrameKind.SOLID,
)

private fun DrawScope.sx(v: Float) = size.width * (v / 96f)
private fun DrawScope.sy(v: Float) = size.height * (v / 72f)
private fun DrawScope.rr(x: Float, y: Float, w: Float, h: Float, r: Float, color: Color, style: androidx.compose.ui.graphics.drawscope.DrawStyle = androidx.compose.ui.graphics.drawscope.Fill) {
    drawRoundRect(color, Offset(sx(x), sy(y)), Size(sx(w), sy(h)), CornerRadius(sx(r), sy(r)), style = style)
}

@Composable
internal fun BorderSchematicCanvas(kind: FrameKind, modifier: Modifier = Modifier) {
    val c = Pika.current
    val frameLight = Color(0xFFF3F2EE)
    val frameDark = Color(0xFF1A1B1E)
    val frameMid = Color(0xFF7D7E87)
    val photoTop = Color(0xFF536976)
    val photoBot = Color(0xFF2B323A)
    val accent = c.accent
    val borderStroke = Color(0xFF45464D)

    Canvas(modifier) {
        val photoBrush = Brush.verticalGradient(listOf(photoTop, Color(0xFFA97B60), photoBot))
        fun drawPhoto(x: Float, y: Float, w: Float, h: Float, r: Float = 1.5f) {
            drawRoundRect(photoBrush, Offset(sx(x), sy(y)), Size(sx(w), sy(h)), CornerRadius(sx(r), sy(r)))
        }
        when (kind) {
            FrameKind.NONE -> {
                rr(8f, 8f, 80f, 56f, 4f, frameMid.copy(.7f), Stroke(sx(1.3f), pathEffect = PathEffect.dashPathEffect(floatArrayOf(sx(3.5f), sx(3f)))))
                drawCircle(frameMid, sx(12f), Offset(sx(48f), sy(36f)), style = Stroke(sx(1.8f)))
                drawLine(frameMid, Offset(sx(39.5f), sy(44.5f)), Offset(sx(56.5f), sy(27.5f)), sx(1.8f), StrokeCap.Round)
            }
            FrameKind.BRAND -> {
                rr(7f, 7f, 82f, 58f, 3f, frameLight)
                rr(7f, 7f, 82f, 58f, 3f, borderStroke.copy(.22f), Stroke(sx(0.9f)))
                drawPhoto(12f, 11f, 72f, 38f, 1.5f)
                rr(14f, 54.5f, 22f, 2.8f, 1.2f, Color(0xFF26272C))
                rr(14f, 59.5f, 14f, 1.9f, 0.9f, Color(0xFF76777F))
                rr(62f, 56.2f, 11f, 2.1f, 1f, Color(0xFF76777F))
                drawCircle(accent, sx(3.2f), Offset(sx(79f), sy(57.2f)))
            }
            FrameKind.SOLID -> {
                rr(8f, 8f, 80f, 56f, 3f, frameLight)
                rr(8f, 8f, 80f, 56f, 3f, borderStroke.copy(.24f), Stroke(sx(0.9f)))
                drawPhoto(16f, 15f, 64f, 42f, 1.5f)
            }
            FrameKind.POLAROID -> {
                rr(14f, 5f, 68f, 62f, 3f, frameLight)
                rr(14f, 5f, 68f, 62f, 3f, borderStroke.copy(.24f), Stroke(sx(0.9f)))
                drawPhoto(19f, 10f, 58f, 38f, 1.2f)
                rr(34f, 56f, 28f, 2.4f, 1.2f, Color(0xFF97958E))
            }
            FrameKind.FILM_SCAN -> {
                rr(6f, 7f, 84f, 58f, 2.5f, frameDark)
                rr(6f, 7f, 84f, 58f, 2.5f, borderStroke, Stroke(sx(0.9f)))
                listOf(11f, 21f, 31f, 41f, 51f, 61f, 71f, 80f).forEach { x ->
                    rr(x, 10f, 4.6f, 3.2f, 0.8f, Color(0xFFDCDCE2))
                    rr(x, 58.8f, 4.6f, 3.2f, 0.8f, Color(0xFFDCDCE2))
                }
                drawPhoto(12f, 16.5f, 72f, 38f, 1.2f)
                rr(14f, 55.6f, 11f, 1.7f, 0.8f, accent)
                rr(73f, 55.6f, 9f, 1.7f, 0.8f, accent.copy(.85f))
            }
            FrameKind.FILM -> {
                rr(7f, 7f, 82f, 58f, 2.5f, frameDark)
                listOf(11f, 21f, 31f, 41f, 51f, 61f, 71f, 81f).forEach { x ->
                    rr(x, 9.5f, 4.2f, 4f, 2f, frameLight)
                    rr(x, 58.5f, 4.2f, 4f, 2f, frameLight)
                }
                drawPhoto(12f, 16.5f, 72f, 39f, 1.2f)
            }
            FrameKind.POSTER -> {
                rr(10f, 5f, 76f, 62f, 3f, frameLight)
                rr(10f, 5f, 76f, 62f, 3f, borderStroke.copy(.24f), Stroke(sx(0.9f)))
                drawPhoto(15f, 9.5f, 66f, 35.5f, 1.2f)
                rr(15f, 49.5f, 34f, 3.3f, 1.2f, Color(0xFF232429))
                rr(15f, 55.5f, 48f, 1.9f, 0.9f, Color(0xFF7B7C84))
                rr(15f, 59.5f, 22f, 1.9f, 0.9f, Color(0xFF9A9BA2))
                rr(70f, 50f, 11f, 2.6f, 1f, accent)
            }
            FrameKind.FLOATING -> {
                rr(7f, 7f, 82f, 58f, 6f, Color(0xFF5D6A74).copy(.62f))
                rr(16f, 13f, 64f, 41f, 5f, Color.Black.copy(.25f))
                drawPhoto(15f, 12f, 64f, 41f, 4.5f)
                rr(15f, 12f, 64f, 41f, 4.5f, Color.White.copy(.42f), Stroke(sx(1f)))
                rr(38f, 58.5f, 20f, 2.2f, 1.1f, Color.White.copy(.85f))
            }
            FrameKind.TRAVEL -> {
                rr(8f, 8f, 80f, 56f, 3.5f, Color(0xFFECE5D8))
                rr(8f, 8f, 80f, 56f, 3.5f, borderStroke.copy(.25f), Stroke(sx(0.9f)))
                drawPhoto(14f, 13f, 68f, 33f, 1.5f)
                drawCircle(c.surface, sx(3.6f), Offset(sx(8f), sy(49f)))
                drawCircle(c.surface, sx(3.6f), Offset(sx(88f), sy(49f)))
                drawLine(Color(0xFF938B7E), Offset(sx(14f), sy(50.5f)), Offset(sx(82f), sy(50.5f)), sx(1f), pathEffect = PathEffect.dashPathEffect(floatArrayOf(sx(2.5f), sx(2.2f))))
                rr(16f, 55f, 24f, 2.6f, 1f, Color(0xFF2B2A28))
                rr(68f, 55f, 12f, 2.6f, 1f, accent)
            }
            FrameKind.TORN -> {
                val outer = Path().apply {
                    moveTo(sx(10f), sy(8f)); lineTo(sx(86f), sy(8f)); lineTo(sx(86f), sy(56f))
                    val pts = listOf(81f to 60f, 75f to 55f, 69f to 61f, 63f to 56f, 57f to 61f, 51f to 56f, 45f to 62f, 39f to 56f, 33f to 61f, 27f to 56f, 21f to 61f, 15f to 56f, 10f to 60f)
                    pts.forEach { (x, y) -> lineTo(sx(x), sy(y)) }
                    close()
                }
                drawPath(outer, frameLight)
                drawPath(outer, borderStroke.copy(.25f), style = Stroke(sx(0.9f)))
                val inner = Path().apply {
                    moveTo(sx(15f), sy(13f)); lineTo(sx(81f), sy(13f)); lineTo(sx(81f), sy(49f))
                    val pts = listOf(75f to 52f, 69f to 48f, 63f to 53f, 57f to 48f, 51f to 52f, 45f to 48f, 39f to 53f, 33f to 48f, 27f to 52f, 21f to 48f, 15f to 51f)
                    pts.forEach { (x, y) -> lineTo(sx(x), sy(y)) }
                    close()
                }
                drawPath(inner, photoBrush)
            }
            FrameKind.POPOUT -> {
                rr(10f, 15f, 76f, 49f, 3f, frameLight)
                rr(10f, 15f, 76f, 49f, 3f, borderStroke.copy(.25f), Stroke(sx(0.9f)))
                drawPhoto(16f, 21f, 64f, 37f, 1.5f)
                val peak = Path().apply {
                    moveTo(sx(34f), sy(58f)); lineTo(sx(43f), sy(26f)); lineTo(sx(48f), sy(8f))
                    lineTo(sx(53f), sy(26f)); lineTo(sx(62f), sy(58f)); close()
                }
                drawPath(peak, Color(0xFFD8D6D0))
                drawPath(peak, Color(0xFF26272C), style = Stroke(sx(1.2f)))
                drawCircle(accent, sx(3.2f), Offset(sx(48f), sy(14f)))
            }
            FrameKind.FUJI_RECIPE -> {
                rr(8f, 7f, 80f, 58f, 3f, frameDark)
                rr(8f, 7f, 80f, 58f, 3f, borderStroke, Stroke(sx(0.9f)))
                drawPhoto(13f, 11f, 70f, 35.5f, 1.2f)
                rr(14f, 50.5f, 16f, 3.1f, 1f, accent)
                rr(34f, 51f, 14f, 2.2f, 1f, frameMid)
                rr(52f, 51f, 14f, 2.2f, 1f, frameMid)
                rr(70f, 51f, 12f, 2.2f, 1f, frameMid)
                rr(14f, 57.5f, 22f, 1.9f, 0.9f, Color(0xFFD2D4DC).copy(.65f))
                rr(40f, 57.5f, 18f, 1.9f, 0.9f, Color(0xFFD2D4DC).copy(.45f))
                rr(62f, 57.5f, 20f, 1.9f, 0.9f, Color(0xFFD2D4DC).copy(.45f))
            }
            FrameKind.JOURNEY -> {
                rr(9f, 12f, 78f, 44f, 10f, frameLight)
                rr(9f, 12f, 78f, 44f, 10f, borderStroke.copy(.25f), Stroke(sx(0.9f)))
                drawPhoto(14f, 17f, 68f, 34f, 6f)
                val hills = Path().apply {
                    moveTo(sx(18f), sy(50f)); lineTo(sx(35f), sy(31f)); lineTo(sx(46f), sy(41f))
                    lineTo(sx(56f), sy(33f)); lineTo(sx(76f), sy(50f)); close()
                }
                drawPath(hills, Color(0xFF282D34).copy(.72f))
                drawCircle(accent, sx(4.8f), Offset(sx(65f), sy(24f)))
                drawLine(frameLight, Offset(sx(7f), sy(63f)), Offset(sx(89f), sy(63f)), sx(2.8f), StrokeCap.Round)
            }
            FrameKind.CAMERA_FLIP -> {
                rr(10f, 18f, 76f, 46f, 5f, Color(0xFF2B2C32))
                rr(10f, 18f, 76f, 46f, 5f, Color(0xFF8A8C96), Stroke(sx(1.2f)))
                val prism = Path().apply {
                    moveTo(sx(26f), sy(18f)); lineTo(sx(31f), sy(11f)); lineTo(sx(51f), sy(11f)); lineTo(sx(56f), sy(18f)); close()
                }
                drawPath(prism, Color(0xFF3A3B43))
                drawPath(prism, Color(0xFF8A8C96), style = Stroke(sx(1.1f)))
                rr(66f, 13f, 11f, 5f, 1.6f, accent)
                drawPhoto(17f, 25f, 48f, 32f, 2f)
                rr(17f, 25f, 48f, 32f, 2f, Color(0xFFD0D2DA), Stroke(sx(1f)))
                drawCircle(Color(0xFFA2A4AE), sx(4.5f), Offset(sx(75f), sy(33f)), style = Stroke(sx(1.3f)))
                drawCircle(Color(0xFFA2A4AE), sx(2.2f), Offset(sx(75f), sy(48f)))
                drawCircle(Color(0xFFA2A4AE), sx(2.2f), Offset(sx(75f), sy(55f)))
            }
        }
    }
}

@Composable
internal fun BorderStyleCard(
    kind: FrameKind?,
    active: Boolean,
    detailed: Boolean = false,
    onClick: () -> Unit
) {
    val c = Pika.current
    val meta = kind?.let { k -> borderCatalog.firstOrNull { it.kind == k } }
    val shape = RoundedCornerShape(16.dp)
    val baseMod = if (detailed) Modifier.fillMaxWidth().height(112.dp) else Modifier.width(78.dp).height(88.dp)
    Column(
        baseMod
            .clip(shape)
            .background(if (active) c.accent.copy(.12f) else c.surface)
            .then(
                if (active) Modifier.border(1.4.dp, c.accent, shape)
                else if (kind != null) Modifier.border(1.dp, c.elevated.copy(.7f), shape)
                else Modifier.drawBehind {
                    drawRoundRect(
                        c.secondary.copy(.8f),
                        cornerRadius = CornerRadius(16.dp.toPx()),
                        style = Stroke(2.6f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(8f, 7f)))
                    )
                }
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 6.dp, vertical = 6.dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        if (kind == null) {
            Icon(Icons.Outlined.GridView, "全部 14 款边框", Modifier.size(32.dp), c.accent)
            Text("全部 14", Modifier.padding(top = 6.dp), color = c.accent, fontSize = 11.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
        } else {
            BorderSchematicCanvas(
                kind,
                if (detailed) Modifier.size(76.dp, 57.dp) else Modifier.size(58.dp, 44.dp)
            )
            Text(
                meta?.name ?: kind.name,
                Modifier.padding(top = 4.dp),
                color = if (active) c.accent else c.text,
                fontSize = if (detailed) 12.sp else 10.5.sp,
                fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            if (detailed && meta != null) {
                Text(
                    meta.subtitle,
                    color = c.secondary,
                    fontSize = 10.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }
    }
}
