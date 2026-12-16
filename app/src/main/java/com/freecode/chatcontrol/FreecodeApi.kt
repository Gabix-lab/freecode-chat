package com.freecode.chatcontrol

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.channels.trySendBlocking
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import okhttp3.Call
import okhttp3.Callback
import okhttp3.Credentials
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import org.json.JSONObject
import java.io.IOException
import java.net.URLEncoder
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException

class ApiException(val status: Int, message: String) : IOException(message)

/**
 * Kliens a számítógépen futó Freecode (OpenCode) szolgáltatáshoz.
 * A token a párosítás után kapott munkamenet-jelszó; Basic auth-ként megy.
 */
class FreecodeApi(host: String, private val token: String) {

    val baseUrl: String = normalizeHost(host)

    private val authHeader: String = Credentials.basic("opencode", token)

    /** Közös kliens: a kapcsolatok és a TLS-munkamenet újrahasznosulnak. */
    private val client get() = Conn.http

    private val streamClient get() = Conn.streamClient()

    private val jsonType = "application/json; charset=utf-8".toMediaType()

    suspend fun checkConnection(): Boolean = withIo {
        val body = get("/api/session?limit=1")
        body.has("data")
    }

    suspend fun listSessions(limit: Int = 25): List<SessionSummary> =
        SessionParser.parseSessions(JSONObject(listSessionsRaw(limit)))

    /** A beszélgetéslista nyers válasza (a listagyorsítótárhoz is). */
    suspend fun listSessionsRaw(limit: Int = 25): String = withIo {
        getRaw("/api/session?limit=$limit&order=desc&archived=false&parentID=null")
    }

    /**
     * A gépen ismert projektek gyökérmappái (azonosító -> útvonal). Ezek
     * szerint csoportosít a gép, ezért a telefon listája is így rendeződik.
     * Kis válasz (néhány KB), és ha nem sikerül, a mappából dolgozunk.
     */
    suspend fun listProjectRoots(): Map<String, String> =
        SessionParser.parseProjectRoots(listProjectRootsRaw())

    suspend fun listProjectRootsRaw(): String = withIo {
        getRaw("/api/project")
    }

    /**
     * Egy oldal üzenet a beszélgetésből. A lista idősorrendű (legrégebbi elöl),
     * hogy a hívó egyszerűen fűzhesse a már meglévőkhöz.
     *
     * [order] csak az első kérésnél kell (`desc` = legújabb elöl); utána a
     * [cursor] hordozza a sorrendet.
     */
    suspend fun messagePage(
        sessionId: String,
        limit: Int,
        order: String? = null,
        cursor: String? = null
    ): MessagesPage = withIo {
        val params = StringBuilder("limit=$limit")
        if (!cursor.isNullOrBlank()) {
            params.append("&cursor=").append(enc(cursor))
        } else if (!order.isNullOrBlank()) {
            params.append("&order=").append(order)
        }
        val body = get("/api/session/${enc(sessionId)}/message?$params")
        val data = body.optJSONArray("data")
        val items = ArrayList<JSONObject>(data?.length() ?: 0)
        if (data != null) {
            for (i in 0 until data.length()) {
                data.optJSONObject(i)?.let { items.add(it) }
            }
        }
        // A `desc` kérés legújabb elöl jön; a többivel dolgozó kód idősorrendet vár.
        if (order == "desc") items.reverse()
        val pageCursor = body.optJSONObject("cursor")
        val older = if (order == "desc") pageCursor?.optString("next") else pageCursor?.optString("previous")
        // Ha kevesebb jött, mint amennyit kértünk, nincs több a másik irányban.
        val hasOlder = items.size >= limit
        MessagesPage(items, if (hasOlder) older.orEmpty().ifBlank { null } else null)
    }

    suspend fun createSession(
        title: String,
        directory: String = "",
        template: SessionSummary? = null
    ): SessionSummary = withIo {
        val payload = JSONObject().put("title", title)
        if (directory.isNotBlank()) {
            payload.put("location", JSONObject().put("directory", directory))
        }
        // A gépen létrehozott beszélgetésekhez hasonlóan legyen ügynök és modell,
        // különben a gép nem tudja ugyanúgy folytatni. Ha a hívó már ismeri a
        // legutóbbi beszélgetést, átveszi tőle (nincs felesleges kérés); ha nem,
        // lekérjük, mert azon a gépen már be van állítva.
        runCatching {
            val latest = template ?: SessionParser
                .parseSessions(get("/api/session?limit=1&order=desc&archived=false&parentID=null"))
                .firstOrNull()
            if (latest != null) {
                if (latest.agent.isNotBlank()) payload.put("agent", latest.agent)
                if (latest.modelId.isNotBlank() && latest.modelProvider.isNotBlank()) {
                    payload.put(
                        "model",
                        JSONObject().put("id", latest.modelId).put("providerID", latest.modelProvider)
                    )
                }
            }
        }
        val body = post("/api/session", payload)
        SessionParser.parseSessions(JSONObject().put("data", org.json.JSONArray().put(body.getJSONObject("data"))))
            .firstOrNull() ?: throw ApiException(500, "Nem jött létre a beszélgetés.")
    }

