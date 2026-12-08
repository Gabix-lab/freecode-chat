package com.freecode.chatcontrol

import android.content.Context
import android.graphics.Typeface
import android.text.SpannableString
import android.text.Spanned
import android.text.style.BackgroundColorSpan
import android.text.style.StyleSpan
import android.text.style.TypefaceSpan
import android.util.TypedValue
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.TextView

/**
 * Minimális markdown: kódbblokkok, **félkövér** és `inline kód`.
 * A szolgáltatás válaszai markdownban jönnek, ezt jelenítjük meg.
 */
object Markdown {

    fun render(context: Context, container: LinearLayout, text: String) {
        container.removeAllViews()
        val sections = text.split("```")
        sections.forEachIndexed { index, raw ->
            val isCode = index % 2 == 1
            if (isCode) {
                val body = raw.trim('\n').let { if (it.contains('\n')) it.substringAfter('\n') else it }
                if (body.isNotBlank()) {
                    container.addView(codeView(context, body))
                }
            } else {
                val trimmed = raw.trim('\n')
                if (trimmed.isNotBlank()) {
                    val paragraph = styled(context, trimmed)
                    val tv = TextView(context).apply {
                        setText(paragraph)
                        setTextColor(context.getColor(R.color.text_primary))
                        setTextSize(TypedValue.COMPLEX_UNIT_SP, 15f)
                        setLineSpacing(dp(context, 3).toFloat(), 1f)
                        setTextIsSelectable(true)
                        layoutParams = LinearLayout.LayoutParams(
                            ViewGroup.LayoutParams.MATCH_PARENT,
                            ViewGroup.LayoutParams.WRAP_CONTENT
                        )
                    }
                    container.addView(tv)
                }
            }
        }
    }

    private fun codeView(context: Context, code: String): TextView =
        TextView(context).apply {
            text = code
            typeface = Typeface.MONOSPACE
            setTextColor(context.getColor(R.color.text_primary))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f)
            setLineSpacing(dp(context, 2).toFloat(), 1f)
            setTextIsSelectable(true)
            setBackgroundResource(R.drawable.bg_code)
            val pad = dp(context, 10)
            setPadding(pad, pad, pad, pad)
            val lp = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            )
            lp.topMargin = dp(context, 4)
            lp.bottomMargin = dp(context, 8)
            layoutParams = lp
        }

    private fun styled(context: Context, text: String): CharSequence {
        val builder = StringBuilder()
        val spans = mutableListOf<Triple<Int, Int, Any>>()
        var i = 0
        while (i < text.length) {
            when {
                text.startsWith("**", i) -> {
                    val end = text.indexOf("**", i + 2)
                    if (end > i + 2) {
                        val start = builder.length
                        builder.append(text, i + 2, end)
                        spans.add(Triple(start, builder.length, StyleSpan(Typeface.BOLD)))
                        i = end + 2
                    } else {
                        builder.append(text[i]); i++
                    }
                }

                text[i] == '`' -> {
                    val end = text.indexOf('`', i + 1)
                    if (end > i + 1) {
                        val start = builder.length
                        builder.append(text, i + 1, end)
                        spans.add(Triple(start, builder.length, TypefaceSpan("monospace")))
                        spans.add(
                            Triple(
                                start,
                                builder.length,
                                BackgroundColorSpan(context.getColor(R.color.code_bg))
                            )
                        )
                        i = end + 1
                    } else {
                        builder.append(text[i]); i++
                    }
                }

                else -> {
                    builder.append(text[i]); i++
                }
            }
        }
        val spannable = SpannableString(builder.toString())
        for (span in spans) {
            spannable.setSpan(span.third, span.first, span.second, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        }
        return spannable
    }

    fun dp(context: Context, value: Int): Int =
        TypedValue.applyDimension(
            TypedValue.COMPLEX_UNIT_DIP,
            value.toFloat(),
            context.resources.displayMetrics
        ).toInt()

    fun hide(view: View) {
        view.visibility = View.GONE
    }
}
