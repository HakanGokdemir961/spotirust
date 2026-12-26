package com.spotirust.spotirust_mobile

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.*
import android.os.Bundle
import android.text.TextPaint
import android.text.TextUtils
import android.widget.RemoteViews
import kotlin.math.roundToInt

/** Paneli yerleştiren sistem alanı belirler. Görsel ve dokunma alanları birlikte ölçeklenir. */
class Radyo : AppWidgetProvider() {
    companion object {
        private var ad = "SPOTIRUST"
        private var alt = "NO SIGNAL"
        private var caliyor = false
        private fun tercihler(c: Context) = c.getSharedPreferences("radyo", Context.MODE_PRIVATE)

        fun ayarla(c: Context, m: Map<String, Any>) {
            tercihler(c).edit().putInt("en", m["en"] as Int).putInt("boy", m["boy"] as Int)
                .putString("tema", m["tema"] as String).putInt("renk", m["renk"] as Int).apply()
            yenile(c)
        }

        fun durum(c: Context, m: Map<String, Any?>?) {
            val baslik = m?.get("ad") as? String ?: "SPOTIRUST"
            val sanatci = m?.get("alt") as? String ?: "NO SIGNAL"
            val aktif = m?.get("caliyor") == true
            if (baslik == ad && sanatci == alt && aktif == caliyor) return
            ad = baslik
            alt = sanatci
            caliyor = aktif
            yenile(c)
        }

        private fun yenile(c: Context) {
            val a = AppWidgetManager.getInstance(c) ?: return
            Radyo().onUpdate(c, a, a.getAppWidgetIds(ComponentName(c, Radyo::class.java)))
        }
    }

    override fun onReceive(c: Context, intent: Intent) {
        val komut = intent.action
        if (komut != null && komut in setOf("degistir", "ileri", "geri")) {
            Motor.al(c)
            Motor.komut(komut)
        } else super.onReceive(c, intent)
    }

    override fun onAppWidgetOptionsChanged(c: Context, a: AppWidgetManager, id: Int, options: Bundle) =
        onUpdate(c, a, intArrayOf(id))

    override fun onUpdate(c: Context, a: AppWidgetManager, ids: IntArray) {
        val p = tercihler(c)
        val x = p.getInt("en", 0)
        val y = p.getInt("boy", 0)
        for (id in ids) {
            val alan = a.getAppWidgetOptions(id)
            val w = alan.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 360).coerceAtLeast(1)
            val h = alan.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT, 120).coerceAtLeast(1)
            val oran = if (x > 0 && y > 0) x.toFloat() / y else w.toFloat() / h
            val d = c.resources.displayMetrics.density
            val dx = (((w - h * oran) / 2).coerceIn(0f, (w / 2f - 120).coerceAtLeast(0f)) * d).roundToInt()
            val dy = (((h - w / oran) / 2).coerceIn(0f, (h / 2f - 48).coerceAtLeast(0f)) * d).roundToInt()
            val panel = RemoteViews(c.packageName, R.layout.radyo)
            panel.setViewPadding(R.id.kutu, dx, dy, dx, dy)
            panel.setImageViewBitmap(R.id.gorsel, ciz(c, p.getString("tema", "yunuslar")!!,
                p.getInt("renk", 0x42e3ff) or Color.BLACK))
            panel.setContentDescription(R.id.gorsel, "$ad · $alt")
            for ((dugme, komut) in listOf(R.id.degistir to "degistir", R.id.ileri to "ileri", R.id.geri to "geri")) {
                val i = Intent(c, Radyo::class.java).setAction(komut)
                panel.setOnClickPendingIntent(dugme, PendingIntent.getBroadcast(c, dugme, i,
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
            }
            a.updateAppWidget(id, panel)
        }
    }

    private fun ciz(c: Context, tema: String, vurgu: Int): Bitmap {
        val sonuc = Bitmap.createBitmap(600, 162, Bitmap.Config.ARGB_8888)
        val tuval = Canvas(sonuc)
        val f = TextPaint(Paint.ANTI_ALIAS_FLAG)
        fun kutu(x: Int, y: Int, w: Int, h: Int, renk: Int) {
            f.color = renk
            tuval.drawRoundRect(x.toFloat(), y.toFloat(), (x+w).toFloat(), (y+h).toFloat(), 8f, 8f, f)
        }
        fun yazi(s: String, x: Int, y: Int, boy: Int, en: Int, renk: Int = vurgu) {
            f.typeface = Typeface.MONOSPACE
            f.textSize = boy.toFloat()
            f.color = renk
            tuval.drawText(TextUtils.ellipsize(s, f, en.toFloat(), TextUtils.TruncateAt.END).toString(),
                x.toFloat(), y.toFloat(), f)
        }
        val metal = 0xff343940.toInt()
        kutu(0, 0, 600, 162, 0xff94989e.toInt())
        kutu(4, 4, 592, 154, 0xff080c12.toInt())
        kutu(112, 10, 392, 142, 0xff03121e.toInt())
        if (tema == "yunuslar") {
            // Masaüstünün 424 × 106 boyutlu ilk karesi, aynı LCD karartması.
            val kare = c.resources.openRawResource(R.raw.yunuslar).use { it.readBytes() }
            val piksel = IntArray(kare.size) { i ->
                val x = i % 424
                val y = i / 424
                val l = (kare[i].toInt() and 255) * (10 + (x - 154).coerceIn(0, 80)) *
                    minOf(106 - y, 28) * (if (y % 3 == 2) 84 else 100) / (90 * 28 * 100)
                Color.rgb(3 + 54*l/255, 18 + 205*l/255, 30 + 225*l/255)
            }
            val goruntu = Bitmap.createBitmap(piksel, 424, 106, Bitmap.Config.ARGB_8888)
            tuval.drawBitmap(goruntu, null, Rect(116, 12, 501, 119), f)
        }
        yazi("SPOTIRUST", 17, 24, 14, 92, Color.WHITE)
        for ((r, renk) in listOf(43 to metal, 40 to vurgu, 36 to Color.BLACK, 31 to metal)) {
            f.color = renk
            tuval.drawCircle(59f, 79f, r.toFloat(), f)
        }
        if (caliyor) {
            kutu(48, 65, 7, 28, vurgu)
            kutu(63, 65, 7, 28, vurgu)
        } else {
            f.color = vurgu
            tuval.drawPath(Path().apply { moveTo(51f, 64f); lineTo(75f, 79f); lineTo(51f, 94f); close() }, f)
        }
        yazi("STEREO", 29, 143, 15, 80)
        yazi(if (caliyor) "PLAY" else "READY", 125, 36, 17, 90)
        yazi(ad, 125, 71, 25, 365, Color.WHITE)
        yazi(alt, 125, 103, 21, 364)
        yazi("SPOTIRUST  /  " + tema.uppercase(), 125, 141, 15, 360)
        for (i in 0..1) {
            val y = 10 + 74*i
            kutu(513, y, 76, 68, metal)
            kutu(516, y + 3, 70, 62, 0xff15191f.toInt())
            yazi(if (i == 0) "▷|" else "|◁", 533, y + 44, 27, 55)
        }
        return sonuc
    }
}
