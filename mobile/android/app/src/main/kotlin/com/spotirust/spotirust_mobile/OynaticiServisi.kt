package com.spotirust.spotirust_mobile

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.service.media.MediaBrowserService
import android.media.MediaDescription
import android.media.browse.MediaBrowser.MediaItem
import android.os.Bundle
import io.flutter.plugin.common.MethodChannel
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.drawable.Icon
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.Handler

import android.os.Looper
import android.os.SystemClock
import java.net.HttpURLConnection
import java.net.URL
import kotlin.concurrent.thread

/**
 * Bildirimdeki oynatıcı. Sesi Spotify çaldığı için burada yalnızca bilgi ve
 * tuşlar vardır. Durumu Dart tarafı bildirir, tuşlar oraya iletilir.
 */
class OynaticiServisi : MediaBrowserService() {
    private class Durum(m: Map<String, Any?>) {
        val ad = m["ad"] as? String ?: ""
        val alt = m["alt"] as? String ?: ""
        val kapak = m["kapak"] as? String ?: ""
        val caliyor = m["caliyor"] == true
        val konum = (m["konum"] as? Number)?.toLong() ?: 0
        val sure = (m["sure"] as? Number)?.toLong() ?: 0
        val an = SystemClock.elapsedRealtime()
    }

    companion object {
        private const val KANAL = "oynatici"
        private const val NO = 1
        private const val KOMUT = "komut"
        private val izin = java.util.UUID.randomUUID().toString()

        fun temaDegisti() {
            ornek?.let {
                it.yenile()
                it.notifyChildrenChanged("ana")
            }
        }

        fun aracDurum(veri: Map<String, Any?>?) {
            ornek?.let {
                it.arac = veri?.let(::Durum)
                it.yenile()
            }
        }
        private var ornek: OynaticiServisi? = null
        private var son: Durum? = null

        /** Android servisi yalnızca uygulama ekrandayken başlatmaya izin verir. */
        fun goster(baglam: Context, veri: Map<String, Any?>): Boolean {
            son = Durum(veri)
            ornek?.takeIf { it.basladi }?.let {
                it.yenile()
                return true
            }
            return try {
                val istek = Intent(baglam, OynaticiServisi::class.java).putExtra("izin", izin)
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                    baglam.startForegroundService(istek)
                } else {
                    baglam.startService(istek)
                }
                true
            } catch (_: IllegalStateException) {
                false
            }
        }

