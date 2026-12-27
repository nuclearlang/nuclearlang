---
id: mobile/hardware
title: "camera, QR codes, Bluetooth"
kinds: [hardware, camera, bluetooth, ble, scanner, qr, sensors]
budget: 3000
allow: N0106
---
# The device's hardware

| For | Package (`install_dependency`) | `permissions(...)` |
|---|---|---|
| photos, video, a preview | `camera` | `camera` (`microphone` with sound) |
| QR and bar codes | `mobile_scanner` | `camera` |
| Bluetooth Low Energy | `universal_ble` | `bluetooth` |

`install_dependency` writes the types: `defs_show {name: "CameraController"}` before using one.

**Where the code goes.** What has no picture (Bluetooth, a sensor) is a `service`, the only place that names the
package; a use case turns each failure into an `Err`. What draws (a camera preview) is a `stateful` screen that owns
its controller: opened in `initState`, closed in `dispose`.

```nuclear
usecase FindDevicesUseCase
  (bluetooth: BluetoothService)

  exec() Result<string, string[]>
    try
      ~bluetooth.askPermission()
      if not ~bluetooth.ready()
        return Err("Bluetooth is off")
      Ok(~bluetooth.scan(Duration(seconds = 4)))
    catch error
      Err("The app may not use Bluetooth: allow it in the settings")

service BluetoothService
  askPermission() void
    ~UniversalBle.requestPermissions()

  ready() boolean
    ~UniversalBle.getBluetoothAvailabilityState() == AvailabilityState.poweredOn

  scan(time: Duration) string[]
    found: string[] = []
    heard = UniversalBle.scanStream.listen(d: BleDevice)
      if not (d.deviceId in found)
        found.add(d.deviceId)
    try
      ~UniversalBle.startScan()
      ~Future.delayed(time)
      ~UniversalBle.stopScan()
    finally
      ~heard.cancel()
    found
```

**The failures to handle, always:** the user refuses the permission (now, or for ever: only the settings give it
back), the radio is off, there is no camera, the user leaves while it opens (`mounted`). Stop a scan in `finally`.

**Tests:** `@mock([BluetoothService])` and one test per failure. The Android emulator has a camera and a Bluetooth
radio, with no devices near: scan and photo run there; a real accessory only on a phone.
