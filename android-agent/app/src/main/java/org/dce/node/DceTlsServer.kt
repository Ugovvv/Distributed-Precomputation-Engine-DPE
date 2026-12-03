package org.dce.node

import java.io.BufferedReader
import java.io.File
import java.io.FileInputStream
import java.io.InputStreamReader
import java.io.OutputStreamWriter
import java.security.KeyStore
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.UUID
import java.util.concurrent.atomic.AtomicBoolean
import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec
import javax.net.ssl.KeyManagerFactory
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLServerSocket
import javax.net.ssl.SSLSocket

/** TLS 1.3 server implementing the same DCE1 HELLO/AUTH/CAPABILITIES/BENCH protocol as dpe. */
class DceTlsServer(
    private val port: Int,
    private val pairToken: String,
    private val pkcs12: File,
    private val password: CharArray,
    private val manifest: () -> CapabilityManifest,
    private val active: AtomicBoolean
) {
    @Volatile private var socket: SSLServerSocket? = null

    fun run() {
        require(pairToken.length >= 16) { "pairing token must be at least 16 characters" }
        require(pkcs12.isFile) { "PKCS#12 node certificate is unavailable: ${pkcs12.path}" }
        val keys = KeyStore.getInstance("PKCS12").apply { FileInputStream(pkcs12).use { load(it, password) } }
        val managers = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm()).apply { init(keys, password) }
        val context = SSLContext.getInstance("TLSv1.3").apply { init(managers.keyManagers, null, SecureRandom()) }
        socket = (context.serverSocketFactory.createServerSocket(port) as SSLServerSocket).apply { enabledProtocols = arrayOf("TLSv1.3"); soTimeout = 1_000 }
        while (active.get()) try { handle(socket!!.accept() as SSLSocket) } catch (_: java.net.SocketTimeoutException) { }
    }

    fun close() { active.set(false); socket?.close() }

    private fun handle(client: SSLSocket) = client.use { tls ->
        tls.soTimeout = 15_000; tls.enabledProtocols = arrayOf("TLSv1.3"); tls.startHandshake()
        val input = BufferedReader(InputStreamReader(tls.inputStream, Charsets.UTF_8))
        val output = OutputStreamWriter(tls.outputStream, Charsets.UTF_8)
        fun send(value: String) { output.write("$value\n"); output.flush() }
        if (input.readLine() != "DCE1 HELLO") return
        val challenge = UUID.randomUUID().toString(); send("CHALLENGE $challenge")
        val supplied = input.readLine()?.removePrefix("AUTH ") ?: ""
        if (!MessageDigest.isEqual(supplied.toByteArray(), hmac(challenge).toByteArray())) { send("ERR authentication"); return }
        send("OK android-cpu-cpp20")
        when (val command = input.readLine() ?: return) {
            "CAPABILITIES" -> send("CAPS ${manifest().wire()}")
            else -> {
                val parts = command.split(" ")
                if (parts.size != 3 || parts[0] != "BENCH") { send("ERR unsupported-request"); return }
                val elements = parts[1].toLongOrNull(); val rounds = parts[2].toIntOrNull()
                if (elements == null || rounds == null || !NativeBridge.nativeTaskIsValid(elements, rounds)) { send("ERR invalid-benchmark"); return }
                val started = System.nanoTime(); val checksum = NativeBridge.nativeVectorFma(elements, rounds)
                send("RESULT %.6f %d".format(java.util.Locale.US, checksum, (System.nanoTime() - started) / 1_000))
            }
        }
    }

    private fun hmac(challenge: String): String {
        val mac = Mac.getInstance("HmacSHA256"); mac.init(SecretKeySpec(pairToken.toByteArray(Charsets.UTF_8), "HmacSHA256"))
        return mac.doFinal(challenge.toByteArray(Charsets.UTF_8)).joinToString("") { "%02x".format(it) }
    }
}
