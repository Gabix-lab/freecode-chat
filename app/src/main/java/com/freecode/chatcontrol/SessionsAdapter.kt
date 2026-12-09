package com.freecode.chatcontrol

import android.text.format.DateUtils
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.ImageView
import android.widget.TextView
import androidx.recyclerview.widget.RecyclerView

/** A beszélgetéslista egy sora: mappafejléc vagy beszélgetés. */
sealed class SessionRow {
    data class Header(val group: SessionGroup, val collapsed: Boolean) : SessionRow()
    data class Chat(val session: SessionSummary) : SessionRow()
}

/**
 * Mappánként csoportosított beszélgetéslista. A fejlécek koppintásra
 * összecsukhatók, így hosszú listánál is átlátható marad.
 */
class SessionsAdapter(
    private val onChatClick: (SessionSummary) -> Unit,
    private val onChatLongClick: (SessionSummary) -> Unit = {},
    private val onHeaderClick: (SessionGroup) -> Unit = {}
) : RecyclerView.Adapter<RecyclerView.ViewHolder>() {

    private val rows = mutableListOf<SessionRow>()

    /** Soronként az őt megelőző fejléc sorszáma (a ragadós fejléchez). */
    private var headerPositions = IntArray(0)

    fun update(newRows: List<SessionRow>) {
        rows.clear()
        rows.addAll(newRows)
        headerPositions = IntArray(rows.size)
        var current = -1
        for (i in rows.indices) {
            if (rows[i] is SessionRow.Header) current = i
            headerPositions[i] = current
        }
        notifyDataSetChanged()
    }

    fun rowAt(position: Int): SessionRow? = rows.getOrNull(position)

    /** Az adott sortól felfelé az első fejléc sorszáma, vagy -1. */
    fun headerPositionFor(position: Int): Int {
        if (position !in headerPositions.indices) return -1
        return headerPositions[position]
    }

    fun isHeader(position: Int): Boolean = rows.getOrNull(position) is SessionRow.Header

    override fun getItemViewType(position: Int): Int = when (rows[position]) {
        is SessionRow.Header -> TYPE_HEADER
        is SessionRow.Chat -> TYPE_CHAT
    }

    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): RecyclerView.ViewHolder {
        val inflater = LayoutInflater.from(parent.context)
        return if (viewType == TYPE_HEADER) {
            HeaderHolder(inflater.inflate(R.layout.item_session_header, parent, false), onHeaderClick)
        } else {
            ChatHolder(inflater.inflate(R.layout.item_session, parent, false), onChatClick, onChatLongClick)
        }
    }

    override fun getItemCount(): Int = rows.size

    override fun onBindViewHolder(holder: RecyclerView.ViewHolder, position: Int) {
        when (val row = rows[position]) {
            is SessionRow.Header -> (holder as HeaderHolder).bind(row.group, row.collapsed)
            is SessionRow.Chat -> (holder as ChatHolder).bind(row.session)
        }
    }

    class HeaderHolder(
        private val view: View,
        private val onClick: (SessionGroup) -> Unit
    ) : RecyclerView.ViewHolder(view) {

        fun bind(group: SessionGroup, collapsed: Boolean) {
            bindHeader(view, group, collapsed)
            view.setOnClickListener { onClick(group) }
        }
    }

    class ChatHolder(
        view: View,
        private val onClick: (SessionSummary) -> Unit,
        private val onLongClick: (SessionSummary) -> Unit
    ) : RecyclerView.ViewHolder(view) {

        private val title: TextView = view.findViewById(R.id.title)
        private val time: TextView = view.findViewById(R.id.time)
        private val runningDot: View = view.findViewById(R.id.runningDot)
        private val runningBadge: TextView = view.findViewById(R.id.runningBadge)

        fun bind(item: SessionSummary) {
            title.text = item.title
            time.text = relativeTime(item.updatedAt)
            runningDot.visibility = if (item.running) View.VISIBLE else View.GONE
            runningBadge.visibility = if (item.running) View.VISIBLE else View.GONE
            itemView.setOnClickListener { onClick(item) }
            itemView.setOnLongClickListener {
                onLongClick(item)
                true
            }
        }

        private fun relativeTime(millis: Long): String {
            if (millis <= 0L) return ""
            return DateUtils.getRelativeTimeSpanString(
                millis,
                System.currentTimeMillis(),
                DateUtils.MINUTE_IN_MILLIS,
                DateUtils.FORMAT_ABBREV_RELATIVE
            ).toString()
        }
    }

    companion object {
        const val TYPE_HEADER = 0
        const val TYPE_CHAT = 1

        /** A fejléc kitöltése; a lista és a ragadós fejléc is ezt használja. */
        fun bindHeader(view: View, group: SessionGroup, collapsed: Boolean) {
            val context = view.context
            view.findViewById<TextView>(R.id.groupName).text = group.name

            val path = view.findViewById<TextView>(R.id.groupPath)
            path.text = group.parent
            path.visibility = if (group.parent.isBlank()) View.GONE else View.VISIBLE

            // Ha a mappában futó beszélgetés van, a számláló kiemelten látszik
            // (összecsukva is észrevehető).
            val count = view.findViewById<TextView>(R.id.groupCount)
            count.text = group.sessions.size.toString()
            val running = group.sessions.any { it.running }
            count.setTextColor(context.getColor(if (running) R.color.accent else R.color.text_secondary))
            count.setBackgroundResource(if (running) R.drawable.bg_badge_running else R.drawable.bg_pill)

            view.findViewById<ImageView>(R.id.groupChevron).rotation = if (collapsed) -90f else 0f

            val toggle = if (collapsed) R.string.group_expand else R.string.group_collapse
            view.contentDescription = context.getString(toggle, group.name)
        }
    }
}
