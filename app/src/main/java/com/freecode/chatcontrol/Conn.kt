package com.freecode.chatcontrol

import android.content.Context
import okhttp3.OkHttpClient
import java.util.concurrent.TimeUnit

object Conn {

    /**
     * Közös HTTP-kliens az egész appnak: a TCP/TLS-kapcsolatok és a
     * HTTP/2-munkamenet újrahasznosítható, így egy kérésnél sem kell
     * új kézfogással kezdeni. Ez érezhetően csökkenti a válaszidőt.
     */
    val http: OkHttpClient by lazy {
        OkHttpClient.Builder()
            .connectTimeout(5, TimeUnit.SECONDS)
            .readTimeout(30, TimeUnit.SECONDS)
            .writeTimeout(15, TimeUnit.SECONDS)
            .retryOnConnectionFailure(true)
            .build()
    }

    /** Az eseménysávhoz (SSE) ugyanaz a kapcsolatkészlet, csak olvasási időkorlát nélkül. */
    private val stream: OkHttpClient by lazy {
        http.newBuilder()
            .readTimeout(0, TimeUnit.MILLISECONDS)
            .build()
    }

    fun streamClient(): OkHttpClient = stream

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
