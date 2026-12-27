package com.pikafolio.mobile

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.lifecycle.ViewModelProvider
import com.pikafolio.mobile.ui.StudioState
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import coil.Coil
import coil.ImageLoader
import coil.decode.SvgDecoder
import com.pikafolio.mobile.theme.PikaTheme
import com.pikafolio.mobile.ui.MainScreen

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        Coil.setImageLoader(ImageLoader.Builder(applicationContext).components { add(SvgDecoder.Factory()) }.build())
        val state = ViewModelProvider(this)[StudioState::class.java]
        setContent {
            val initial = isSystemInDarkTheme()
            var dark by rememberSaveable { mutableStateOf(initial) }
            PikaTheme(dark) { MainScreen(dark, state) { dark = !dark } }
        }
    }
}
