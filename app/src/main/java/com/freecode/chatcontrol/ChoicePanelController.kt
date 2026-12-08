package com.freecode.chatcontrol

import android.content.Intent
import android.graphics.Typeface
import android.net.Uri
import android.text.InputType
import android.text.TextUtils
import android.util.TypedValue
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import org.json.JSONArray
import org.json.JSONObject

/**
 * A chat alatt megjelenő panel, amellyel a számítógépen feltett kérdésre vagy
 * engedélykérésre a telefonról is lehet válaszolni.
 */
class ChoicePanelController(
    private val activity: AppCompatActivity,
    private val panel: View,
    private val scroll: MaxHeightScrollView,
    private val fieldsContainer: LinearLayout,
    private val badge: TextView,
    private val title: TextView,
    private val subtitle: TextView,
    private val note: TextView,
    private val reject: TextView,
    private val always: TextView,
    private val submit: TextView,
    private val more: TextView,
    private val onFormReply: (ChoiceForm, JSONObject) -> Unit,
    private val onFormCancel: (ChoiceForm) -> Unit,
    private val onPermissionReply: (PendingPermission, String) -> Unit
) {

    private var form: ChoiceForm? = null
    private var permission: PendingPermission? = null
    private var busy = false

    private val answers = HashMap<String, Any?>()
    private val fields = ArrayList<FieldView>()

    /** A panelen jelenleg látható űrlap azonosítója, vagy null. */
    val formId: String? get() = form?.id

    /** A panelen jelenleg látható engedélykérés azonosítója, vagy null. */
    val permissionId: String? get() = permission?.id

    val isEmpty: Boolean get() = form == null && permission == null

    init {
        scroll.maxHeightPx = maxOf(
            Markdown.dp(activity, 150),
            minOf(
                activity.resources.displayMetrics.heightPixels / 3,
                Markdown.dp(activity, 300)
            )
        )
        scroll.setOnScrollChangeListener { _, _, _, _, _ -> updateMoreHint() }

        reject.setOnClickListener {
            if (busy) return@setOnClickListener
            form?.let { onFormCancel(it) }
            permission?.let { onPermissionReply(it, "reject") }
        }
        always.setOnClickListener {
            if (busy) return@setOnClickListener
            permission?.let { onPermissionReply(it, "always") }
        }
        submit.setOnClickListener {
            if (busy) return@setOnClickListener
            form?.let { submitForm(it) }
            permission?.let { onPermissionReply(it, "once") }
        }
    }

    fun hide() {
        form = null
        permission = null
        busy = false
        fields.clear()
        answers.clear()
        fieldsContainer.removeAllViews()
        panel.visibility = View.GONE
        note.visibility = View.GONE
        more.visibility = View.GONE
    }

    fun beginBusy(label: String = "Küldés…") {
        beginBusy(label, submit)
    }

    fun beginCancelBusy() {
        beginBusy("Törlés…", reject)
    }

    fun beginRejectBusy() {
        beginBusy("Elutasítás…", reject)
    }

    private fun beginBusy(label: String, target: TextView) {
        busy = true
        target.text = label
        setEnabled(false)
    }

    fun showError(message: String) {
        busy = false
        setEnabled(true)
        resetLabels()
        note.visibility = View.VISIBLE
        note.setTextColor(activity.getColor(R.color.error))
        note.text = message
    }

    private fun resetLabels() {
        submit.text = if (form != null) "Válasz küldése" else "Egyszer"
        reject.text = if (form != null) "Mégsem" else "Elutasítás"
        always.text = "Mindig"
    }

    fun showForm(newForm: ChoiceForm) {
        form = newForm
        permission = null
        busy = false
        answers.clear()
        fields.clear()
        fieldsContainer.removeAllViews()

        panel.visibility = View.VISIBLE
        badge.text = "❓ Válasz szükséges"
        title.text = newForm.title.ifBlank { "Kérdés" }
        subtitle.visibility = View.GONE
        showNote(null)

        reject.visibility = View.VISIBLE
        reject.text = "Mégsem"
        reject.setTextColor(activity.getColor(R.color.text_secondary))
        reject.setBackgroundResource(R.drawable.bg_pill)
        always.visibility = View.GONE
        submit.visibility = View.VISIBLE
        submit.text = "Válasz küldése"
        submit.setBackgroundResource(R.drawable.bg_button_accent)
        submit.setTextColor(activity.getColor(R.color.bg))
        setEnabled(true)

        for (field in newForm.fields) {
            if (field.hidden) {
                field.defaultValue?.let { answers[field.key] = it }
                continue
            }
            val view = buildField(field)
            fields.add(view)
            fieldsContainer.addView(view.root)
        }
        updateConditions()
        scroll.post {
            scroll.scrollTo(0, 0)
            updateMoreHint()
        }
    }

    fun showPermission(newPermission: PendingPermission) {
        form = null
        permission = newPermission
        busy = false
        answers.clear()
        fields.clear()
        fieldsContainer.removeAllViews()

        panel.visibility = View.VISIBLE
        badge.text = "🔐 Engedély szükséges"
        title.text = permissionTitle(newPermission)
        subtitle.text = newPermission.message.ifBlank {
            "A Freecode a következő művelethez kér engedélyt. Te döntesz, folytathatja-e."
        }
        subtitle.visibility = View.VISIBLE
        showNote(null)

        reject.visibility = View.VISIBLE
        reject.text = "Elutasítás"
        reject.setTextColor(activity.getColor(R.color.error))
        reject.setBackgroundResource(R.drawable.bg_pill)
        always.visibility = if (newPermission.save.isNotEmpty()) View.VISIBLE else View.GONE
        always.text = "Mindig"
        submit.visibility = View.VISIBLE
        submit.text = "Egyszer"
        submit.setBackgroundResource(R.drawable.bg_button_accent)
        submit.setTextColor(activity.getColor(R.color.bg))
        setEnabled(true)

        if (newPermission.resources.isNotEmpty()) {
            val box = TextView(activity).apply {
                text = newPermission.resources.joinToString("\n") { "• $it" }
                typeface = Typeface.MONOSPACE
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f)
                setTextColor(activity.getColor(R.color.text_secondary))
                setBackgroundResource(R.drawable.bg_code)
                val pad = Markdown.dp(activity, 10)
                setPadding(pad, pad, pad, pad)
                maxLines = 6
                ellipsize = TextUtils.TruncateAt.END
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT
                ).apply { topMargin = Markdown.dp(activity, 10) }
            }
            fieldsContainer.addView(box)
        }
        scroll.post {
            scroll.scrollTo(0, 0)
            updateMoreHint()
        }
    }

    private fun updateMoreHint() {
        if (panel.visibility != View.VISIBLE) {
            more.visibility = View.GONE
            return
        }
        val child = scroll.getChildAt(0)
        val viewport = scroll.height - scroll.paddingTop - scroll.paddingBottom
        val remaining = if (child != null && viewport > 0) {
            child.height - viewport - scroll.scrollY
        } else {
            0
        }
        // Csak akkor jelezzük, ha érdemi tartalom van még lejjebb.
        more.visibility = if (remaining > viewport / 4) View.VISIBLE else View.GONE
    }

    private fun setEnabled(enabled: Boolean) {
        listOf(submit, reject, always).forEach { button ->
            button.isEnabled = enabled
            button.alpha = if (enabled) 1f else 0.5f
        }
    }

    private fun showNote(text: String?) {
        if (text.isNullOrBlank()) {
            note.visibility = View.GONE
        } else {
            note.visibility = View.VISIBLE
            note.setTextColor(activity.getColor(R.color.error))
            note.text = text
        }
    }

    private fun permissionTitle(request: PendingPermission): String {
        val action = request.action.substringBefore(':').lowercase()
        val label = when (action) {
            "bash", "shell" -> "Parancs futtatása"
            "edit" -> "Fájl módosítása"
            "write" -> "Fájl írása"
            "read" -> "Fájl olvasása"
            "webfetch", "fetch", "web" -> "Weboldal letöltése"
            "external_directory", "external" -> "Mappa elérése"
            "task", "agent" -> "Háttérfeladat indítása"
            else -> action.replace('_', ' ')
                .replaceFirstChar { if (it.isLowerCase()) it.titlecase() else it.toString() }
        }
        return "$label engedélyezése"
    }

    private fun buildField(field: ChoiceField): FieldView {
        val root = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = Markdown.dp(activity, 10) }
        }

        val label = TextView(activity).apply {
            text = buildString {
                append(field.title.ifBlank { field.key })
                if (field.required) append(" *")
            }
            setTextColor(activity.getColor(R.color.text_primary))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 13.5f)
            typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
        }
        root.addView(label)

        if (field.description.isNotBlank()) {
            root.addView(
                TextView(activity).apply {
                    text = field.description
                    setTextColor(activity.getColor(R.color.text_muted))
                    setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f)
                    setLineSpacing(Markdown.dp(activity, 1).toFloat(), 1f)
                    layoutParams = LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.WRAP_CONTENT
                    ).apply { topMargin = Markdown.dp(activity, 2) }
                }
            )
        }

        val errorView = TextView(activity).apply {
            setTextColor(activity.getColor(R.color.error))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f)
            visibility = View.GONE
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = Markdown.dp(activity, 4) }
        }

        val inputHolder = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = Markdown.dp(activity, 6) }
        }
        root.addView(inputHolder)
        root.addView(errorView)

        fun markDirty() {
            updateConditions()
        }

        val clearError = {
            errorView.visibility = View.GONE
            label.setTextColor(activity.getColor(R.color.text_primary))
        }
        val showError = { message: String ->
            errorView.text = message
            errorView.visibility = View.VISIBLE
            label.setTextColor(activity.getColor(R.color.error))
        }

        var getValue: () -> Any? = { null }
        when (field.type) {
            "boolean" -> {
                val two = boolOptions(field, inputHolder) { markDirty() }
                getValue = {
                    val value = two()
                    answers[field.key] = value
                    value
                }
            }

            "multiselect" -> {
                val multi = multiChoice(field, inputHolder) { markDirty() }
                getValue = {
                    val value = multi()
                    answers[field.key] = value
                    value
                }
            }

            "number", "integer" -> {
                val edit = numberInput(field, inputHolder) { markDirty() }
                getValue = {
                    val value = edit.text.toString().trim()
                    answers[field.key] = value
                    value
                }
            }

            "external" -> {
                val button = TextView(activity).apply {
                    text = "↗ Megnyitás"
                    setTextColor(activity.getColor(R.color.accent))
                    setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f)
                    setBackgroundResource(R.drawable.bg_pill)
                    isClickable = true
                    isFocusable = true
                    val h = Markdown.dp(activity, 8)
                    val w = Markdown.dp(activity, 14)
                    setPadding(w, h, w, h)
                    setOnClickListener {
                        if (field.url.isNotBlank()) {
                            runCatching {
                                activity.startActivity(
                                    Intent(Intent.ACTION_VIEW, Uri.parse(field.url))
                                )
                            }
                        }
                    }
                }
                inputHolder.addView(button)
                getValue = { null }
            }

            else -> {
                if (field.options.isNotEmpty()) {
                    val single = singleChoice(field, inputHolder) { markDirty() }
                    getValue = {
                        val value = single()
                        answers[field.key] = value
                        value
                    }
                } else {
                    val edit = textInput(field, inputHolder) { markDirty() }
                    getValue = {
                        val value = edit.text.toString().trim()
                        answers[field.key] = value
                        value
                    }
                }
            }
        }

        // Kezdeti érték rögzítése a feltételes mezők kiszámításához.
        answers[field.key] = getValue()

        return FieldView(field, root, getValue, clearError, showError)
    }

    private fun singleChoice(
        field: ChoiceField,
        holder: LinearLayout,
        onChange: () -> Unit
    ): () -> String? {
        val rows = ArrayList<OptionRow>()
        var selected: String? = field.defaultValue?.toString()

        for (option in field.options) {
            val row = optionRow(option, onClick = {
                selected = option.value
                refreshSingle(rows, selected)
                onChange()
            })
            rows.add(row)
            holder.addView(row.view)
        }
        refreshSingle(rows, selected)

        var customEdit: EditText? = null
        if (field.custom) {
            customEdit = EditText(activity).apply {
                hint = "Egyéb válasz…"
                setTextColor(activity.getColor(R.color.text_primary))
                setHintTextColor(activity.getColor(R.color.text_muted))
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
                setBackgroundResource(R.drawable.bg_composer)
                val h = Markdown.dp(activity, 9)
                val w = Markdown.dp(activity, 12)
                setPadding(w, h, w, h)
                inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT
                ).apply { topMargin = Markdown.dp(activity, 6) }
                addTextChangedListener(simpleWatcher(onChange))
            }
            holder.addView(customEdit)
        }

        return {
            val custom = customEdit?.text?.toString()?.trim().orEmpty()
            custom.ifBlank { selected }
        }
    }

    private fun multiChoice(
        field: ChoiceField,
        holder: LinearLayout,
        onChange: () -> Unit
    ): () -> Set<String> {
        val rows = ArrayList<OptionRow>()
        val selected = linkedSetOf<String>()
        when (val initial = field.defaultValue) {
            is JSONArray -> for (i in 0 until initial.length()) {
                initial.optString(i).takeIf { it.isNotBlank() }?.let(selected::add)
            }
            is Collection<*> -> initial.forEach { value -> value?.toString()?.let(selected::add) }
            is String -> if (initial.isNotBlank()) selected.add(initial)
        }

        for (option in field.options) {
            val row = optionRow(option, onClick = {
                if (!selected.remove(option.value)) selected.add(option.value)
                refreshMulti(rows, selected)
                onChange()
            })
            rows.add(row)
            holder.addView(row.view)
        }
        refreshMulti(rows, selected)

        var customEdit: EditText? = null
        if (field.custom) {
            customEdit = EditText(activity).apply {
                hint = "Egyéb, vesszővel elválasztva…"
                setTextColor(activity.getColor(R.color.text_primary))
                setHintTextColor(activity.getColor(R.color.text_muted))
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
                setBackgroundResource(R.drawable.bg_composer)
                val h = Markdown.dp(activity, 9)
                val w = Markdown.dp(activity, 12)
                setPadding(w, h, w, h)
                inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT
                ).apply { topMargin = Markdown.dp(activity, 6) }
                addTextChangedListener(simpleWatcher(onChange))
            }
            holder.addView(customEdit)
        }

        return {
            val result = linkedSetOf<String>()
            result.addAll(selected)
            customEdit?.text?.toString().orEmpty()
                .split(',', ';')
                .map { it.trim() }
                .filter { it.isNotEmpty() }
                .forEach(result::add)
            result
        }
    }

    private fun boolOptions(
        field: ChoiceField,
        holder: LinearLayout,
        onChange: () -> Unit
    ): () -> Boolean? {
        val rows = ArrayList<OptionRow>()
        val default = field.defaultValue
        var selected: Boolean? = when (default) {
            is Boolean -> default
            is String -> default.toBooleanStrictOrNull()
            else -> null
        }
        val options = listOf(ChoiceOption("true", "Igen", ""), ChoiceOption("false", "Nem", ""))
        for (option in options) {
            val row = optionRow(option, onClick = {
                selected = option.value == "true"
                refreshBoolean(rows, selected)
                onChange()
            })
            rows.add(row)
            holder.addView(row.view)
        }
        refreshBoolean(rows, selected)
        return { selected }
    }

    private fun textInput(
        field: ChoiceField,
        holder: LinearLayout,
        onChange: () -> Unit
    ): EditText = EditText(activity).apply {
        hint = field.placeholder.ifBlank { field.title.ifBlank { "Válasz" } }
        setText(field.defaultValue?.toString().orEmpty())
        setTextColor(activity.getColor(R.color.text_primary))
        setHintTextColor(activity.getColor(R.color.text_muted))
        setTextSize(TypedValue.COMPLEX_UNIT_SP, 13.5f)
        setBackgroundResource(R.drawable.bg_composer)
        val h = Markdown.dp(activity, 9)
        val w = Markdown.dp(activity, 12)
        setPadding(w, h, w, h)
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
        layoutParams = LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT,
            ViewGroup.LayoutParams.WRAP_CONTENT
        )
        addTextChangedListener(simpleWatcher(onChange))
        holder.addView(this)
    }

    private fun numberInput(
        field: ChoiceField,
        holder: LinearLayout,
        onChange: () -> Unit
    ): EditText = EditText(activity).apply {
        val bounds = buildString {
            if (field.minValue != null || field.maxValue != null) {
                append(" (")
                append(field.minValue?.let { formatNumber(it) } ?: "")
                append("–")
                append(field.maxValue?.let { formatNumber(it) } ?: "")
                append(")")
            }
        }
        hint = (field.placeholder.ifBlank { "Szám" }) + bounds
        setText(field.defaultValue?.toString().orEmpty())
        setTextColor(activity.getColor(R.color.text_primary))
        setHintTextColor(activity.getColor(R.color.text_muted))
        setTextSize(TypedValue.COMPLEX_UNIT_SP, 13.5f)
        setBackgroundResource(R.drawable.bg_composer)
        val h = Markdown.dp(activity, 9)
        val w = Markdown.dp(activity, 12)
        setPadding(w, h, w, h)
        inputType = if (field.type == "integer") {
            InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_FLAG_SIGNED
        } else {
            InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_FLAG_DECIMAL or
                InputType.TYPE_NUMBER_FLAG_SIGNED
        }
        layoutParams = LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT,
            ViewGroup.LayoutParams.WRAP_CONTENT
        )
        addTextChangedListener(simpleWatcher(onChange))
        holder.addView(this)
    }

    private fun optionRow(option: ChoiceOption, onClick: () -> Unit): OptionRow {
        val row = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            isClickable = true
            isFocusable = true
            setBackgroundResource(R.drawable.bg_option)
            val h = Markdown.dp(activity, 11)
            val w = Markdown.dp(activity, 13)
            setPadding(w, h, w, h)
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = Markdown.dp(activity, 5) }
            setOnClickListener { onClick() }
        }
        val label = TextView(activity).apply {
            text = option.label
            setTextColor(activity.getColor(R.color.text_primary))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 13.5f)
            typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
        }
        row.addView(label)

        if (option.description.isNotBlank()) {
            row.addView(
                TextView(activity).apply {
                    text = option.description
                    setTextColor(activity.getColor(R.color.text_muted))
                    setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f)
                    layoutParams = LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.WRAP_CONTENT
                    ).apply { topMargin = Markdown.dp(activity, 2) }
                }
            )
        }
        return OptionRow(option, row, label)
    }

    private fun refreshSingle(rows: List<OptionRow>, selected: String?) {
        for (row in rows) {
            val on = row.option.value == selected
            row.view.setBackgroundResource(if (on) R.drawable.bg_option_selected else R.drawable.bg_option)
            row.label.setTextColor(
                activity.getColor(if (on) R.color.accent else R.color.text_primary)
            )
        }
    }

    private fun refreshMulti(rows: List<OptionRow>, selected: Set<String>) {
        for (row in rows) {
            val on = selected.contains(row.option.value)
            row.view.setBackgroundResource(if (on) R.drawable.bg_option_selected else R.drawable.bg_option)
            row.label.text = (if (on) "☑  " else "☐  ") + row.option.label
            row.label.setTextColor(
                activity.getColor(if (on) R.color.accent else R.color.text_primary)
            )
        }
    }

    private fun refreshBoolean(rows: List<OptionRow>, selected: Boolean?) {
        for (row in rows) {
            val on = selected != null && (row.option.value == "true") == selected
            row.view.setBackgroundResource(if (on) R.drawable.bg_option_selected else R.drawable.bg_option)
            row.label.setTextColor(
                activity.getColor(if (on) R.color.accent else R.color.text_primary)
            )
        }
    }

    private fun updateConditions() {
        for (fieldView in fields) {
            answers[fieldView.field.key] = fieldView.getValue()
        }
        for (fieldView in fields) {
            val visible = fieldView.field.conditions.all { condition ->
                val current = answers[condition.key]
                when (condition.op) {
                    "neq" -> !matches(current, condition.value)
                    else -> matches(current, condition.value)
                }
            }
            fieldView.root.visibility = if (visible) View.VISIBLE else View.GONE
        }
        scroll.post { updateMoreHint() }
    }

    private fun matches(current: Any?, expected: Any?): Boolean {
        if (current == null || expected == null) return current == expected
        if (current is Number && expected is Number) {
            return current.toDouble() == expected.toDouble()
        }
        if (current is Boolean || expected is Boolean) {
            return current.toString() == expected.toString()
        }
        if (current is Collection<*>) {
            return current.any { item -> item?.toString() == expected.toString() }
        }
        return current.toString() == expected.toString()
    }

    private fun submitForm(currentForm: ChoiceForm) {
        val answer = JSONObject()
        var invalid = false
        var firstError: View? = null

        for (fieldView in fields) {
            if (fieldView.root.visibility != View.VISIBLE) continue
            val field = fieldView.field
            fieldView.clearError()
            val value = fieldView.getValue()

            val empty = when (value) {
                null -> true
                is String -> value.isBlank()
                is Collection<*> -> value.isEmpty()
                else -> false
            }
            if (field.required && empty && field.type != "external") {
                fieldView.showError("Add meg: ${field.title.ifBlank { field.key }}")
                if (firstError == null) firstError = fieldView.root
                invalid = true
                continue
            }
            if (empty || field.type == "external") continue

            when (field.type) {
                "number", "integer" -> {
                    val text = value.toString().trim()
                    if (field.type == "integer") {
                        val number = text.toIntOrNull()
                        if (number == null) {
                            fieldView.showError("Egész számot írj ide.")
                            if (firstError == null) firstError = fieldView.root
                            invalid = true
                            continue
                        }
                        if (field.minValue != null && number < field.minValue) {
                            fieldView.showError("Legalább ${formatNumber(field.minValue)} legyen.")
                            if (firstError == null) firstError = fieldView.root
                            invalid = true
                            continue
                        }
                        if (field.maxValue != null && number > field.maxValue) {
                            fieldView.showError("Legfeljebb ${formatNumber(field.maxValue)} legyen.")
                            if (firstError == null) firstError = fieldView.root
                            invalid = true
                            continue
                        }
                        answer.put(field.key, number)
                    } else {
                        val number = text.toDoubleOrNull()
                        if (number == null) {
                            fieldView.showError("Számot írj ide.")
                            if (firstError == null) firstError = fieldView.root
                            invalid = true
                            continue
                        }
                        if (field.minValue != null && number < field.minValue) {
                            fieldView.showError("Legalább ${formatNumber(field.minValue)} legyen.")
                            if (firstError == null) firstError = fieldView.root
                            invalid = true
                            continue
                        }
                        if (field.maxValue != null && number > field.maxValue) {
                            fieldView.showError("Legfeljebb ${formatNumber(field.maxValue)} legyen.")
                            if (firstError == null) firstError = fieldView.root
                            invalid = true
                            continue
                        }
                        answer.put(field.key, number)
                    }
                }

                "multiselect" -> {
                    val array = JSONArray()
                    @Suppress("UNCHECKED_CAST")
                    (value as Set<String>).forEach(array::put)
                    answer.put(field.key, array)
                }

                "boolean" -> answer.put(field.key, value as Boolean)

                else -> answer.put(field.key, value.toString())
            }
        }

        if (invalid) {
            note.visibility = View.VISIBLE
            note.setTextColor(activity.getColor(R.color.error))
            note.text = "Töltsd ki a megjelölt mezőket."
            firstError?.let { scroll.requestChildFocus(it, it) }
            return
        }
        onFormReply(currentForm, answer)
    }

    private fun simpleWatcher(onChange: () -> Unit) = object : android.text.TextWatcher {
        override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) = Unit
        override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) = Unit
        override fun afterTextChanged(s: android.text.Editable?) = onChange()
    }

    private fun formatNumber(value: Double): String =
        if (value == value.toLong().toDouble()) value.toLong().toString()
        else value.toString()

    private class FieldView(
        val field: ChoiceField,
        val root: LinearLayout,
        val getValue: () -> Any?,
        val clearError: () -> Unit,
        val showError: (String) -> Unit
    )

    private class OptionRow(
        val option: ChoiceOption,
        val view: LinearLayout,
        val label: TextView
    )
}
