package com.spotirust.spotirust_mobile

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import java.io.File
import java.security.MessageDigest

/** İndirilen APK'yı Android'in kendi kurulum ekranına verir. */
object Kurulum {
    fun ozet(dosya: File): String {
        val hesap = MessageDigest.getInstance("SHA-256")
        dosya.inputStream().use { akis ->
            val parca = ByteArray(1 shl 16)
            while (true) {
                val n = akis.read(parca)
                if (n < 0) break
                hesap.update(parca, 0, n)
            }
        }
        return hesap.digest().joinToString("") { "%02x".format(it) }
    }

    /** İzin yoksa ayar sayfasını açar ve "izin" döner. */
    fun kur(etkinlik: Activity, dosya: File): String {
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
                !etkinlik.packageManager.canRequestPackageInstalls()
            ) {
                etkinlik.startActivity(
                    Intent(
                        Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                        Uri.parse("package:${etkinlik.packageName}"),
                    ),
                )
                return "izin"
            }
            val adres = FileProvider.getUriForFile(
                etkinlik,
                "${etkinlik.packageName}.dosya",
                dosya,
            )
            etkinlik.startActivity(
                Intent(Intent.ACTION_VIEW)
                    .setDataAndType(adres, "application/vnd.android.package-archive")
                    .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION),
            )
            return "acildi"
        } catch (_: ActivityNotFoundException) {
            return "hata"
        } catch (_: IllegalArgumentException) {
            return "hata"
        }
    }
}
