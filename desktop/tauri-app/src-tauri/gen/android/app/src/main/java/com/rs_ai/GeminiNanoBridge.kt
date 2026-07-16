package com.rs_ai

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.Base64
import com.google.mlkit.genai.prompt.GenAI
import com.google.mlkit.genai.prompt.GenerateContentRequest
import com.google.mlkit.genai.prompt.GenerationConfig
import com.google.mlkit.genai.prompt.ImagePart
import com.google.mlkit.genai.prompt.TextPart
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

object GeminiNanoBridge {

    @JvmStatic
    fun generate(requestJson: String): String {
        val request = JSONObject(requestJson)

        val genConfig = GenerationConfig().apply {
            val cfg = request.optJSONObject("config")
            if (cfg != null) {
                if (cfg.has("temperature")) {
                    temperature = cfg.getDouble("temperature").toFloat()
                }
                if (cfg.has("candidate_count")) {
                    candidateCount = cfg.getInt("candidate_count")
                }
                if (cfg.has("max_output_tokens")) {
                    maxOutputTokens = cfg.getInt("max_output_tokens")
                }
            }
        }

        val partsArray: JSONArray = request.optJSONArray("parts") ?: JSONArray()
        val contentParts = mutableListOf<Any>()

        for (i in 0 until partsArray.length()) {
            val part = partsArray.getJSONObject(i)
            when {
                part.has("text") -> {
                    contentParts.add(TextPart(part.getString("text")))
                }
                part.has("base64") -> {
                    val base64 = part.getString("base64")
                    val mimeType = part.optString("mime_type", "image/jpeg")
                    val bytes = Base64.decode(base64, Base64.DEFAULT)
                    val bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.size)
                    if (bitmap != null) {
                        contentParts.add(ImagePart(bitmap, mimeType))
                    }
                }
            }
        }

        val contentRequest = GenerateContentRequest(
            parts = contentParts,
            config = genConfig
        )

        val latch = CountDownLatch(1)
        var resultText = ""
        var errorText: String? = null

        GenAI.getClient().generateContent(contentRequest)
            .addOnSuccessListener { response ->
                resultText = response.text ?: ""
                latch.countDown()
            }
            .addOnFailureListener { exception ->
                errorText = exception.message ?: "Unknown error in ML Kit API"
                latch.countDown()
            }

        val finished = latch.await(30, TimeUnit.SECONDS)

        if (!finished) {
            throw RuntimeException("ML Kit generateContent timed out after 30s")
        }

        if (errorText != null) {
            throw RuntimeException(errorText)
        }

        return JSONObject().apply {
            put("text", resultText)
        }.toString()
    }
}