    /** Beszélgetés törlése a gépről. A művelet nem visszavonható. */
    suspend fun deleteSession(sessionId: String) = withIo {
        delete("/api/session/${enc(sessionId)}")
        Unit
    }

    /**
     * Beszélgetés átnevezése. A cím a gépen is megváltozik, mert ugyanaz a
     * beszélgetés.
     */
    suspend fun renameSession(sessionId: String, title: String) = withIo {
        val trimmed = title.trim()
        if (trimmed.isEmpty()) throw ApiException(400, "A cím nem lehet üres.")
        patch("/api/session/${enc(sessionId)}", JSONObject().put("title", trimmed))
        Unit
    }

    suspend fun sessionInfo(sessionId: String): SessionSummary? = withIo {
        val body = get("/api/session/${enc(sessionId)}")
        val data = body.optJSONObject("data")
        if (data == null) null
        else SessionParser.parseSessions(JSONObject().put("data", org.json.JSONArray().put(data)))
            .firstOrNull()
    }

    suspend fun sendPrompt(sessionId: String, text: String) = withIo {
        val payload = JSONObject().put("text", text)
        post("/api/session/${enc(sessionId)}/prompt", payload)
        Unit
    }

    suspend fun interrupt(sessionId: String) = withIo {
        post("/api/session/${enc(sessionId)}/interrupt", JSONObject())
        Unit
    }

    /** A beszélgetéshez tartozó, válaszra váró űrlapok (kérdések). */    suspend fun pendingForms(sessionId: String): List<ChoiceForm> = withIo {
        ChoiceParser.parseForms(get("/api/session/${enc(sessionId)}/form"))
    }

    /** A beszélgetéshez tartozó, válaszra váró engedélykérések. */
    suspend fun pendingPermissions(sessionId: String): List<PendingPermission> = withIo {
        ChoiceParser.parsePermissions(get("/api/session/${enc(sessionId)}/permission"))
    }

    suspend fun replyForm(sessionId: String, formId: String, answer: JSONObject) = withIo {
        post(
            "/api/session/${enc(sessionId)}/form/${enc(formId)}/reply",
            JSONObject().put("answer", answer)
        )
        Unit
    }

    suspend fun cancelForm(sessionId: String, formId: String) = withIo {
        delete("/api/session/${enc(sessionId)}/form/${enc(formId)}")
        Unit
    }

    suspend fun replyPermission(
        sessionId: String,
        requestId: String,
        decision: String
    ) = withIo {
        post(
            "/api/session/${enc(sessionId)}/permission/${enc(requestId)}/reply",
            JSONObject().put("decision", decision)
        )
        Unit
    }

    /**
     * A beszélgetés engedélyszabálya. [allow] = true: mindent enged, így a
     * Freecode a parancsokat és fájlműveleteket kérdés nélkül futtatja.
     * [allow] = false: visszaáll a szerver alapértelmezésére (kérdés jön).
     *
     * A beszélgetés közös a géppel, ezért a szabály ott is érvényes.
     */
    suspend fun setAutoRun(sessionId: String, allow: Boolean) = withIo {
        val permissions: org.json.JSONArray = if (allow) {
            org.json.JSONArray().put(
                JSONObject()
                    .put("action", "*")
                    .put("resource", "*")
                    .put("effect", "allow")
            )
        } else {
            // Üres szabálylista: a szerver újra kérdezni fog.
            org.json.JSONArray()
        }
        patch("/api/session/${enc(sessionId)}", JSONObject().put("permissions", permissions))
        Unit
    }

