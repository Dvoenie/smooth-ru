# Charge of wireless devices

Shows how full headphones, gamepads, mice and keyboards are, whatever their brand, without the program of the maker.

## Parts

- `core/charge.rs`: `Charge`, `Kind`, `Warner`, and everything that reads bytes (`core/charge/…`). No Windows, all tested with real reports.
- `platform/charge.rs`: finds devices and talks to them on one thread of its own. `start(post) -> Sender<Cmd>`.
- `shell`: `State::charges`, the island `Charge`, its panel, quick settings, the message when something is low.

## Rules

- Every brand is one *family*: which devices belong to it, what is asked, how the answer is read. A new brand is one more entry, nothing else changes.
- Standard ways first: what Windows already knows (Bluetooth), then the standard HID battery fields, then the families.
- Nothing is sent to a device that no family knows. Only questions are sent, never settings.
- A question must not change how a device works for others. A gamepad on Bluetooth is only listened to, never switched to another mode.
- Asked when a device comes, when its charge comes on screen, and every five minutes while it is on screen; every fifteen minutes otherwise, for the
  message about a low charge. What reports by itself is not asked. With the island and the message off and no panel open nothing runs at all.
- A device that does not answer is asleep: its last level stays for as long as its receiver is there, at most a day. One that is gone leaves the list.
- One device with two ways (cable and receiver, Bluetooth and HID) is shown once.

## Look

- Island *Device charge*, off by default: for each device its sign in a ring that empties, red at 20 percent and below, green while it charges. No numbers;
  the name and the percentage are the tooltip. A click opens the panel.
- Panel: one row for each device with sign, name, percentage and a thin bar. Without devices one plain line.
- Quick settings: sign and percentage of up to three devices at the bottom left, beside the battery of the computer if there is one. A click opens the panel.
- Page Bluetooth: the level also comes from here when Windows does not know it.
- Message at 20 and at 10 percent, where notifications appear, once each. Switch *Low charge* under Notifications, on by default.