        fun kapat(baglam: Context) {
            // Servis açılırken durdurulursa Android hata verir, o zaman kendisi kapanır.
            son = null
            ornek?.apply {
                basladi = false
                stopForeground(STOP_FOREGROUND_REMOVE)
                yenile()
            }
            if (ornek != null) baglam.stopService(Intent(baglam, OynaticiServisi::class.java))
        }
    }

    private val ana = Handler(Looper.getMainLooper())
    private lateinit var oturum: MediaSession
    private var kapakAdresi = ""
    private var kapak: Bitmap? = null

    private val radyoUri by lazy {
        android.net.Uri.parse("android.resource://$packageName/drawable/yunuslar_kapak")
    }
    private val radyoKapak by lazy {
        BitmapFactory.decodeResource(resources, R.drawable.yunuslar_kapak)
    }

    private var basladi = false
    private var arac: Durum? = null
    private var bagli = false

    override fun onGetRoot(ad: String, uid: Int, ipucu: Bundle?): BrowserRoot? {
        if (uid != applicationInfo.uid && ad !in setOf(
                "com.google.android.projection.gearhead",
                "com.google.android.googlequicksearchbox",
            )) return null
        Motor.al(this)
        bagli = true
        yenile()
        Motor.komut("aracAc")
        return BrowserRoot("ana", null)
    }

    override fun onUnbind(intent: Intent?): Boolean {
        if (bagli) Motor.komut("aracKapat")
        bagli = false
        arac = null
        yenile()
        return super.onUnbind(intent)
    }

    override fun onLoadChildren(id: String, sonuc: Result<MutableList<MediaItem>>) {
        fun oge(kod: String, ad: String, alt: String = "", klasor: Boolean = false) =
            MediaItem(MediaDescription.Builder().setMediaId(kod).setTitle(ad)
                .setSubtitle(alt).apply {
                    if (kod == "devam" && Radyo.yunuslar(this@OynaticiServisi)) setIconUri(radyoUri)
                }.build(),
                if (klasor) MediaItem.FLAG_BROWSABLE else MediaItem.FLAG_PLAYABLE)
        if (id == "ana") {
            sonuc.sendResult(mutableListOf(
                oge("devam", "Dinlemeye devam et", if (Radyo.yunuslar(this)) "Spotirust • Yunuslar" else "Spotirust"),
                oge("liste", "Çalma listeleri", klasor = true),
                oge("son", "Son dinlenenler", klasor = true),
                oge("begen", "Beğenilenler", klasor = true),
            ))
            return
        }
        sonuc.detach()
        var bitti = false
        fun bitir(veri: Any?) {
            if (bitti) return
            bitti = true
            val liste = mutableListOf<MediaItem>()
            for (item in (veri as? List<*>).orEmpty()) {
                val m = item as? Map<*, *> ?: continue
                liste.add(oge(m["uri"] as? String ?: continue, m["ad"] as? String ?: continue,
                    m["alt"] as? String ?: "", m["klasor"] == true))
            }
            sonuc.sendResult(liste)
        }
        ana.postDelayed({ bitir(null) }, 9500)
        Motor.kanal.invokeMethod("katalog", id, object : MethodChannel.Result {
            override fun success(result: Any?) = bitir(result)
            override fun error(code: String, message: String?, details: Any?) = bitir(null)
            override fun notImplemented() = bitir(null)
        })
    }

    override fun onCreate() {
        super.onCreate()
        ornek = this
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            getSystemService(NotificationManager::class.java).createNotificationChannel(
                NotificationChannel(KANAL, "Oynatıcı", NotificationManager.IMPORTANCE_LOW).apply {
                    description = "Çalan şarkı ve oynatma tuşları"
                    setShowBadge(false)
                },
            )
        }
        oturum = MediaSession(this, "Spotirust")
        oturum.setCallback(object : MediaSession.Callback() {
            override fun onPlayFromMediaId(id: String?, extras: Bundle?) {
                if (id == "devam") ilet("cal")
                else if (id != null && Regex("spotify:(track|playlist):[a-zA-Z0-9]{22}").matches(id)) ilet(id)
            }
            override fun onPlayFromSearch(query: String?, extras: Bundle?) {
                ilet(if (query.isNullOrBlank()) "cal" else "ara:" + query.take(150))
            }
            override fun onStop() = ilet("duraklat")
            override fun onPlay() = ilet("cal")
            override fun onPause() = ilet("duraklat")
            override fun onSkipToNext() = ilet("ileri")
            override fun onSkipToPrevious() = ilet("geri")
            override fun onSeekTo(konum: Long) = ilet("konum", konum)
        }, ana)
        sessionToken = oturum.sessionToken
        yenile()
    }

    private fun ilet(komut: String, konum: Long = 0) {
        Motor.al(this)
        Motor.komut(komut, konum)
    }

    override fun onStartCommand(istek: Intent?, bayrak: Int, no: Int): Int {
        if (istek?.getStringExtra("izin") != izin) {
            if (!basladi) stopSelf(no)
            return START_NOT_STICKY
        }
        basladi = true
        yenile()
        istek.getStringExtra(KOMUT)?.let { ilet(it) }
        if (son == null) stopSelf()
        return START_NOT_STICKY
    }

    override fun onTaskRemoved(istek: Intent?) = kapat(this)

    override fun onDestroy() {
        ornek = null
        oturum.release()
        super.onDestroy()
    }

    private fun yenile() {
        val d = if (bagli) arac ?: son else son
        oturum.isActive = bagli || d != null
        val yunuslar = bagli && Radyo.yunuslar(this)
        oturum.setMetadata(
            MediaMetadata.Builder()
                .putString(MediaMetadata.METADATA_KEY_TITLE, d?.ad ?: "Spotirust")
                .putString(MediaMetadata.METADATA_KEY_ARTIST, d?.alt ?: if (yunuslar) "Yunuslar" else "")
                .putLong(MediaMetadata.METADATA_KEY_DURATION, d?.sure ?: 0)
                .apply {
                    if (yunuslar) {
                        putString(MediaMetadata.METADATA_KEY_ART_URI, radyoUri.toString())
                        putString(MediaMetadata.METADATA_KEY_ALBUM_ART_URI, radyoUri.toString())
                        putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, radyoKapak)
                    } else {
                        putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART,
                            kapak.takeIf { d != null && d.kapak == kapakAdresi })
                    }
                }
                .build(),
        )
        oturum.setPlaybackState(
            PlaybackState.Builder()
                .setActions(
                    PlaybackState.ACTION_PLAY_FROM_MEDIA_ID or PlaybackState.ACTION_PLAY_FROM_SEARCH or
                        PlaybackState.ACTION_STOP or PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or
                        PlaybackState.ACTION_PLAY_PAUSE or PlaybackState.ACTION_SKIP_TO_NEXT or
                        PlaybackState.ACTION_SKIP_TO_PREVIOUS or PlaybackState.ACTION_SEEK_TO,
                )
                .setState(
                    if (d?.caliyor == true) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED,
                    d?.konum ?: 0,
                    if (d?.caliyor == true) 1f else 0f,
                    d?.an ?: SystemClock.elapsedRealtime(),
                )
                .build(),
        )
        if (d != null && d.kapak != kapakAdresi) kapagiAl(d.kapak)
        if (!basladi) return
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(NO, bildirim(d), ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
        } else {
            startForeground(NO, bildirim(d))
        }
    }

    private fun tus(simge: Int, ad: String, komut: String): Notification.Action {
        val istek = PendingIntent.getService(
            this,
            komut.hashCode(),
            Intent(this, OynaticiServisi::class.java).putExtra("izin", izin).putExtra(KOMUT, komut).setAction(komut),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        return Notification.Action.Builder(Icon.createWithResource(this, simge), ad, istek).build()
    }

    @Suppress("DEPRECATION")
    private fun bildirim(d: Durum?): Notification {
        val yapici = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            Notification.Builder(this, KANAL)
        } else {
            Notification.Builder(this).setPriority(Notification.PRIORITY_LOW)
        }
        val ac = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE,
        )
        yapici
            .setSmallIcon(R.drawable.ic_bildirim)
            .setContentTitle(d?.ad ?: "Spotirust")
            .setContentText(d?.alt)
            .setLargeIcon(kapak.takeIf { d != null && d.kapak == kapakAdresi })
            .setContentIntent(ac)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setShowWhen(false)
            .setOngoing(true)
            .addAction(tus(android.R.drawable.ic_media_previous, "Önceki", "geri"))
            .addAction(
                if (d?.caliyor == true) {
                    tus(android.R.drawable.ic_media_pause, "Duraklat", "duraklat")
                } else {
                    tus(android.R.drawable.ic_media_play, "Çal", "cal")
                },
            )
            .addAction(tus(android.R.drawable.ic_media_next, "Sonraki", "ileri"))
            .setStyle(
                Notification.MediaStyle()
                    .setMediaSession(oturum.sessionToken)
                    .setShowActionsInCompactView(0, 1, 2),
            )
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            yapici.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE)
        }
        return yapici.build()
    }

    private fun kapagiAl(adres: String) {
        kapakAdresi = adres
        kapak = null
        // Adres Dart tarafında yalnızca Spotify'ın kapak sunucularından seçilir.
        if (!adres.startsWith("https://")) return
        thread {
            val resim = runCatching {
                val baglanti = URL(adres).openConnection() as HttpURLConnection
                baglanti.connectTimeout = 10_000
                baglanti.readTimeout = 10_000
                try {
                    baglanti.inputStream.use(BitmapFactory::decodeStream)
                } finally {
                    baglanti.disconnect()
                }
            }.getOrNull()
            ana.post {
                if (resim != null && ornek === this && kapakAdresi == adres) {
                    kapak = resim
                    yenile()
                }
            }
        }
    }
}
