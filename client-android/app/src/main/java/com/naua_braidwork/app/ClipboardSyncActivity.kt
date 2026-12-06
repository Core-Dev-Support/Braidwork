package com.naua_braidwork.app

import android.app.Activity
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.widget.Toast

/**
 * Прозрачный экран-однодневка для чтения буфера обмена на Android 10+.
 *
 * Система разрешает читать `ClipboardManager.primaryClip` только процессу,
 * окно которого находится в фокусе. Запуск этой прозрачной Activity по кнопке
 * из постоянного уведомления на мгновение даёт процессу фокус, читает буфер,
 * отправляет его подключённым устройствам и сразу закрывается без анимации.
 */
class ClipboardSyncActivity : Activity() {

    private var handled = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Handler(Looper.getMainLooper()).postDelayed({
            if (!isFinishing) {
                finish()
                @Suppress("DEPRECATION")
                overridePendingTransition(0, 0)
            }
        }, 2000L)
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (!hasFocus || handled) return
        handled = true
        window.decorView.post {
            val discovery = LinkService.поиск
            val error = if (discovery == null) {
                "Канал связи ещё не запущен"
            } else {
                discovery.syncClipboardFromSystem(force = true)
            }
            if (error != null) {
                Toast.makeText(applicationContext, error, Toast.LENGTH_SHORT).show()
            }
            finish()
            @Suppress("DEPRECATION")
            overridePendingTransition(0, 0)
        }
    }
}
