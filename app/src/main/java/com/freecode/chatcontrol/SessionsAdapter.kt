package com.freecode.chatcontrol

import android.text.format.DateUtils
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import androidx.recyclerview.widget.RecyclerView

class SessionsAdapter(
    private val onClick: (SessionSummary) -> Unit,
    private val onLongClick: (SessionSummary) -> Unit = {}
) : RecyclerView.Adapter<SessionsAdapter.Holder>() {

    private val items = mutableListOf<SessionSummary>()

    fun update(list: List<SessionSummary>) {
        items.clear()
        items.addAll(list)
        notifyDataSetChanged()
    }

    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): Holder {
        val view = LayoutInflater.from(parent.context).inflate(R.layout.item_session, parent, false)
        return Holder(view)
    }

    override fun getItemCount(): Int = items.size

    override fun onBindViewHolder(holder: Holder, position: Int) {
        holder.bind(items[position], onClick, onLongClick)
    }

    class Holder(view: View) : RecyclerView.ViewHolder(view) {
        private val title: TextView = view.findViewById(R.id.title)
        private val directory: TextView = view.findViewById(R.id.directory)
        private val time: TextView = view.findViewById(R.id.time)
        private val runningDot: View = view.findViewById(R.id.runningDot)
        private val runningBadge: TextView = view.findViewById(R.id.runningBadge)

        fun bind(
            item: SessionSummary,
            onClick: (SessionSummary) -> Unit,
            onLongClick: (SessionSummary) -> Unit
        ) {
            title.text = item.title
            directory.text = shortPath(item.directory)
            time.text = relativeTime(item.updatedAt)
            runningDot.visibility = if (item.running) View.VISIBLE else View.GONE
            runningBadge.visibility = if (item.running) View.VISIBLE else View.GONE
            itemView.setOnClickListener { onClick(item) }
            itemView.setOnLongClickListener {
                onLongClick(item)
                true
            }
        }

        private fun shortPath(path: String): String {
            if (path.isBlank()) return ""
            val normalized = path.replace('\\', '/').trimEnd('/')
            val parts = normalized.split('/').filter { it.isNotEmpty() }
            return when {
                parts.isEmpty() -> normalized
                parts.size == 1 -> parts[0]
                else -> "…/" + parts.takeLast(2).joinToString("/")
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
}
