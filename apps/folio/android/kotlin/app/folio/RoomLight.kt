package app.folio

import android.content.Context
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import java.io.File
import kotlin.math.abs
import kotlin.math.roundToInt

/** Writes the light in the room down for the settings log (DoD R2), only while a book is open. */
class RoomLight(context: Context) : SensorEventListener {
    private val sensors = context.getSystemService(SensorManager::class.java)
    private val sensor = sensors.getDefaultSensor(Sensor.TYPE_LIGHT)
    private val file = File(context.cacheDir, "folio_light")
    private var on = false
    private var last = -1

    fun watch(reading: Boolean) {
        if (reading == on || sensor == null) return
        on = reading
        if (reading) {
            sensors.registerListener(this, sensor, EVERY_US, HOLD_US)
        } else {
            sensors.unregisterListener(this)
        }
    }

    override fun onSensorChanged(event: SensorEvent) {
        val lux = event.values[0].roundToInt()
        // A file a second would be waste; a fifth brighter or darker is worth writing.
        if (last >= 0 && abs(lux - last) <= last / 5) return
        last = lux
        runCatching { file.writeText(lux.toString()) }
    }

    override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) = Unit

    private companion object {
        const val EVERY_US = 5_000_000
        const val HOLD_US = 10_000_000
    }
}
