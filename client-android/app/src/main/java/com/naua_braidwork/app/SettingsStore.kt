package com.naua_braidwork.app

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.naua_braidwork.app.ui.theme.ThemeChoice

/**
 * Постоянные настройки приложения.
 *
 * Хранилище самое простое из возможных: `SharedPreferences`. Данных мало, они
 * пишутся редко, а лишняя зависимость в приложении, которое собирается только
 * на CI, стоила бы дороже двадцати строк кода.
 *
 * Значения отдаются Compose как состояние, а не читаются по месту: иначе
 * экран «Внешний вид» показал бы старое значение до перерисовки, и переключатель
 * выглядел бы сломанным.
 *
 * Отдельный объект, а не расширение `Context`, потому что он же и переживает
 * перезапуск Activity: хранить настройку в композитной функцииActivity значит
 * терять её при каждом пересоздании.
 */
class SettingsStore private constructor(context: Context) {

    private val prefs = context.applicationContext
        .getSharedPreferences("braidwork", Context.MODE_PRIVATE)

    /** Выбранная тема. Читается один раз и дальше живёт в состоянии. */
    var theme: ThemeChoice by mutableStateOf(ThemeChoice.from(prefs.getString(KEY_THEME, null)))
        private set

    /** Показывалось ли приветствие. */
    var welcomeSeen: Boolean by mutableStateOf(prefs.getBoolean(KEY_WELCOME, false))
        private set

    /** Отправка уведомлений на другие устройства. */
    var notifsSendEnabled: Boolean by mutableStateOf(prefs.getBoolean(KEY_NOTIFS_SEND, true))
        private set

    /** Приём уведомлений с других устройств. */
    var notifsRecvEnabled: Boolean by mutableStateOf(prefs.getBoolean(KEY_NOTIFS_RECV, true))
        private set

    /** Автоматическая отправка буфера обмена при копировании. */
    var clipboardAutoSync: Boolean by mutableStateOf(prefs.getBoolean(KEY_CB_AUTO, false))
        private set

    /** Передавать обычный текст из буфера обмена. */
    var clipboardSendText: Boolean by mutableStateOf(prefs.getBoolean(KEY_CB_TEXT, true))
        private set

    /** Передавать ссылки из буфера обмена. */
    var clipboardSendLinks: Boolean by mutableStateOf(prefs.getBoolean(KEY_CB_LINKS, true))
        private set

    /** Пропускать чувствительные данные (менеджеры паролей). */
    var clipboardSkipPasswords: Boolean by mutableStateOf(prefs.getBoolean(KEY_CB_PW, true))
        private set

    /** Скрывать текст в истории буфера обмена. */
    var clipboardHideHistory: Boolean by mutableStateOf(prefs.getBoolean(KEY_CB_HIDE, false))
        private set

    /** Лимит записей истории буфера обмена. */
    var clipboardHistoryLimit: Int by mutableStateOf(prefs.getInt(KEY_CB_HISTORY_LIMIT, 20))
        private set

    // Имя не `setTheme`: закрытый сеттер свойства `theme` компилируется в
    // метод с таким же именем, и Kotlin увидит в файле два одинаковых метода.
    fun chooseTheme(value: ThemeChoice) {
        theme = value
        prefs.edit().putString(KEY_THEME, value.title).apply()
    }

    fun markWelcomeSeen() {
        welcomeSeen = true
        prefs.edit().putBoolean(KEY_WELCOME, true).apply()
    }

    fun setNotifsSend(value: Boolean) {
        notifsSendEnabled = value
        prefs.edit().putBoolean(KEY_NOTIFS_SEND, value).apply()
    }

    fun setNotifsRecv(value: Boolean) {
        notifsRecvEnabled = value
        prefs.edit().putBoolean(KEY_NOTIFS_RECV, value).apply()
    }

    fun updateClipboardAutoSync(value: Boolean) {
        clipboardAutoSync = value
        prefs.edit().putBoolean(KEY_CB_AUTO, value).apply()
    }

    fun updateClipboardSendText(value: Boolean) {
        clipboardSendText = value
        prefs.edit().putBoolean(KEY_CB_TEXT, value).apply()
    }

    fun updateClipboardSendLinks(value: Boolean) {
        clipboardSendLinks = value
        prefs.edit().putBoolean(KEY_CB_LINKS, value).apply()
    }

    fun updateClipboardSkipPasswords(value: Boolean) {
        clipboardSkipPasswords = value
        prefs.edit().putBoolean(KEY_CB_PW, value).apply()
    }

    fun updateClipboardHideHistory(value: Boolean) {
        clipboardHideHistory = value
        prefs.edit().putBoolean(KEY_CB_HIDE, value).apply()
    }

    fun updateClipboardHistoryLimit(value: Int) {
        clipboardHistoryLimit = value
        prefs.edit().putInt(KEY_CB_HISTORY_LIMIT, value).apply()
    }

    companion object {
        private const val KEY_THEME = "theme"
        private const val KEY_WELCOME = "welcome_seen"
        private const val KEY_NOTIFS_SEND = "notifs_send"
        private const val KEY_NOTIFS_RECV = "notifs_recv"
        private const val KEY_CB_AUTO = "cb_on"
        private const val KEY_CB_TEXT = "cb_t_text"
        private const val KEY_CB_LINKS = "cb_t_link"
        private const val KEY_CB_PW = "cb_pw"
        private const val KEY_CB_HIDE = "cb_hide"
        private const val KEY_CB_HISTORY_LIMIT = "cb_history_limit"

        @Volatile
        private var instance: SettingsStore? = null

        /**
         * Единственный экземпляр на процесс.
         *
         * Отдельный вызов на каждый экран означал бы, что у каждого экрана своя
         * копия настроек, и переключатель на одном экране не влиял бы на другой.
         */
        fun get(context: Context): SettingsStore =
            instance ?: synchronized(this) {
                instance ?: SettingsStore(context).also { instance = it }
            }
    }
}
