package com.freecode.chatcontrol

import android.content.Context

/**
 * Egyszerű tároló a LAN-kapcsolat adatainak (szerver címe + párosítási token).
 */
object Prefs {

    private const val FILE = "freecode_lan_prefs"
    private const val KEY_HOST = "host"
    private const val KEY_TOKEN = "token"
    private const val KEY_AUTO_RUN = "auto_run_commands"
    private const val KEY_NEW_CHAT_DIR = "new_chat_dir"
    private const val KEY_LAST_HOST = "last_host"
    private const val KEY_COLLAPSED_GROUPS = "collapsed_groups"

    private fun sp(context: Context) =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE)

    fun host(context: Context): String = sp(context).getString(KEY_HOST, "").orEmpty()

    fun token(context: Context): String = sp(context).getString(KEY_TOKEN, "").orEmpty()

    fun isPaired(context: Context): Boolean = host(context).isNotBlank() && token(context).isNotBlank()

    /**
     * Ha be van kapcsolva, az app a beszélgetéshez „mindent enged” szabályt állít,
     * így a Freecode a parancsokat (shell, fájlművelet) kérdés nélkül futtatja.
     */
    fun autoRunCommands(context: Context): Boolean =
        sp(context).getBoolean(KEY_AUTO_RUN, true)

    fun setAutoRunCommands(context: Context, value: Boolean) {
        sp(context).edit().putBoolean(KEY_AUTO_RUN, value).apply()
    }

    /**
     * Az új beszélgetések mappája. Ha üres, a telefon a legutóbb használt
     * beszélgetés mappáját ajánlja fel. Így a gép ugyanabban a projektben
     * látja a beszélgetést.
     */
    fun newChatDirectory(context: Context): String =
        sp(context).getString(KEY_NEW_CHAT_DIR, "").orEmpty()

    fun setNewChatDirectory(context: Context, directory: String) {
        sp(context).edit().putString(KEY_NEW_CHAT_DIR, directory).apply()
    }

    /**
     * Az utoljára használt cím. A kapcsolat törlése után is megmarad, hogy
     * az újrabeállításnál ne kelljen újra begépelni.
     */
    fun lastHost(context: Context): String =
        sp(context).getString(KEY_LAST_HOST, "").orEmpty()

    fun setLastHost(context: Context, host: String) {
        sp(context).edit().putString(KEY_LAST_HOST, host).apply()
    }

    /** A felhasználó által összecsukott mappacsoportok kulcsai. */
    fun collapsedGroups(context: Context): Set<String> =
        sp(context).getStringSet(KEY_COLLAPSED_GROUPS, emptySet())?.toSet() ?: emptySet()

    fun setGroupCollapsed(context: Context, key: String, collapsed: Boolean) {
        val current = collapsedGroups(context).toMutableSet()
        if (collapsed) current.add(key) else current.remove(key)
        sp(context).edit().putStringSet(KEY_COLLAPSED_GROUPS, current).apply()
    }

    fun save(context: Context, host: String, token: String) {        val auto = autoRunCommands(context)
        sp(context).edit()
            .putString(KEY_HOST, host)
            .putString(KEY_TOKEN, token)
            .putBoolean(KEY_AUTO_RUN, auto)
            .apply()
    }

    fun clear(context: Context) {
        sp(context).edit()
            .remove(KEY_HOST)
            .remove(KEY_TOKEN)
            .apply()
    }
}
