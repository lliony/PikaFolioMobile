package com.pikafolio.mobile.ui

import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.os.Handler
import android.os.Looper
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import com.pikafolio.mobile.theme.Capsule
import java.net.Inet4Address

@Composable
internal fun NearbyDesktops(select: (String) -> Unit) {
    val context = LocalContext.current
    var scan by remember { mutableIntStateOf(0) }
    val hosts = remember(scan) { mutableStateMapOf<String,String>() }
    var failed by remember(scan) { mutableStateOf(false) }
    DisposableEffect(scan) {
        val manager = context.getSystemService(NsdManager::class.java)
        if (manager == null) {
            failed = true
            return@DisposableEffect onDispose {}
        }
        val listener = DesktopDiscovery(manager,hosts) { failed = true }
        runCatching { manager.discoverServices("_pikafoliosync._tcp.", NsdManager.PROTOCOL_DNS_SD,listener) }
            .onFailure { failed = true }
        onDispose { listener.stop() }
    }
    Row(Modifier.fillMaxWidth(),verticalAlignment = Alignment.CenterVertically) {
        Text("附近桌面端",Modifier.weight(1f),style = MaterialTheme.typography.titleSmall)
        Capsule("重新扫描") { scan++ }
    }
    if (hosts.isEmpty()) Text(if (failed) "扫描不可用，请检查网络或手动输入" else "正在查找同一局域网的桌面端…",
        style = MaterialTheme.typography.bodySmall)
    hosts.toSortedMap().forEach { (name,address) ->
        Capsule("$name · $address") { select(address) }
    }
}

// 兼容 API 29，串行解析以避免旧系统拒绝并发请求。
@Suppress("DEPRECATION")
private class DesktopDiscovery(
    private val manager: NsdManager,
    private val hosts: MutableMap<String,String>,
    private val failed: () -> Unit
) : NsdManager.DiscoveryListener {
    private val main = Handler(Looper.getMainLooper())
    private val pending = linkedMapOf<String,NsdServiceInfo>()
    private var resolving = false
    private var stopped = false

    private fun dispatch(block: () -> Unit) {
        main.post { if (!stopped) block() }
    }

    override fun onServiceFound(info: NsdServiceInfo) = dispatch {
        pending[info.serviceName] = info
        next()
    }

    private fun next() {
        if (resolving || stopped) return
        val info = pending.values.firstOrNull() ?: return
        resolving = true
        fun finish(address: String?) = dispatch {
            if (pending[info.serviceName] === info) {
                pending.remove(info.serviceName)
                if (address == null) failed() else hosts[info.serviceName] = address
            }
            resolving = false
            next()
        }
        runCatching {
            manager.resolveService(info,object : NsdManager.ResolveListener {
                override fun onResolveFailed(service: NsdServiceInfo, code: Int) = finish(null)
                override fun onServiceResolved(service: NsdServiceInfo) {
                    val ip = service.host
                    finish(if (ip is Inet4Address && (ip.isSiteLocalAddress || ip.isLinkLocalAddress)
                        && service.port in 1..65535) "${ip.hostAddress}:${service.port}" else null)
                }
            })
        }.onFailure { finish(null) }
    }

    override fun onServiceLost(info: NsdServiceInfo) = dispatch {
        pending.remove(info.serviceName)
        hosts.remove(info.serviceName)
    }
    override fun onStartDiscoveryFailed(type: String, code: Int) = dispatch(failed)
    override fun onStopDiscoveryFailed(type: String, code: Int) = dispatch(failed)
    override fun onDiscoveryStarted(type: String) {}
    override fun onDiscoveryStopped(type: String) {}
    fun stop() {
        stopped = true
        pending.clear()
        runCatching { manager.stopServiceDiscovery(this) }
    }
}
