# Narada privacy policy

Effective 13 December 2026. Applies to Narada for macOS, version 0.9.0 and later.

Narada is a free, open source app made by Indian Tribe AB (organisation number 559054-1842, Sweden). It shows what any app on your computer can read about you without asking. This page explains what Narada does with that information.

## The short version

Narada does not collect your data. It does not send anything to Indian Tribe AB or to anyone else. It has no accounts, no ads and no analytics. It does not save what it finds.

## What Narada reads

To show you what apps can see, Narada reads information on your own computer. This can include your device and hardware details, network and Wi-Fi information, Bluetooth device names, running processes, installed fonts, cloud sync and VPN signs, permission states and the clipboard text you last copied. If you grant Full Disk Access, Narada can also read browser cookie metadata, which means the site, the cookie name and its expiry date. It never reads a cookie's value.

All of this is shown on your screen and stays on your computer. It is kept in memory only and is gone when you quit Narada.

## What Narada does not do

- It does not send any of this information off your device.
- It does not use analytics, tracking, advertising or crash reporting.
- It does not need an account or an email address.
- It does not save your results to a file or database.
- It does not read the content of your files, messages, passwords or cookie values.

## Files on your Mac

Narada runs its window with WebKit, Apple's web engine, which normally keeps small housekeeping files. Narada switches on WebKit's private mode, so on macOS the window leaves no files behind. In our test, a run without private mode left 13 files and a run with it left none. Builds made before this change may have left a few small files in your Library folder. They hold no results and can be deleted with Narada closed.

macOS remembers any permission you grant to Narada in its own privacy settings, outside of Narada. You can change or remove it in System Settings, then Privacy and Security.

## How we checked

We audited the network behaviour of Narada. The app has a strict content security policy that blocks connections to outside websites, scripts and images. Its only network checks stay on your own computer, using the local address 127.0.0.1 and your own local network address. A test of the built app found no connection that sent user data away.

You can check this yourself. The full source code is public under the MIT licence at github.com/indiantribe/narada.

## Permissions

Narada works without any special permission. You may choose to switch on Location, Camera, Microphone, Accessibility, Screen Recording, Full Disk Access or Input Monitoring from inside Narada, to see what each one unlocks. Switching one off in Narada only stops Narada from using it. To revoke a permission completely, use System Settings.

## Children

Narada is not directed at children and collects no data from anyone.

## Changes

If this policy changes, the new version will be published in the Narada repository and on theindiantribe.com, with a new date at the top.

## Contact

Indian Tribe AB
hello@theindiantribe.com
theindiantribe.com
