package com.freecode.chatcontrol

import org.json.JSONArray
import org.json.JSONObject

/** Egy választható lehetőség az űrlapon. */
data class ChoiceOption(
    val value: String,
    val label: String,
    val description: String
)

/** Feltétel, amelytől egy űrlapmező megjelenése függ. */
data class FieldCondition(
    val key: String,
    val op: String,
    val value: Any?
)

/** A számítógép által feltett kérdés egy mezője. */
data class ChoiceField(
    val key: String,
    val title: String,
    val description: String,
    val type: String,
    val required: Boolean,
    val hidden: Boolean,
    val placeholder: String,
    val url: String,
    val options: List<ChoiceOption>,
    val custom: Boolean,
    val defaultValue: Any?,
    val minValue: Double?,
    val maxValue: Double?,
    val conditions: List<FieldCondition>
)

/** Válaszra váró kérdés (az OpenCode „question” eszköze ilyet küld). */
data class ChoiceForm(
    val id: String,
    val title: String,
    val fields: List<ChoiceField>
)

/** Válaszra váró engedélykérés egy eszközhíváshoz. */
data class PendingPermission(
    val id: String,
    val action: String,
    val resources: List<String>,
    val save: List<String>,
    val message: String
)

object ChoiceParser {

    fun parseForms(body: JSONObject): List<ChoiceForm> {
        val data = body.optJSONArray("data") ?: return emptyList()
        val forms = ArrayList<ChoiceForm>(data.length())
        for (i in 0 until data.length()) {
            val obj = data.optJSONObject(i) ?: continue
            val id = obj.optString("id")
            if (id.isBlank()) continue
            forms.add(
                ChoiceForm(
                    id = id,
                    title = obj.optString("title"),
                    fields = parseFields(obj.optJSONArray("fields"))
                )
            )
        }
        return forms
    }

    fun parsePermissions(body: JSONObject): List<PendingPermission> {
        val data = body.optJSONArray("data") ?: return emptyList()
        val result = ArrayList<PendingPermission>(data.length())
        for (i in 0 until data.length()) {
            val obj = data.optJSONObject(i) ?: continue
            val id = obj.optString("id")
            if (id.isBlank()) continue
            result.add(
                PendingPermission(
                    id = id,
                    action = obj.optString("action"),
                    resources = parseStringList(obj.optJSONArray("resources")),
                    save = parseStringList(obj.optJSONArray("save")),
                    message = obj.optString("message")
                )
            )
        }
        return result
    }

    private fun parseFields(array: JSONArray?): List<ChoiceField> {
        if (array == null) return emptyList()
        val fields = ArrayList<ChoiceField>(array.length())
        for (i in 0 until array.length()) {
            val obj = array.optJSONObject(i) ?: continue
            val key = obj.optString("key")
            if (key.isBlank()) continue

            val options = ArrayList<ChoiceOption>()
            val optionArray = obj.optJSONArray("options")
            if (optionArray != null) {
                for (o in 0 until optionArray.length()) {
                    val opt = optionArray.optJSONObject(o) ?: continue
                    val value = opt.optString("value")
                    if (value.isBlank()) continue
                    options.add(
                        ChoiceOption(
                            value = value,
                            label = opt.optString("label").ifBlank { value },
                            description = opt.optString("description")
                        )
                    )
                }
            }

            val conditions = ArrayList<FieldCondition>()
            val whenArray = obj.optJSONArray("when")
            if (whenArray != null) {
                for (c in 0 until whenArray.length()) {
                    val cond = whenArray.optJSONObject(c) ?: continue
                    val condKey = cond.optString("key")
                    if (condKey.isBlank()) continue
                    conditions.add(
                        FieldCondition(
                            key = condKey,
                            op = cond.optString("op", "eq"),
                            value = raw(cond, "value")
                        )
                    )
                }
            }

            fields.add(
                ChoiceField(
                    key = key,
                    title = obj.optString("title"),
                    description = obj.optString("description"),
                    type = obj.optString("type", "string"),
                    required = obj.optBoolean("required", false),
                    hidden = obj.optBoolean("hidden", false),
                    placeholder = obj.optString("placeholder"),
                    url = obj.optString("url"),
                    options = options,
                    custom = obj.optBoolean("custom", false),
                    defaultValue = raw(obj, "default"),
                    minValue = number(obj, "minimum") ?: number(obj, "min"),
                    maxValue = number(obj, "maximum") ?: number(obj, "max"),
                    conditions = conditions
                )
            )
        }
        return fields
    }

    private fun parseStringList(array: JSONArray?): List<String> {
        if (array == null) return emptyList()
        val list = ArrayList<String>(array.length())
        for (i in 0 until array.length()) {
            val value = array.optString(i)
            if (value.isNotBlank()) list.add(value)
        }
        return list
    }

    private fun raw(obj: JSONObject, key: String): Any? {
        if (!obj.has(key)) return null
        val value = obj.opt(key) ?: return null
        return if (value == JSONObject.NULL) null else value
    }

    private fun number(obj: JSONObject, key: String): Double? {
        if (!obj.has(key)) return null
        return when (val value = obj.opt(key)) {
            is Number -> value.toDouble()
            is String -> value.toDoubleOrNull()
            else -> null
        }
    }
}
