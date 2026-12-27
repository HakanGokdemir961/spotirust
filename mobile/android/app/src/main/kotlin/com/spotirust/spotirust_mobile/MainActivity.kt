package com.spotirust.spotirust_mobile

import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel
import java.io.File
import kotlin.concurrent.thread

import android.content.Context
import android.os.Handler
import android.os.Looper
import io.flutter.embedding.engine.dart.DartExecutor

// Araç önce bağlansa da telefonla aynı Spotify oturumunu ve Dart motorunu kullanır.
object Motor {
    var ekran: MainActivity? = null
    private val ana = Handler(Looper.getMainLooper())
    private var motor: FlutterEngine? = null
    lateinit var kanal: MethodChannel

    fun al(baglam: Context): FlutterEngine {
        motor?.let { return it }
        val context = baglam.applicationContext
        val yeni = FlutterEngine(context)
        motor = yeni
        kanal = MethodChannel(yeni.dartExecutor.binaryMessenger, "spotirust")
        dinle(context)
        yeni.dartExecutor.executeDartEntrypoint(DartExecutor.DartEntrypoint.createDefault())
        return yeni
    }

    fun komut(ad: String, konum: Long = 0) {
        kanal.invokeMethod("komut", mapOf("ad" to ad, "konum" to konum))
    }

    private fun dinle(context: Context) {
        kanal.setMethodCallHandler { cagri, yanit ->
            when (cagri.method) {
                "aracDurum" -> {
                    val durum = cagri.arguments<Map<String, Any?>>()
                    OynaticiServisi.aracDurum(durum)
                    Radyo.durum(context, durum)
                    yanit.success(null)
                }
                "aracKapak" -> {
                    val kaynak = AracTemasi.sec(cagri.arguments<String>()).resim
                    thread {
                        val png = runCatching {
                            context.resources.openRawResource(kaynak).use { it.readBytes() }
                        }.getOrNull()
                        ana.post { yanit.success(png) }
                    }
                }
                "panel" -> {
                    Radyo.ayarla(context, cagri.arguments()!!)
                    yanit.success(null)
                }
                "baglan" -> Uzaktan.baglan(
                    ekran ?: context,
                    cagri.argument<String>("kimlik")!!,
                    cagri.argument<String>("donus")!!,
                    cagri.argument<Boolean>("sor") == true,
                ) { yanit.success(it) }
                "uyandir" -> yanit.success(Uzaktan.calTusu(context))
                "cal" -> Uzaktan.cal(cagri.argument<String>("uri")!!) { yanit.success(it) }
                "spotifyVar" -> yanit.success(Uzaktan.yuklu(context))
                "bildirim" -> yanit.success(OynaticiServisi.goster(context, cagri.arguments()!!))
                "bildirimiKapat" -> {
                    OynaticiServisi.kapat(context)
                    yanit.success(null)
                }
                "surum" -> thread {
                    val ozet = runCatching { Kurulum.ozet(File(context.applicationInfo.sourceDir)) }.getOrNull()
                    val ad = context.packageManager.getPackageInfo(context.packageName, 0).versionName
                    ana.post { yanit.success(mapOf("ad" to ad, "ozet" to ozet)) }
                }
                "klasor" -> yanit.success(File(context.cacheDir, "guncelleme").path)
                "kur" -> yanit.success(ekran?.let { Kurulum.kur(it, File(cagri.argument<String>("dosya")!!)) } ?: "hata")
                else -> yanit.notImplemented()
            }
        }
    }

}

class MainActivity : FlutterActivity() {
    override fun provideFlutterEngine(context: Context): FlutterEngine {
        Motor.ekran = this
        return Motor.al(context)
    }

    override fun shouldDestroyEngineWithHost() = false

    override fun onStop() {
        super.onStop()
        Uzaktan.birak()
    }

    override fun onDestroy() {
        if (Motor.ekran === this) Motor.ekran = null
        super.onDestroy()
    }
}