    /**
     * Élő események a szolgáltatástól. A kapcsolat bontásakor a flow lezárul.
     *
     * [types] megadásával csak a szükséges eseményeket kérjük: a szöveg- és
     * gondolatfolyamok nélkül a mobilforgalom töredéke. Üresen minden esemény jön.
     */
    fun events(types: List<String> = emptyList()): Flow<ServerEvent> = callbackFlow {
        val query = if (types.isEmpty()) {
            ""
        } else {
            "?" + types.joinToString("&") { "types=" + enc(it) }
        }
        val request = Request.Builder()
            .url("$baseUrl/api/event$query")
            .header("Authorization", authHeader)
            .header("Accept", "text/event-stream")
            .build()
        val call = streamClient.newCall(request)
        val thread = Thread({
            try {
                call.execute().use { response ->
                    if (!response.isSuccessful) {
                        close(ApiException(response.code, "Eseményfolyam hiba (${response.code})."))
                        return@use
                    }
                    val source = response.body?.source()
                    if (source == null) {
                        close()
                        return@use
                    }
                    while (!call.isCanceled()) {
                        val line = source.readUtf8Line() ?: break
                        if (!line.startsWith("data:")) continue
                        val payload = line.removePrefix("data:").trim()
                        if (payload.isEmpty()) continue
                        val obj = runCatching { JSONObject(payload) }.getOrNull() ?: continue
                        val type = obj.optString("type")
                        if (type.isEmpty()) continue
                        val data = obj.optJSONObject("data")
                        val event = ServerEvent(
                            type = type,
                            sessionId = data?.optString("sessionID").orEmpty()
                                .ifBlank {
                                    data?.optJSONObject("form")?.optString("sessionID").orEmpty()
                                },
                            directory = obj.optJSONObject("location")?.optString("directory").orEmpty(),
                            data = data
                        )
                        if (trySendBlocking(event).isFailure) break
                    }
                }
                close()
            } catch (e: IOException) {
                if (call.isCanceled()) close()
                else close(ApiException(0, e.message ?: "Nincs kapcsolat a szerverrel."))
            } catch (e: Exception) {
                if (call.isCanceled()) close() else close(e)
            }
        }, "freecode-events")
        thread.isDaemon = true
        thread.start()
        awaitClose {
            call.cancel()
            thread.interrupt()
        }
    }

    /**
     * Hálózati és JSON-feldolgozó munka háttérszálon. A kérések megszakíthatók:
     * ha a hívó képernyő elhagyása miatt a coroutine megszakad, a HTTP-hívás is
     * azonnal leáll, nem fogy tovább a mobiladat.
     */
    private suspend fun <T> withIo(block: suspend () -> T): T =
        withContext(Dispatchers.IO) { block() }

    private suspend fun get(path: String): JSONObject {
        val raw = getRaw(path)
        return if (raw.isBlank()) JSONObject() else JSONObject(raw)
    }

    private suspend fun getRaw(path: String): String {
        val request = Request.Builder()
            .url(baseUrl + path)
            .header("Authorization", authHeader)
            .header("Accept", "application/json")
            .get()
            .build()
        return executeRaw(request)
    }

    private suspend fun post(path: String, payload: JSONObject): JSONObject {
        val request = Request.Builder()
            .url(baseUrl + path)
            .header("Authorization", authHeader)
            .header("Accept", "application/json")
            .post(payload.toString().toRequestBody(jsonType))
            .build()
        return execute(request)
    }

    private suspend fun patch(path: String, payload: JSONObject): JSONObject {
        val request = Request.Builder()
            .url(baseUrl + path)
            .header("Authorization", authHeader)
            .header("Accept", "application/json")
            .patch(payload.toString().toRequestBody(jsonType))
            .build()
        return execute(request)
    }

    private suspend fun delete(path: String): JSONObject {
        val request = Request.Builder()
            .url(baseUrl + path)
            .header("Authorization", authHeader)
            .header("Accept", "application/json")
            .delete()
            .build()
        return execute(request)
    }

    private suspend fun execute(request: Request): JSONObject {
        val raw = executeRaw(request)
        return if (raw.isBlank()) JSONObject() else JSONObject(raw)
    }

    private suspend fun executeRaw(request: Request): String =
        suspendCancellableCoroutine { cont ->
            val call = client.newCall(request)
            cont.invokeOnCancellation {
                runCatching { call.cancel() }
            }
            call.enqueue(object : Callback {
                override fun onFailure(call: Call, e: IOException) {
                    if (!cont.isCancelled) cont.resumeWithException(e)
                }

                override fun onResponse(call: Call, response: Response) {
                    try {
                        response.use { r ->
                            val raw = r.body?.string().orEmpty()
                            if (!r.isSuccessful) {
                                cont.resumeWithException(
                                    ApiException(r.code, errorMessage(r.code, raw))
                                )
                            } else {
                                cont.resume(raw)
                            }
                        }
                    } catch (e: Exception) {
                        if (!cont.isCancelled) cont.resumeWithException(e)
                    }
                }
            })
        }

