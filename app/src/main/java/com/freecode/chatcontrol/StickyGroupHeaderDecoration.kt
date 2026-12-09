package com.freecode.chatcontrol

import android.graphics.Canvas
import android.view.LayoutInflater
import android.view.View
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView

/**
 * Görgetés közben a lista tetején tartja az aktuális mappa fejlécét, így
 * mindig látszik, melyik projekthez tartoznak a beszélgetések.
 */
class StickyGroupHeaderDecoration(
    private val adapter: SessionsAdapter
) : RecyclerView.ItemDecoration() {

    private var headerView: View? = null

    override fun onDrawOver(canvas: Canvas, parent: RecyclerView, state: RecyclerView.State) {
        val layoutManager = parent.layoutManager as? LinearLayoutManager ?: return
        val first = layoutManager.findFirstVisibleItemPosition()
        if (first == RecyclerView.NO_POSITION) return

        val headerPosition = adapter.headerPositionFor(first)
        if (headerPosition < 0) return
        val row = adapter.rowAt(headerPosition) as? SessionRow.Header ?: return

        val view = headerView ?: LayoutInflater.from(parent.context)
            .inflate(R.layout.item_session_header, parent, false)
            .also { headerView = it }

        SessionsAdapter.bindHeader(view, row.group, row.collapsed)
        val left = parent.paddingStart
        val width = (parent.width - parent.paddingStart - parent.paddingEnd).coerceAtLeast(0)
        view.measure(
            View.MeasureSpec.makeMeasureSpec(width, View.MeasureSpec.EXACTLY),
            View.MeasureSpec.makeMeasureSpec(0, View.MeasureSpec.UNSPECIFIED)
        )
        view.layout(0, 0, width, view.measuredHeight)

        val height = view.measuredHeight

        // Ha feljön a következő mappa fejléce, az tolja ki a ragadós fejlécet.
        var offset = 0f
        val last = layoutManager.findLastVisibleItemPosition()
        for (i in (first + 1)..last) {
            if (!adapter.isHeader(i)) continue
            val child = layoutManager.findViewByPosition(i) ?: continue
            if (child.top < height) offset = (child.top - height).toFloat()
            break
        }

        canvas.save()
        canvas.translate(left.toFloat(), offset)
        view.draw(canvas)
        canvas.restore()
    }
}
