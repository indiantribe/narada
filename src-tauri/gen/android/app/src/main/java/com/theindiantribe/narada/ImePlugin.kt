package com.theindiantribe.narada

import android.app.Activity
import android.content.Context
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.provider.Settings
import android.view.inputmethod.InputMethodManager
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

// Narada's one piece of Android-native code. It answers a single question:
// which keyboards (input methods) are installed, and what has each one
// *asked for* permission to do — read straight from the package manager.
//
// SCOPE: this only READS metadata (the IME list + each package's declared
// permissions). It never registers an InputMethodService, never reads a
// key event, never touches the text a keyboard produces. A keyboard's
// actual keystroke stream is not accessible from here and this class makes
// no attempt to reach it.
@TauriPlugin
class ImePlugin(private val activity: Activity) : Plugin(activity) {

    // Permission suffixes worth surfacing to the user — the ones that speak
    // to "can this keyboard phone home / see more than it needs".
    private val notableSuffixes = listOf(
        "INTERNET", "ACCESS_NETWORK_STATE", "ACCESS_WIFI_STATE",
        "RECORD_AUDIO", "READ_CONTACTS", "GET_ACCOUNTS", "READ_EXTERNAL_STORAGE",
        "QUERY_ALL_PACKAGES", "FOREGROUND_SERVICE", "POST_NOTIFICATIONS",
        "READ_CLIPBOARD", "SYSTEM_ALERT_WINDOW"
    )

    @Command
    fun getKeyboards(invoke: Invoke) {
        val imm = activity.getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager
        val pm = activity.packageManager

        val currentId: String = Settings.Secure.getString(
            activity.contentResolver, Settings.Secure.DEFAULT_INPUT_METHOD
        ) ?: ""
        val enabledIds: Set<String> = imm.enabledInputMethodList.map { it.id }.toSet()

        val keyboards = JSArray()
        for (imi in imm.inputMethodList) {
            val pkg = imi.packageName

            val requested: Array<String> = try {
                pm.getPackageInfo(pkg, PackageManager.GET_PERMISSIONS).requestedPermissions
                    ?: emptyArray()
            } catch (e: Exception) {
                emptyArray()
            }

            val notable = JSArray()
            requested
                .map { it.removePrefix("android.permission.") }
                .filter { perm -> notableSuffixes.any { perm.endsWith(it) } }
                .distinct()
                .sorted()
                .forEach { notable.put(it) }

            val isSystem = try {
                (pm.getApplicationInfo(pkg, 0).flags and ApplicationInfo.FLAG_SYSTEM) != 0
            } catch (e: Exception) {
                false
            }

            val obj = JSObject()
            obj.put("id", imi.id)
            obj.put("package", pkg)
            obj.put("label", imi.loadLabel(pm).toString())
            obj.put("isCurrent", imi.id == currentId)
            obj.put("isEnabled", enabledIds.contains(imi.id))
            obj.put("isSystem", isSystem)
            obj.put("hasInternet", requested.contains("android.permission.INTERNET"))
            obj.put("permissionCount", requested.size)
            obj.put("notablePermissions", notable)
            keyboards.put(obj)
        }

        val ret = JSObject()
        ret.put("keyboards", keyboards)
        invoke.resolve(ret)
    }
}
