package com.spotirust.spotirust_mobile

import android.app.Activity
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.Handler
import android.os.Looper
import android.view.KeyEvent
import com.spotify.android.appremote.api.ConnectionParams
import com.spotify.android.appremote.api.Connector
import com.spotify.android.appremote.api.SpotifyAppRemote
import com.spotify.android.appremote.api.error.AuthenticationFailedException
import com.spotify.android.appremote.api.error.CouldNotFindSpotifyApp
import com.spotify.android.appremote.api.error.NotLoggedInException
import com.spotify.android.appremote.api.error.UserNotAuthorizedException

/**
 * Telefondaki Spotify'ı ekrana getirmeden başlatır. Önce Spotify'ın resmî
 * App Remote bağlantısı denenir, olmazsa yalnızca Spotify'a "çal" tuşu gider.
 */
object Uzaktan {
    private const val SPOTIFY = "com.spotify.music"
    private val ana = Handler(Looper.getMainLooper())
    private var uzak: SpotifyAppRemote? = null

    fun yuklu(baglam: Context) = SpotifyAppRemote.isSpotifyInstalled(baglam)

    /** [sor] yalnızca kullanıcı istediğinde Spotify'ın izin ekranını gösterir. */
    fun baglan(
        etkinlik: Activity,
        kimlik: String,
        donus: String,
        sor: Boolean,
        sonuc: (String) -> Unit,
    ) {
        if (uzak?.isConnected == true) return sonuc("bagli")
        var bitti = false
        fun bitir(s: String) {
            if (!bitti) {
                bitti = true
                sonuc(s)
            }
        }
        val secenek = ConnectionParams.Builder(kimlik)
            .setRedirectUri(donus)
            .showAuthView(sor)
            .build()
        val dinleyici = object : Connector.ConnectionListener {
            override fun onConnected(yeni: SpotifyAppRemote) {
                // Zaman aşımından sonra gelen bağlantı tutulmaz.
                if (bitti) return SpotifyAppRemote.disconnect(yeni)
                uzak = yeni
                bitir("bagli")
            }

            override fun onFailure(hata: Throwable) {
                uzak = null
                bitir(
                    when (hata) {
                        is CouldNotFindSpotifyApp -> "yok"
                        is NotLoggedInException -> "oturum"
                        is UserNotAuthorizedException -> "izin"
                        is AuthenticationFailedException -> "kayit"
                        else -> "hata"
                    },
                )
            }
        }
        try {
            SpotifyAppRemote.connect(
                if (sor) etkinlik else etkinlik.applicationContext,
                secenek,
                dinleyici,
            )
        } catch (_: RuntimeException) {
            bitir("hata")
        }
        ana.postDelayed({ bitir("sure") }, if (sor) 90_000 else 7_000)
    }

    fun cal(uri: String, sonuc: (Boolean) -> Unit) {
        val bagli = uzak?.takeIf { it.isConnected } ?: return sonuc(false)
        var bitti = false
        fun bitir(oldu: Boolean) {
            if (!bitti) {
                bitti = true
                sonuc(oldu)
            }
        }
        bagli.playerApi.play(uri)
            .setResultCallback { bitir(true) }
            .setErrorCallback { bitir(false) }
        ana.postDelayed({ bitir(false) }, 5_000)
    }

    fun birak() {
        uzak?.let { SpotifyAppRemote.disconnect(it) }
        uzak = null
    }

    /** Kulaklık tuşuna basılmış gibi yalnızca Spotify'a gider, başka oynatıcıya gitmez. */
    fun calTusu(baglam: Context): Boolean {
        val istek = Intent(Intent.ACTION_MEDIA_BUTTON).setPackage(SPOTIFY)
        val alici = baglam.packageManager.queryBroadcastReceivers(istek, 0)
            .firstOrNull()?.activityInfo ?: return false
        for (hareket in listOf(KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP)) {
            baglam.sendBroadcast(
                Intent(Intent.ACTION_MEDIA_BUTTON)
                    .setComponent(ComponentName(alici.packageName, alici.name))
                    .addFlags(Intent.FLAG_RECEIVER_FOREGROUND)
                    .putExtra(
                        Intent.EXTRA_KEY_EVENT,
                        KeyEvent(hareket, KeyEvent.KEYCODE_MEDIA_PLAY),
                    ),
            )
        }
        return true
    }
}
