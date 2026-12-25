package com.spotirust.spotirust_mobile

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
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
import android.os.IBinder
import android.os.Looper
import android.os.SystemClock
import java.net.HttpURLConnection
import java.net.URL
import kotlin.concurrent.thread

/**
 * Bildirimdeki oynatıcı. Sesi Spotify çaldığı için burada yalnızca bilgi ve
 * tuşlar vardır. Durumu Dart tarafı bildirir, tuşlar oraya iletilir.
 */
class OynaticiServisi : Service() {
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
        var dinleyici: ((String, Long) -> Unit)? = null
        private var ornek: OynaticiServisi? = null
        private var son: Durum? = null

        /** Android servisi yalnızca uygulama ekrandayken başlatmaya izin verir. */
        fun goster(baglam: Context, veri: Map<String, Any?>): Boolean {
            son = Durum(veri)
            ornek?.let {
                it.yenile()
                return true
            }
            return try {
                val istek = Intent(baglam, OynaticiServisi::class.java)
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
            if (ornek != null) baglam.stopService(Intent(baglam, OynaticiServisi::class.java))
        }
    }

    private val ana = Handler(Looper.getMainLooper())
    private lateinit var oturum: MediaSession
    private var kapakAdresi = ""
    private var kapak: Bitmap? = null

    override fun onBind(intent: Intent?): IBinder? = null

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
            override fun onPlay() = ilet("cal")
            override fun onPause() = ilet("duraklat")
            override fun onSkipToNext() = ilet("ileri")
            override fun onSkipToPrevious() = ilet("geri")
            override fun onSeekTo(konum: Long) = ilet("konum", konum)
        }, ana)
        oturum.isActive = true
    }

    private fun ilet(komut: String, konum: Long = 0) {
        dinleyici?.invoke(komut, konum) ?: stopSelf()
    }

    override fun onStartCommand(istek: Intent?, bayrak: Int, no: Int): Int {
        yenile()
        istek?.getStringExtra(KOMUT)?.let { ilet(it) }
        if (son == null) stopSelf()
        return START_NOT_STICKY
    }

    /** Uygulama son kullanılanlardan atılınca tuşları karşılayacak kimse kalmaz. */
    override fun onTaskRemoved(istek: Intent?) = stopSelf()

    override fun onDestroy() {
        ornek = null
        oturum.release()
        super.onDestroy()
    }

    private fun yenile() {
        val d = son
        oturum.setMetadata(
            MediaMetadata.Builder()
                .putString(MediaMetadata.METADATA_KEY_TITLE, d?.ad ?: "Spotirust")
                .putString(MediaMetadata.METADATA_KEY_ARTIST, d?.alt ?: "")
                .putLong(MediaMetadata.METADATA_KEY_DURATION, d?.sure ?: 0)
                .putBitmap(
                    MediaMetadata.METADATA_KEY_ALBUM_ART,
                    kapak.takeIf { d != null && d.kapak == kapakAdresi },
                )
                .build(),
        )
        oturum.setPlaybackState(
            PlaybackState.Builder()
                .setActions(
                    PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or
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
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(NO, bildirim(d), ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
        } else {
            startForeground(NO, bildirim(d))
        }
        if (d != null && d.kapak != kapakAdresi) kapagiAl(d.kapak)
    }

    private fun tus(simge: Int, ad: String, komut: String): Notification.Action {
        val istek = PendingIntent.getService(
            this,
            komut.hashCode(),
            Intent(this, OynaticiServisi::class.java).putExtra(KOMUT, komut).setAction(komut),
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