    private fun errorMessage(code: Int, raw: String): String {
        val detail = runCatching {
            JSONObject(raw).optString("message")
        }.getOrDefault("")
        return when {
            code == 401 -> "Lejárt a kapcsolat. Párosítsd újra a számítógéppel."
            code == 502 || code == 503 || code == 504 ->
                "A számítógépen futó szerver nem válaszol. Indítsd újra az Inditas.bat-ot."
            code == 404 -> "A beszélgetés már nem létezik a gépen."
            code == 409 -> "Ezt a kérést már megválaszolták, vagy már nem érvényes."
            detail.isNotBlank() -> "$detail ($code)"
            else -> "Szerverhiba: $code"
        }
    }

    companion object {
        /**
         * A megadott címből kiinduló lehetséges bázis-URL-ek, a legvalószínűbbel
         * kezdve. IP-s vagy saját portos címnél (pl. Tailscale) sima http,
         * egyébként https az első – mindkettőt kipróbáljuk.
         */
        fun candidateBases(host: String): List<String> {
            val raw = host.trim()
            if (raw.isEmpty()) return emptyList()
            if (raw.startsWith("http://") || raw.startsWith("https://")) {
                val base = raw.trimEnd('/')
                val flipped = if (base.startsWith("https://")) {
                    "http://" + base.removePrefix("https://")
                } else {
                    "https://" + base.removePrefix("http://")
                }
                return listOf(base, flipped)
            }
            val bare = raw.trimEnd('/')
            val looksLikeIp = Regex("^\\d{1,3}(\\.\\d{1,3}){3}(:\\d+)?$").matches(bare)
            // A saját portos cím (pl. 100.x.y.z:4096) sima http-n szól.
            val port = Regex(":(\\d+)$").find(bare)?.groupValues?.get(1)?.toIntOrNull()
            val preferHttp = looksLikeIp || (port != null && port != 443)
            return if (preferHttp) {
                listOf("http://$bare", "https://$bare")
            } else {
                listOf("https://$bare", "http://$bare")
            }
        }

        /** Első bázis, amely a tokennel valóban kiszolgál minket. */
        suspend fun resolveBase(host: String, token: String): String {
            val candidates = candidateBases(host)
            if (candidates.isEmpty()) throw ApiException(0, "Hiányzik a szerver címe.")
            var lastError: ApiException? = null
            for (base in candidates) {
                try {
                    val api = FreecodeApi(base, token)
                    if (api.checkConnection()) return base
                } catch (e: ApiException) {
                    lastError = e
                    if (e.status == 401) throw e
                }
            }
            throw lastError ?: ApiException(0, "Nem érhető el a szerver ezen a címen.")
        }

        fun normalizeHost(host: String): String {
            val candidates = candidateBases(host)
            return candidates.firstOrNull().orEmpty()
        }

        private fun enc(value: String): String = URLEncoder.encode(value, "UTF-8")

        /**
         * Párosítás a számítógépen kiírt egyszer használatos kóddal.
         * Visszaadja a munkamenet-tokent.
         */
        suspend fun pair(host: String, code: String): String {
            val candidates = candidateBases(host)
            if (candidates.isEmpty()) throw ApiException(0, "Hiányzik a szerver címe.")
            val client = Conn.http
            var lastError: ApiException? = null
            for (base in candidates) {
                val request = Request.Builder()
                    .url("$base/auth/connect/${enc(code.trim())}")
                    .header("Accept", "application/json")
                    .get()
                    .build()
                try {
                    val raw = kotlinx.coroutines.withContext(Dispatchers.IO) {
                        client.newCall(request).execute().use { response ->
                            val text = response.body?.string().orEmpty()
                            if (!response.isSuccessful) {
                                val message = when (response.code) {
                                    401, 400, 404 -> "Érvénytelen vagy lejárt kód."
                                    else -> "Kapcsolódási hiba (${response.code})."
                                }
                                throw ApiException(response.code, message)
                            }
                            text
                        }
                    }
                    val token = runCatching { JSONObject(raw).optString("token") }.getOrDefault("")
                    if (token.isBlank()) throw ApiException(500, "A szerver nem adott tokent.")
                    return token
                } catch (e: ApiException) {
                    lastError = e
                    if (e.status == 400 || e.status == 401) throw e
                } catch (e: IOException) {
                    lastError = ApiException(0, "Nem érhető el a szerver ezen a címen: $base")
                }
            }
            throw lastError ?: ApiException(0, "Nem érhető el a szerver.")
        }
    }
}

data class ServerEvent(
    val type: String,
    val sessionId: String,
    val directory: String,
    /** Az esemény adattartalma (pl. szövegdelta, üzenetazonosító). */
    val data: JSONObject? = null
)

/** Egy oldal üzenet a beszélgetésből, idősorrendben. */
class MessagesPage(
    val messages: List<JSONObject>,
    val olderCursor: String?
)
