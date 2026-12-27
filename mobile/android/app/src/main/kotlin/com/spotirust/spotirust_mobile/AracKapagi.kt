package com.spotirust.spotirust_mobile

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Rect
import android.net.Uri

// Anahtarlar Dart Gorunum adlarıyla, çizimler src/ui/radio/android.rs ile eşleşir.
enum class AracTemasi(val ad: String, val resim: Int, val cubuk: Int) {
    klasik("Klasik", R.drawable.radyo_classic, R.drawable.sure_classic),
    yunuslar("Yunuslar", R.drawable.radyo_dolphins, R.drawable.sure_dolphins),
    orumcek("Örümcek", R.drawable.radyo_spider, R.drawable.sure_spider),
    winamp("Winamp", R.drawable.radyo_winamp, R.drawable.sure_winamp),
    retrowave("Retrowave", R.drawable.radyo_retrowave, R.drawable.sure_retrowave),
    piksel("Piksel Bahçe", R.drawable.radyo_pixel, R.drawable.sure_pixel),
    gotik("Gotik", R.drawable.radyo_gothic, R.drawable.sure_gothic),
    jdm("JDM", R.drawable.radyo_jdm, R.drawable.sure_jdm);

    fun uri(c: Context): Uri =
        Uri.parse("android.resource://${c.packageName}/drawable/${c.resources.getResourceEntryName(resim)}")

    companion object {
        fun sec(ad: String?) = entries.firstOrNull { it.name == ad } ?: yunuslar
        fun oran(konum: Long, sure: Long): Int =
            if (sure <= 0) 0 else (konum.coerceIn(0, sure) * 100.0 / sure).toInt()
    }
}

/** Sadece seçili temanın görselleri tutulur. Konum Spotify durumuyla birlikte güncellenir. */
object AracKapagi {
    private var tema: AracTemasi? = null
    private var son = -1
    private lateinit var taban: Bitmap
    private lateinit var cetvel: Bitmap
    private lateinit var kapak: Bitmap

    fun al(c: Context, secim: AracTemasi, yuzde: Int): Bitmap {
        if (secim != tema) {
            taban = BitmapFactory.decodeResource(c.resources, secim.resim)
            cetvel = BitmapFactory.decodeResource(c.resources, secim.cubuk)
            tema = secim
            son = -1
        }
        val p = yuzde.coerceIn(0, 100)
        if (p != son) {
            val x = p % 4 * 256
            val y = p / 4 * 44
            kapak = taban.copy(Bitmap.Config.ARGB_8888, true)
            Canvas(kapak).drawBitmap(cetvel, Rect(x, y, x+256, y+44), Rect(0, 206, 256, 250), null)
            son = p
        }
        return kapak
    }
}
