# ink

Stream your iPhone's notifications to your Linux desktop over Bluetooth, using
Apple's [Notification Center Service (ANCS)](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleNotificationCenterServiceSpecification/Specification/Specification.html).
No jailbreak or companion app is needed.

Built with [GPUI](https://gpui-kit.com) and [BlueR](https://github.com/bluez/bluer). It uses the Inter font and Lucide icons.

## Usage

```sh
cargo run --release
```

1. On your iPhone, open **Settings → Bluetooth**.
2. Tap **ink** under Other Devices, and check that the code matches the one ink shows.
3. Allow ink to show your notifications.

Notifications appear as they arrive. You can use their actions (Reply/Clear,
Accept/Decline) from the desktop. A paired iPhone reconnects by itself
whenever ink is running.

While ink runs, the Bluetooth adapter is renamed to `ink` and made
discoverable. Both settings are restored when the window closes.
`ink --demo` previews the UI with sample notifications.

## Requirements

- BlueZ (`bluetoothd`) with a Bluetooth 4.0+ adapter
- Rust 2024 edition toolchain

## License

MIT. Inter is bundled under the SIL Open Font License (`assets/fonts/OFL.txt`).
