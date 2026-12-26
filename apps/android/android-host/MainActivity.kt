package net.flxzt.rnote.egui

import android.view.MotionEvent
import com.google.androidgamesdk.GameActivity
import kotlin.math.cos
import kotlin.math.sin

/**
 * Minimal GameActivity host forwarding S-Pen / USI stylus MotionEvents (including historical
 * high-rate samples, pressure, and tilt) into `librnote_egui_android.so`.
 */
class MainActivity : GameActivity() {
    companion object {
        init {
            System.loadLibrary("rnote_egui_android")
        }

        @JvmStatic
        external fun nativePushStylusSample(
            phase: Byte,
            x: Float,
            y: Float,
            pressure: Float,
            tiltX: Float,
            tiltY: Float,
            timestampS: Double,
        )
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        val action = event.actionMasked
        val idx = event.actionIndex
        if (event.getToolType(idx) == MotionEvent.TOOL_TYPE_STYLUS) {
            val phase: Byte = when (action) {
                MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> 0
                MotionEvent.ACTION_MOVE -> 1
                MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> 2
                else -> 3
            }
            if (phase == 1.toByte()) {
                for (h in 0 until event.historySize) {
                    forwardSample(
                        phase,
                        event.getHistoricalX(idx, h),
                        event.getHistoricalY(idx, h),
                        event.getHistoricalPressure(idx, h),
                        event.getHistoricalAxisValue(MotionEvent.AXIS_TILT, idx, h),
                        event.getHistoricalOrientation(idx, h),
                        event.getHistoricalEventTime(h) / 1000.0,
                    )
                }
            }
            forwardSample(
                phase,
                event.getX(idx),
                event.getY(idx),
                event.getPressure(idx),
                event.getAxisValue(MotionEvent.AXIS_TILT, idx),
                event.getOrientation(idx),
                event.eventTime / 1000.0,
            )
        }
        return super.onTouchEvent(event)
    }

    private fun forwardSample(
        phase: Byte,
        x: Float,
        y: Float,
        pressure: Float,
        tiltRad: Float,
        orientationRad: Float,
        timestampS: Double,
    ) {
        val tiltX = (sin(tiltRad.toDouble()) * cos(orientationRad.toDouble())).toFloat()
        val tiltY = (sin(tiltRad.toDouble()) * sin(orientationRad.toDouble())).toFloat()
        nativePushStylusSample(phase, x, y, pressure, tiltX, tiltY, timestampS)
    }
}
