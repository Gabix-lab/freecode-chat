package com.freecode.chatcontrol

import android.content.Context

object Conn {

    /**
     * Egy API-példányt használunk, amíg a cím és a token nem változik.
     * Így a HTTPS-kapcsolat (TLS-kézfogás) újra felhasználható, ami
     * mobilneten érezhetően kevesebb adat és gyorsabb válasz.
     */
    private var cached: FreecodeApi? = null
    private var cachedKey: String? = null

    @Synchronized
    fun api(context: Context): FreecodeApi {
        val host = Prefs.host(context)
        val token = Prefs.token(context)
        val key = "$host|$token"
        cached?.let { if (cachedKey == key) return it }
        return FreecodeApi(host, token).also {
            cached = it
            cachedKey = key
        }
    }

    fun label(context: Context): String {
        val host = FreecodeApi.normalizeHost(Prefs.host(context))
        return host.removePrefix("http://").removePrefix("https://")
    }
}
