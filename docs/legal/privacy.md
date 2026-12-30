# Privacy notice

This desktop release works locally. It requires no online account and sends no analytics or advertising data.

## On your computer

- The interface reads session and user information to check that it can start safely.
- Appearance and motion preferences are saved locally in your TuxDeck configuration directory. Automatic animations use the desktop preference and system power-saver status.
- Version information and these documents are included in the build.
- The empty hardware and device group pages do not collect readings or exchange device data.

## Clipboard and background activity

History is off by default. The DEB bundles one GNOME integration and requests activation at first launch. Turn it off in Customization to keep it inactive across updates.

- With history enabled, the GNOME integration collects text and optional PNG copies across apps. Entries stay in Shell memory and can persist after Quit when Background Process is on. The panel menu shows text unless Hide text previews is enabled. Disable history or sign out to clear it.
- Without integration, focused copies stay in app memory until Quit. Other desktops may offer a separate clipboard portal permission for cross-app capture. TuxDeck requests no input devices or screen sharing.
- The fallback GNOME Shell tray can receive entry numbers, pin status and sizes. Tray text previews are off by default. Enabling them shares up to 38 characters per entry with the shell, which can include an entire short secret. Hide text previews overrides this option.
- Private mode pauses capture and hides entries. Existing items still expire.
- Wayland does not reliably identify the source app. Sensitive-format hints can miss secrets. Use private mode and replace sensitive clipboard contents before resuming.
- Disabling history clears the list, including pinned entries. The current system clipboard is separate.
- Keep App Running closes the window to a supported tray. Choose Quit TuxDeck to end the app. Show on Top controls the app icon and is required while Keep App Running is on.
- Background Process is on by default. Resource monitoring can continue after Quit. Integrated history can continue too. Local session applications can request the worker’s latest aggregate CPU and memory summary.
- Turn Background Process off under Customization to stop the worker. Enabled features run only with the desktop, including while it is hidden in the tray. Quit stops monitoring and clears clipboard history. The current system clipboard is unaffected.
- The background notice can be dismissed for this launch or switched off in Customization. Hiding it does not grant permission.
- Clipboard preferences are stored locally in GSettings.

## System integration

The desktop package registers a login entry. System authorization and package management tools may record administrative actions in local logs. Separate TuxDeck services may access hardware independently of the desktop.

## Removal

Uninstalling the desktop removes its launcher, login entries, CLI, worker and brightness authorization rule. It leaves personal settings, system logs and separately installed services and drivers in place. Sign out to unload any remaining session code.
