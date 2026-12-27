package com.pikafolio.mobile.ui

import android.content.ClipData
import android.content.Context
import android.content.Intent
import androidx.core.content.FileProvider
import java.io.File

internal fun shareExports(context: Context, files: List<File>) {
    val uris = files.mapTo(ArrayList()) {
        check(it.isFile)
        FileProvider.getUriForFile(context, "${context.packageName}.files", it)
    }
    val intent = Intent(if (uris.size == 1) Intent.ACTION_SEND else Intent.ACTION_SEND_MULTIPLE).apply {
        type = context.contentResolver.getType(uris.first()) ?: "image/*"
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        clipData = ClipData.newUri(context.contentResolver,"导出作品",uris.first()).apply {
            uris.drop(1).forEach { addItem(ClipData.Item(it)) }
        }
        if (uris.size == 1) putExtra(Intent.EXTRA_STREAM,uris.first())
        else putParcelableArrayListExtra(Intent.EXTRA_STREAM,uris)
    }
    context.startActivity(Intent.createChooser(intent,"分享作品"))
}
