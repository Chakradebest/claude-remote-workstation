# Fire TV Stick, first generation

Software only. Nothing is installed or changed on it so far.

## State

| | |
|---|---|
| The viewing test (`firetv/view.mjs`) | Works on an emulator with Android 13 |
| The real Fire TV Stick | Not tested yet: it has to accept this computer first |
| New home screen | Not started. The device's real limits come first |

## Accept this computer

1. On the Fire TV: **Settings**, **System** or **Device**, **Developer options**, **ADB debugging**: on.
2. When it asks **Allow USB debugging?**, tick **Always allow** and choose **OK**.

To undo it, turn ADB debugging off again.

## Known limits

- **HDMI:** the Chromebook's port only sends a picture out. A cable can't bring one in.
- **Protected video:** Netflix, Prime Video and others mark their picture as protected. Android then shows it black in every recording. This is respected, not worked around.
- **Sound:** Android's recorder has none, and apps can capture it only from Android 10. The Fire TV Stick has 5.1. Sending the sound by Bluetooth to the Chromebook is an idea to test: the Q1VZC's Bluetooth says it can act as a speaker (Audio Sink).
- **Length:** the recorder stops after 3 minutes and has to start again, with a short gap.
