package com.pikafolio.mobile.theme

import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.interaction.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.*
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*

data class Palette(
    val bg: Color, val surface: Color, val subtle: Color, val elevated: Color,
    val stage: Color, val text: Color, val secondary: Color, val accent: Color,
    val onAccent: Color, val keep: Color, val reject: Color
)
private val paper = Palette(
    Color(0xFFF7F7F6), Color.White, Color(0xFFF0F0EE), Color(0xFFE5E5E3),
    Color(0xFFECEAE4), Color(0xFF191715), Color(0xFF524E48), Color(0xFF915108),
    Color.White, Color(0xFF087650), Color(0xFFC73933)
)
private val obsidian = Palette(
    Color(0xFF141516), Color(0xFF1D1E20), Color(0xFF26272A), Color(0xFF323336),
    Color(0xFF101112), Color(0xFFF3F1ED), Color(0xFFA6A29B), Color(0xFFDDBD8B),
    Color(0xFF141516), Color(0xFF6CD3A1), Color(0xFFFF817A)
)
val ReduceMotion = staticCompositionLocalOf { false }
val Pika = staticCompositionLocalOf { paper }
val Pill = RoundedCornerShape(999.dp)
val SheetShape = RoundedCornerShape(topStart = 30.dp, topEnd = 30.dp)

val PikaTypography = Typography(
    displaySmall = TextStyle(fontFamily = FontFamily.Serif, fontWeight = FontWeight.SemiBold, fontSize = 32.sp, lineHeight = 34.sp, letterSpacing = (-0.5).sp),
    headlineSmall = TextStyle(fontFamily = FontFamily.Serif, fontWeight = FontWeight.SemiBold, fontSize = 18.sp, lineHeight = 20.sp, letterSpacing = (-0.2).sp),
    titleLarge = TextStyle(fontFamily = FontFamily.SansSerif, fontWeight = FontWeight.SemiBold, fontSize = 17.sp, lineHeight = 22.sp),
    titleMedium = TextStyle(fontFamily = FontFamily.SansSerif, fontWeight = FontWeight.SemiBold, fontSize = 15.sp, lineHeight = 20.sp),
    bodyLarge = TextStyle(fontFamily = FontFamily.SansSerif, fontWeight = FontWeight.Normal, fontSize = 14.sp, lineHeight = 20.sp),
    bodyMedium = TextStyle(fontFamily = FontFamily.SansSerif, fontWeight = FontWeight.Normal, fontSize = 13.sp, lineHeight = 18.sp),
    bodySmall = TextStyle(fontFamily = FontFamily.SansSerif, fontWeight = FontWeight.Normal, fontSize = 12.sp, lineHeight = 16.sp),
    labelMedium = TextStyle(fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Medium, fontSize = 11.sp, lineHeight = 14.sp, fontFeatureSettings = "tnum")
)

@Composable
fun PikaTheme(dark: Boolean, content: @Composable () -> Unit) {
    val c = if (dark) obsidian else paper
    val scheme = (if (dark) darkColorScheme() else lightColorScheme()).copy(
        background = c.bg, surface = c.surface, onSurface = c.text, onBackground = c.text,
        primary = c.accent, onPrimary = c.onAccent, surfaceContainerLow = c.surface,
        onSurfaceVariant = c.secondary, surfaceVariant = c.subtle, outlineVariant = c.elevated
    )
    var reduced by remember { mutableStateOf(!android.animation.ValueAnimator.areAnimatorsEnabled()) }
    androidx.lifecycle.compose.LifecycleResumeEffect(Unit) {
        reduced = !android.animation.ValueAnimator.areAnimatorsEnabled()
        onPauseOrDispose {}
    }
    CompositionLocalProvider(Pika provides c, ReduceMotion provides reduced, LocalContentColor provides c.text) {
        MaterialTheme(colorScheme = scheme, typography = PikaTypography, content = content)
    }
}

@Composable
fun Capsule(
    text: String, modifier: Modifier = Modifier, selected: Boolean = false,
    primary: Boolean = false, onClick: () -> Unit
) {
    val c = Pika.current
    val interactions = remember { MutableInteractionSource() }
    val pressed by interactions.collectIsPressedAsState()
    val scale by animateFloatAsState(if (pressed && !ReduceMotion.current) .93f else 1f, if (ReduceMotion.current) snap() else spring(.74f), label = "按压")
    val feedback = LocalHapticFeedback.current
    val base = when { primary -> c.accent; selected -> c.accent.copy(alpha = .13f); else -> c.surface }
    val sheen = if (primary && !ReduceMotion.current) rememberInfiniteTransition(label="丝光").animateFloat(
        -1f, 5f, infiniteRepeatable(tween(5200, easing = LinearEasing)), label="高光"
    ) else null
    Box(modifier.heightIn(min = 32.dp).graphicsLayer { scaleX = scale; scaleY = scale }
        .shadow(if (pressed) 0.dp else 2.dp, Pill).background(Brush.verticalGradient(
            listOf(lerp(base, Color.White,.08f),base)), Pill)
        .border(1.dp, if (selected) c.accent.copy(alpha=.5f) else c.text.copy(alpha=.07f), Pill)
        .drawWithContent {
            drawContent()
            drawLine(Color.White.copy(.20f),Offset(size.height/2,1f),Offset(size.width-size.height/2,1f))
            sheen?.let {
                val x = size.width * it.value
                drawRect(Brush.linearGradient(listOf(Color.Transparent,Color.White.copy(.19f),Color.Transparent),
                    Offset(x,0f),Offset(x+size.width*.42f,size.height*.25f)))
            }
        }
        .clickable(interactions, null) {
            feedback.performHapticFeedback(HapticFeedbackType.TextHandleMove)
            onClick()
        }.padding(horizontal=11.dp, vertical=5.dp), contentAlignment = Alignment.Center) {
        Text(text, color = when { primary -> c.onAccent; selected -> c.accent; else -> c.text },
            fontSize = 12.sp, maxLines = 1)
    }
}
