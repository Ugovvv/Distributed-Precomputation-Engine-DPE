package org.dce.node

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Intent
import android.os.IBinder
import java.io.File
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

class NodeService : Service() {
    companion object { const val EXTRA_TOKEN = "token"; const val EXTRA_PASSWORD = "password" }
    private val active = AtomicBoolean(false)
    private var server: DceTlsServer? = null
    private val worker = Executors.newSingleThreadExecutor()
    override fun onStartCommand(intent: Intent?, flags: Int, id: Int): Int {
        val token = intent?.getStringExtra(EXTRA_TOKEN).orEmpty()
        val password = intent?.getStringExtra(EXTRA_PASSWORD).orEmpty()
        val channel = NotificationChannel("dce-node", "DCE Node", NotificationManager.IMPORTANCE_LOW)
        getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
        startForeground(1, android.app.Notification.Builder(this, "dce-node").setContentTitle("DCE Node Agent active").setContentText("TLS node on USB/Wi-Fi port 4711").setSmallIcon(android.R.drawable.stat_sys_upload).build())
        if (active.compareAndSet(false, true)) worker.execute {
            try { server = DceTlsServer(4711, token, File(filesDir, "node.p12"), password.toCharArray(), { CapabilityProbe.collect(this) }, active); server!!.run() }
            catch (e: Exception) { android.util.Log.e("DCE", "Node stopped: ${e.message}"); stopSelf() }
        }
        return START_NOT_STICKY
    }
    override fun onDestroy() { server?.close(); worker.shutdownNow(); super.onDestroy() }
    override fun onBind(intent: Intent?): IBinder? = null
}
