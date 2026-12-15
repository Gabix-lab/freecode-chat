package com.freecode.chatcontrol

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import androidx.recyclerview.widget.RecyclerView

class MessageAdapter : RecyclerView.Adapter<RecyclerView.ViewHolder>() {

    private val rows = mutableListOf<ChatRow>()

    /**
     * Csak a ténylegesen változott sorokat jelzi a listának. Válasz közben
     * jellemzően egyetlen (az utolsó) buborék változik, így a többi sor nem
     * kötődik újra és nem épül fel újra a markdown sem.
     */
    fun update(newRows: List<ChatRow>) {
        if (rows == newRows) return
        val oldSize = rows.size
        val newSize = newRows.size
        var prefix = 0
        val maxPrefix = minOf(oldSize, newSize)
        while (prefix < maxPrefix && rows[prefix] == newRows[prefix]) prefix++
        var suffix = 0
        while (suffix < oldSize - prefix && suffix < newSize - prefix &&
            rows[oldSize - 1 - suffix] == newRows[newSize - 1 - suffix]
        ) suffix++
        val removed = oldSize - prefix - suffix
        val inserted = newSize - prefix - suffix

        rows.clear()
        rows.addAll(newRows)
        when {
            removed == 0 && inserted > 0 -> notifyItemRangeInserted(prefix, inserted)
            removed > 0 && inserted == 0 -> notifyItemRangeRemoved(prefix, removed)
            removed == inserted -> if (removed > 0) notifyItemRangeChanged(prefix, removed)
            else -> {
                if (removed > 0) notifyItemRangeRemoved(prefix, removed)
                if (inserted > 0) notifyItemRangeInserted(prefix, inserted)
            }
        }
    }

    override fun getItemCount(): Int = rows.size

