# The hardware: camera, codes and Bluetooth

The device's hardware is reached through packages of the target, added with `nuclear add`, which writes their types so
Nuclear checks every call. The example is `examples/examples-flutter-dialect/device_app`: it scans Bluetooth devices,
takes a photo and reads QR codes.

| For | `nuclear add` | `permissions(...)` |
|---|---|---|
| photos and a preview | `camera` | `camera`, and `microphone` with sound |
| QR and bar codes | `mobile_scanner` | `camera` |
| Bluetooth Low Energy | `universal_ble` | `bluetooth` |

```nuclear
permissions(camera = "To take photos and scan codes", bluetooth = "To find the devices near you")
```

## 1. Where the code goes

- **What has no picture is a `service`** (Bluetooth, a sensor): the only place that knows the package. A test puts
  another in its place.
- **A use case turns each failure into an answer.** Ask for the permission first, then look at the radio:

```nuclear
usecase ScanDevicesUseCase
  (bluetooth: BluetoothService)

  exec() Result<string, Device[]>
    try
      ~bluetooth.askPermission()
    catch error
      return Err("The app may not use Bluetooth: allow it in the settings")
    if not ~bluetooth.ready()
      return Err("Bluetooth is off")
    Ok(~bluetooth.scan(Duration(seconds = 4)))
```

- **What draws is a `stateful` screen** that owns its controller: it opens it in `initState`, closes it in `dispose`,
  and looks at `mounted` after each wait, because the user may have left.

## 2. The failures

| Failure | What the app does |
|---|---|
| the user refuses the permission | says it and names the settings: a permission refused for ever is given back only there |
| Bluetooth is off | says so; the user turns it on |
| there is no camera | shows a text in place of the preview |
| the scan ends or fails | stops listening in `finally`, or the radio stays on |

## 3. Test

`@mock([BluetoothService])` and one test per failure. The Android emulator has a camera and a Bluetooth radio with no
devices near: the permissions, the photo and an empty scan run there. A real accessory needs a phone.
