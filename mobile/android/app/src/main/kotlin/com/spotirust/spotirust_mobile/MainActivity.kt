package com.spotirust.spotirust_mobile

import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel
import java.io.File
import kotlin.concurrent.thread

/** Dart tarafının Android'e özgü işleri. Yöntemler `lib/yerel.dart` ile aynı. */
class MainActivity : FlutterActivity() {
    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        val kanal = MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "spotirust")
        OynaticiServisi.dinleyici = { komut, konum ->
            kanal.invokeMethod("komut", mapOf("ad" to komut, "konum" to konum))
        }
        kanal.setMethodCallHandler { cagri, yanit ->
            when (cagri.method) {
                "baglan" -> Uzaktan.baglan(
                    this,
                    cagri.argument<String>("kimlik")!!,
                    cagri.argument<String>("donus")!!,
                    cagri.argument<Boolean>("sor") == true,
                ) { yanit.success(it) }
                "uyandir" -> yanit.success(Uzaktan.calTusu(this))
                "cal" -> Uzaktan.cal(cagri.argument<String>("uri")!!) { yanit.success(it) }
                "spotifyVar" -> yanit.success(Uzaktan.yuklu(this))
                "bildirim" -> yanit.success(OynaticiServisi.goster(this, cagri.arguments()!!))
                "bildirimiKapat" -> {
                    OynaticiServisi.kapat(this)
                    yanit.success(null)
                }
                "surum" -> thread {
                    val ozet = runCatching { Kurulum.ozet(File(applicationInfo.sourceDir)) }.getOrNull()
                    val ad = packageManager.getPackageInfo(packageName, 0).versionName
                    runOnUiThread { yanit.success(mapOf("ad" to ad, "ozet" to ozet)) }
                }
                "klasor" -> yanit.success(File(cacheDir, "guncelleme").path)
                "kur" -> yanit.success(Kurulum.kur(this, File(cagri.argument<String>("dosya")!!)))
                else -> yanit.notImplemented()
            }
        }
    }

    /** Spotify, Spotirust ekranda değilken yalnızca bizim için açık tutulmaz. */
    override fun onStop() {
        super.onStop()
        Uzaktan.birak()
    }

    override fun onDestroy() {
        if (isFinishing) {
            OynaticiServisi.dinleyici = null
            OynaticiServisi.kapat(this)
        }
        super.onDestroy()
    }
}