    override fun getItemViewType(position: Int): Int = when (rows[position]) {
        is ChatRow.User -> TYPE_USER
        is ChatRow.Assistant -> TYPE_ASSISTANT
        is ChatRow.Typing -> TYPE_TYPING
        is ChatRow.Notice -> TYPE_NOTICE
    }

    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): RecyclerView.ViewHolder {
        val inflater = LayoutInflater.from(parent.context)
        return when (viewType) {
            TYPE_USER -> UserHolder(inflater.inflate(R.layout.item_message_user, parent, false))
            TYPE_ASSISTANT -> AssistantHolder(inflater.inflate(R.layout.item_message_assistant, parent, false))
            TYPE_TYPING -> TypingHolder(inflater.inflate(R.layout.item_typing, parent, false))
            else -> NoticeHolder(inflater.inflate(R.layout.item_notice, parent, false))
        }
    }

    override fun onBindViewHolder(holder: RecyclerView.ViewHolder, position: Int) {
        when (val row = rows[position]) {
            is ChatRow.User -> (holder as UserHolder).bind(row)
            is ChatRow.Assistant -> (holder as AssistantHolder).bind(row)
            is ChatRow.Typing -> (holder as TypingHolder).bind()
            is ChatRow.Notice -> (holder as NoticeHolder).bind(row)
        }
    }

    override fun onViewRecycled(holder: RecyclerView.ViewHolder) {
        super.onViewRecycled(holder)
        (holder as? TypingHolder)?.stop()
    }

    class UserHolder(view: View) : RecyclerView.ViewHolder(view) {
        private val text: TextView = view.findViewById(R.id.text)
        fun bind(row: ChatRow.User) {
            text.text = row.text
            itemView.setOnLongClickListener {
                copyToClipboard(itemView, row.text)
                true
            }
        }
    }

    class AssistantHolder(view: View) : RecyclerView.ViewHolder(view) {
        private val content: LinearLayout = view.findViewById(R.id.content)
        private val toolContainer: LinearLayout = view.findViewById(R.id.toolContainer)
        private val copyButton: TextView = view.findViewById(R.id.copyButton)
        private var lastText: String? = null
        private var lastTools: List<ToolRow>? = null

        fun bind(row: ChatRow.Assistant) {
            val context = itemView.context
            val combined = row.texts.joinToString("\n\n")

            // A szöveg csak akkor épül újra, ha tényleg változott (pl. streamelésnél).
            if (combined != lastText) {
                lastText = combined
                content.removeAllViews()
                if (combined.isBlank()) {
                    content.visibility = View.GONE
                } else {
                    content.visibility = View.VISIBLE
                    Markdown.render(context, content, combined)
                }
                itemView.setOnLongClickListener {
                    if (combined.isNotBlank()) copyToClipboard(itemView, combined)
                    true
                }
                if (combined.isNotBlank()) {
                    copyButton.visibility = View.VISIBLE
                    copyButton.text = "⧉ " + context.getString(R.string.copy_message)
                    copyButton.setOnClickListener { copyToClipboard(itemView, combined) }
                } else {
                    copyButton.visibility = View.GONE
                    copyButton.setOnClickListener(null)
                }
            }

            // Az eszközhívások listája ritkábban változik, mint a szöveg.
            if (row.tools != lastTools) {
                lastTools = row.tools.toList()
                toolContainer.removeAllViews()
                if (row.tools.isEmpty()) {
                    toolContainer.visibility = View.GONE
                } else {
                    toolContainer.visibility = View.VISIBLE
                    val visible = if (row.tools.size > MAX_TOOLS) row.tools.takeLast(MAX_TOOLS) else row.tools
                    val hidden = row.tools.size - visible.size

                    if (hidden > 0) {
                        val summary = TextView(context).apply {
                            text = "⋯ $hidden korábbi eszközhívás"
                            setTextColor(context.getColor(R.color.text_muted))
                            setTextSize(android.util.TypedValue.COMPLEX_UNIT_SP, 11f)
                        }
                        toolContainer.addView(summary)
                    }

                    for (tool in visible) {
                        val chip = TextView(context)
                        val icon = when {
                            tool.isError -> "⚠"
                            tool.isRunning -> "◌"
                            else -> "✓"
                        }
                        val detail = if (tool.detail.isBlank()) "" else " · ${tool.detail}"
                        chip.text = "$icon ${tool.name}$detail"
                        chip.setTextColor(
                            context.getColor(if (tool.isError) R.color.error else R.color.text_secondary)
                        )
                        chip.setTextSize(android.util.TypedValue.COMPLEX_UNIT_SP, 11.5f)
                        chip.maxLines = 2
                        chip.ellipsize = android.text.TextUtils.TruncateAt.END
                        chip.setBackgroundResource(R.drawable.bg_tool_chip)
                        val lp = LinearLayout.LayoutParams(
                            LinearLayout.LayoutParams.WRAP_CONTENT,
                            LinearLayout.LayoutParams.WRAP_CONTENT
                        )
                        lp.topMargin = Markdown.dp(context, 6)
                        chip.layoutParams = lp
                        toolContainer.addView(chip)
                    }
                }
            }
        }
    }

    class NoticeHolder(view: View) : RecyclerView.ViewHolder(view) {
        private val text: TextView = view.findViewById(R.id.noticeText)
        fun bind(row: ChatRow.Notice) {
            text.text = row.text
            text.setTextColor(
                itemView.context.getColor(if (row.isError) R.color.error else R.color.text_muted)
            )
        }
    }

    /** A „gondolkodik” buborék: a pontok pattognak, amíg a válasz el nem indul. */
    class TypingHolder(view: View) : RecyclerView.ViewHolder(view) {
        private val typingText: TextView = view.findViewById(R.id.typingText)
        private val handler = Handler(Looper.getMainLooper())
        private var step = 0

        /**
         * Saját jelző, mert a Handler.hasCallbacks() csak Android 10-től van.
         * Így Android 8-on is biztonságos.
         */
        private var running = false

        private val tick = object : Runnable {
            override fun run() {
                typingText.text = "Gondolkodik" + ".".repeat(step)
                step = step % 3 + 1
                handler.postDelayed(this, 420)
            }
        }

        fun bind() {
            // A lista gyakori frissítése újra beköti ezt a sort; ilyenkor
            // nem szabad elölről kezdeni, különben a pontok meg sem jelennek.
            if (running) return
            running = true
            step = 1
            tick.run()
        }

        fun stop() {
            running = false
            handler.removeCallbacks(tick)
        }
    }

    companion object {
        private const val TYPE_USER = 0
        private const val TYPE_ASSISTANT = 1
        private const val TYPE_NOTICE = 2
        private const val TYPE_TYPING = 3
        private const val MAX_TOOLS = 4

        /** Hosszú nyomásra az üzenet a vágólapra kerül. */
        fun copyToClipboard(view: View, text: String) {
            if (text.isBlank()) return
            val manager = view.context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                ?: return
            manager.setPrimaryClip(ClipData.newPlainText("Freecode", text))
            Toast.makeText(view.context, R.string.copied, Toast.LENGTH_SHORT).show()
        }
    }
}
