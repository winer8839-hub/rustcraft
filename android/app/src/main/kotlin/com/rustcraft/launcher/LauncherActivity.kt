package com.rustcraft.launcher

import android.app.Activity
import android.app.NativeActivity
import android.content.Intent
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import java.io.File

/** Лаунчер: PLAY запускает Rust-движок (в отдельном процессе), ВЫХОД закрывает приложение. */
class LauncherActivity : Activity() {

    private lateinit var report: TextView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or
            View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY or View.SYSTEM_UI_FLAG_FULLSCREEN

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            setBackgroundColor(Color.rgb(14, 14, 18))
        }

        root.addView(TextView(this).apply {
            text = "RUSTCRAFT"
            textSize = 40f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            setTextColor(Color.WHITE)
            gravity = Gravity.CENTER
            letterSpacing = 0.15f
        })
        root.addView(TextView(this).apply {
            text = "версия ${versionName()}"
            textSize = 14f
            setTextColor(Color.rgb(140, 140, 155))
            gravity = Gravity.CENTER
            setPadding(0, 8, 0, 48)
        })

        root.addView(makeButton("PLAY", Color.rgb(76, 175, 80), 280, 72, 22f) {
            startActivity(Intent(this, NativeActivity::class.java))
        })
        root.addView(makeButton("ВЫХОД", Color.rgb(40, 40, 48), 280, 56, 16f) { finishAffinity() })

        report = TextView(this).apply {
            textSize = 11f
            setTextIsSelectable(true)
            setPadding(40, 24, 40, 24)
        }
        root.addView(report)

        setContentView(ScrollView(this).apply {
            isFillViewport = true
            setBackgroundColor(Color.rgb(14, 14, 18))
            addView(root)
        })
    }

    override fun onResume() {
        super.onResume()
        refreshReport()
    }

    /** Показывает ошибку и последние строки диагностики прошлого запуска игры. */
    private fun refreshReport() {
        val crash = File(filesDir, "crash.log").takeIf { it.exists() }?.readText()
        val info = File(filesDir, "info.log").takeIf { it.exists() }?.readText()
        if (crash == null && info == null) {
            report.visibility = View.GONE
            return
        }
        report.visibility = View.VISIBLE
        report.setTextColor(if (crash != null) Color.rgb(255, 140, 120) else Color.rgb(140, 140, 155))
        report.text = buildString {
            if (crash != null) append("ОШИБКА ПРОШЛОГО ЗАПУСКА:\n").append(crash.take(1500)).append("\n\n")
            if (info != null) {
                append("Диагностика (последние строки):\n")
                append(info.lines().filter { it.isNotBlank() }.takeLast(18).joinToString("\n"))
            }
        }
    }

    private fun versionName(): String =
        packageManager.getPackageInfo(packageName, 0).versionName ?: "?"

    private fun makeButton(label: String, color: Int, wDp: Int, hDp: Int, sp: Float, onClick: () -> Unit): Button {
        val d = resources.displayMetrics.density
        return Button(this).apply {
            text = label
            textSize = sp
            setTextColor(Color.WHITE)
            isAllCaps = false
            background = GradientDrawable().apply {
                setColor(color)
                cornerRadius = 20f * d
            }
            layoutParams = LinearLayout.LayoutParams((wDp * d).toInt(), (hDp * d).toInt()).apply {
                topMargin = (12 * d).toInt()
            }
            setOnClickListener { onClick() }
        }
    }
}
