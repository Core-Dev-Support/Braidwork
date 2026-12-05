package com.naua_braidwork.app

import android.app.Notification
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification

/**
 * Пересылка уведомлений с телефона на другие устройства семьи.
 *
 * Механизм тот же, что в Phone Link: уведомление читается штатным API системы
 * и отправляется по локальной сети. Содержимое чужих переписок не вытаскивается
 * из баз приложений — доступ к ним ОС не даёт, и обходить это нельзя.
 *
 * Сервис включается пользователем вручную в настройках, автоматически
 * включить его нельзя.
 */
class NotificationRelayService : NotificationListenerService() {

    override fun onNotificationPosted(sbn: StatusBarNotification?) {
        val statusBarNotif = sbn ?: return
        if (statusBarNotif.packageName == packageName) return
        val notif = statusBarNotif.notification ?: return
        if ((notif.flags and Notification.FLAG_ONGOING_EVENT) != 0) return
        if ((notif.flags and Notification.FLAG_GROUP_SUMMARY) != 0) return

        val extras = notif.extras
        val title = extras?.getCharSequence(Notification.EXTRA_TITLE)?.toString()?.trim().orEmpty()
        val text = (extras?.getCharSequence(Notification.EXTRA_BIG_TEXT)
            ?: extras?.getCharSequence(Notification.EXTRA_TEXT))
            ?.toString()?.trim().orEmpty()
        if (title.isEmpty() && text.isEmpty()) return

        LinkService.поиск?.broadcastNotificationPost(
            key = statusBarNotif.key.orEmpty(),
            packageName = statusBarNotif.packageName.orEmpty(),
            title = title,
            body = text,
            postedMs = statusBarNotif.postTime,
        )
    }

    override fun onNotificationRemoved(sbn: StatusBarNotification?) {
        val statusBarNotif = sbn ?: return
        if (statusBarNotif.packageName == packageName) return
        val key = statusBarNotif.key.orEmpty()
        if (key.isEmpty()) return
        LinkService.поиск?.broadcastNotificationDismiss(key)
    }

    override fun onListenerConnected() {
        connected = true
    }

    override fun onListenerDisconnected() {
        connected = false
    }

    companion object {
        @Volatile
        var connected: Boolean = false
    }
}