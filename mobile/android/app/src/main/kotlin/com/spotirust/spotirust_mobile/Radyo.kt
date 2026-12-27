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

        private var albumAdresi = ""
        private var yuzde = 0
        fun tema(c: Context) = AracTemasi.sec(tercihler(c).getString("tema", null))

        fun ayarla(c: Context, m: Map<String, Any>) {
            tercihler(c).edit().putInt("en", m["en"] as Int).putInt("boy", m["boy"] as Int)
                .putString("tema", m["tema"] as String).putInt("renk", m["renk"] as Int).apply()
            yenile(c)
            OynaticiServisi.temaDegisti()
        }

        fun durum(c: Context, m: Map<String, Any?>?) {
            val baslik = m?.get("ad") as? String ?: "SPOTIRUST"
            val sanatci = m?.get("alt") as? String ?: "NO SIGNAL"
            val aktif = m?.get("caliyor") == true
            val yeni = AracTemasi.oran((m?.get("konum") as? Number)?.toLong() ?: 0,
                (m?.get("sure") as? Number)?.toLong() ?: 0)
            val adres = m?.get("kapak") as? String ?: ""
            if (baslik == ad && sanatci == alt && aktif == caliyor && yeni == yuzde && adres == albumAdresi) return
            albumAdresi = adres
            yuzde = yeni
            ad = baslik
            alt = sanatci
            caliyor = aktif
            yenile(c)
        }

        fun yenile(c: Context) {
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
        if (ids.isEmpty()) return
        val album = AlbumKapagi.al(c, albumAdresi)
        val gorsel = ciz(c, tema(c), p.getInt("renk", 0x42e3ff) or Color.BLACK, album)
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
            panel.setImageViewBitmap(R.id.gorsel, gorsel)
            panel.setContentDescription(R.id.gorsel, "$ad · $alt")
            for ((dugme, komut) in listOf(R.id.degistir to "degistir", R.id.ileri to "ileri", R.id.geri to "geri")) {
                val i = Intent(c, Radyo::class.java).setAction(komut)
                panel.setOnClickPendingIntent(dugme, PendingIntent.getBroadcast(c, dugme, i,
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
            }
            a.updateAppWidget(id, panel)
        }
    }

    private fun ciz(c: Context, tema: AracTemasi, vurgu: Int, album: Bitmap?): Bitmap {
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
        val sahne = AracKapagi.al(c, tema, yuzde)
        val zemin = sahne.getPixel(8, 201)
        fun ton(oran: Int): Int {
            fun kanal(a: Int, b: Int) = (a * (100 - oran) + b * oran) / 100
            return Color.rgb(kanal(Color.red(zemin), Color.red(vurgu)),
                kanal(Color.green(zemin), Color.green(vurgu)),
                kanal(Color.blue(zemin), Color.blue(vurgu)))
        }
        f.isFilterBitmap = true
        val metal = ton(34)
        kutu(0, 0, 600, 162, metal)
        kutu(3, 3, 594, 156, zemin)
        tuval.drawBitmap(sahne, Rect(0, 0, 256, 142), Rect(112, 5, 487, 118), f)
        f.shader = LinearGradient(120f, 0f, 487f, 0f,
            intArrayOf(Color.argb(208, Color.red(zemin), Color.green(zemin), Color.blue(zemin)), Color.argb(228, Color.red(zemin), Color.green(zemin), Color.blue(zemin)),
                Color.argb(48, Color.red(zemin), Color.green(zemin), Color.blue(zemin))), floatArrayOf(0f, 0.58f, 1f), Shader.TileMode.CLAMP)
        f.alpha = 255
        tuval.drawRect(112f, 5f, 487f, 119f, f)
        f.shader = null
        kutu(120, 15, 100, 100, metal)
        if (album != null) {
            val olcek = minOf(94f / album.width, 94f / album.height)
            val w = album.width * olcek / 2
            val h = album.height * olcek / 2
            tuval.drawBitmap(album, null, RectF(170-w, 65-h, 170+w, 65+h), f)
        } else {
            kutu(123, 18, 94, 94, zemin)
            yazi("♫", 155, 79, 40, 65)
        }
        yazi("SPOTIRUST", 17, 24, 14, 92, Color.WHITE)
        for ((r, renk) in listOf(43 to metal, 40 to vurgu, 36 to Color.BLACK, 31 to ton(15))) {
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
        yazi(tema.ad.uppercase(), 230, 35, 16, 235)
        yazi(ad, 230, 70, 22, 249, Color.WHITE)
        yazi(alt, 230, 99, 17, 249)
        tuval.drawBitmap(sahne, Rect(0, 206, 256, 250), Rect(113, 119, 486, 158), f)
        for (i in 0..1) {
            val y = 10 + 74*i
            kutu(497, y, 92, 68, metal)
            kutu(500, y + 3, 86, 62, ton(10))
            yazi(if (i == 0) "▷|" else "|◁", 526, y + 44, 27, 55)
        }
        return sonuc
    }
}
