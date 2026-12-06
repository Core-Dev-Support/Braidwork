package com.naua_braidwork.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.core.app.NotificationCompat

/**
 * Постоянное уведомление клиента.
 *
 * Существует по двум причинам, и обе обязательные.
 *
 * Первая — Android с 8-й версии убивает фоновые процессы, и без foreground-сервиса
 * ядро перестаёт получать уведомления и отвечать на heartbeat. Пользователь увидит
 * уведомление и поймёт, что приложение работает.
 *
 * Вторая — на Android 10 и выше ОС запрещает читать буфер обмена в фоне даже
 * foreground-сервису (чтение разрешено только процессу с фокусом окна). Кнопка
 * «Отправить буфер» в этом уведомлении открывает прозрачную `ClipboardSyncActivity`,
 * мгновенно получает фокус, отправляет буфер и закрывается.
 *
 * Уведомление нельзя скрывать: это требование операционной системы, и обойти его
 * без accessibility-обхода, который запрещён политикой Play, нельзя.
 */
object ForegroundNotification {

    const val CHANNEL_ID = "braidwork_link"
    const val NOTIFICATION_ID = 1

    fun ensureChannel(context: Context) {
        // На Android 5 каналов нет, уведомление показывается как обычное.
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return

        val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (manager.getNotificationChannel(CHANNEL_ID) != null) return

        val channel = NotificationChannel(
            CHANNEL_ID,
            "Связь устройств",
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            description = "Постоянное уведомление нужно, чтобы связь работала в фоне"
            setShowBadge(false)
            enableVibration(false)
            setSound(null, null)
        }
        manager.createNotificationChannel(channel)
    }

    fun build(context: Context, deviceCount: Int, channelName: String?): Notification {
        val mainIntent = Intent(context, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val mainPendingIntent = PendingIntent.getActivity(
            context,
            1000,
            mainIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        val sendClipIntent = Intent(context, ClipboardSyncActivity::class.java).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        val sendClipPendingIntent = PendingIntent.getActivity(
            context,
            1001,
            sendClipIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        return NotificationCompat.Builder(context, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.stat_sys_upload_done)
            .setContentTitle("Braidwork")
            .setContentText(
                when {
                    deviceCount > 0 -> "Устройств в семье: $deviceCount"
                    channelName != null -> "Связь по каналу: $channelName"
                    else -> "Ожидание устройств"
                },
            )
            .setContentIntent(mainPendingIntent)
            .addAction(
                android.R.drawable.ic_menu_send,
                "Отправить буфер",
                sendClipPendingIntent,
            )
            .setOngoing(true)
            .setSilent(true)
            .setPriority(NotificationCompat.PRIORITY_LOW)
            .setShowWhen(false)
            .setCategory(NotificationCompat.CATEGORY_SERVICE)
            .build()
    }
}