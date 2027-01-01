# TuxDeck design guide

Use native GTK and Libadwaita widgets with TuxDeck styling. Keep the same
navigation, spacing, labels and interaction model across Linux desktops.
Respect the compositor's window controls and the user's font scale.

## Layout

- Size pages from the available window and content area. A device name,
  physical resolution or aspect ratio is a poor proxy for available space.
- Fill the content pane. Never clamp a whole page to a centered desktop width.
  Use the shared `sheet` helper in `crates/desktop/src/main.rs`. Keep related
  controls together and preserve reading order when changing columns.
- Bundle a distinct line icon for each route and submenu item. Retain
  tooltips, accessible names and active indicators in icon-only mode.
  Keep Settings in a fixed footer outside the scrolling routes. Its gear
  opens the page. The adjacent arrow reveals the submenu upward, above
  the footer. Scroll the submenu into view after expansion.
- At 720 sp of window width or less, navigation overlays the content.
  A page selection closes the overlay. The chevron toggles a submenu
  independently of selecting its parent. Keep the sidebar scrollable.
- Keep Settings pages in a single vertical list, even on wide screens.
  Align compact dropdowns at the trailing edge of each row. At 520 sp of
  content width or less, put each dropdown below its description and let
  it fill the row. Keep labels, values and keyboard order stable.
  Keep the title bar available in short windows and scroll vertically.
- Wrap labels and long values. Avoid horizontal scrolling, fixed card
  heights and device-specific branches. Size dialogs against the parent
  and keep their action buttons outside the scrolling text.
- Start with 16 px page and panel padding, 14 px between cards and
  6–12 px within groups. Use relative font sizes and the system typeface.
  Reserve monospace for versions and technical values.

Keep Settings search and the submenu on one shared list of destinations.
Use descriptions that name searchable features and flag unfinished pages.
Keep project links in About and open external sites only on user action.

## Color and interaction

Use semantic colors from `dark.css` and `light.css` in `deck.css`. Define
new tokens in both palettes. Dark uses a black canvas (#000000), near-black
navigation (#090909) and neutral panels (#101010). Light uses an off-white
canvas and white panels. Use mint for selection, red for removal, and a
visible indicator alongside color. Keep focus rings and native keyboard
navigation. Aim for at least 44 × 44 logical pixels for touch controls.
Use explicit labels for settings and confirm destructive changes.

## Customization

Appearance and animations each default to System (Auto). Appearance follows
Libadwaita's desktop preference. Explicit Dark or Light affects TuxDeck only.
Auto motion follows GTK's animation preference, with an additional veto
when GIO reports power saver. Balanced and performance respect reduced
motion. Without power-profile information, follow GTK. On and Off override
animations for this process. Never change the machine's power profile.
Use GTK transitions that honor animation settings. Avoid continuous motion.

Store preferences privately under the XDG configuration directory. Apply
changes immediately and report persistence failures in the affected card.

## Review before release

Review phone portrait, short landscape, tablet, desktop, ultrawide and
tiled windows. Resize across both breakpoints with the sidebar open and
closed. Check large fonts, keyboard focus, touch, both palettes, live
power-saver changes, preference restoration and modal overflow. Document
which environments were actually exercised.

## Session controls

Place the primary clipboard switch first. Show integration availability
separately from the requested recording preference. Never put clipboard
contents in the tray title or notifications. Keep Quit explicit about its
scope and make the desktop recoverable if the tray host disappears.

Keep close behavior, app icon visibility, worker permission and reminder
visibility separate. Make the icon lock visible while close-to-tray is on.
List affected features in the expandable notice. Dismissing the notice
must never change feature settings or worker permission.

## Controls and trays

Use one expanding scroller per page. Keep secondary lists bounded so a
long history leaves other preferences reachable. Use a shared input
surface, rounded corners, mint focus indication, and native keyboard
behavior for dropdowns, switches, search fields and number controls.
Keep the logo menu beside the sidebar toggle. Quit and window close have
distinct meanings when close-to-tray is enabled.

Use application-owned icon names (tuxdeck and tuxdeck-clipboard) with
plain and filled symbolic variants. Do not couple icon filenames to the
hosting provider. Preserve existing desktop and D-Bus identifiers across
artwork changes. Keep tray labels private by default.

## Desktop integration

Use one panel owner at a time. Keep app and clipboard icon visibility
independent. Show connection status separately from the saved preference.
List affected features in a dismissible notice. Dismissal never enables
access. Only the open local history menu may show native text previews.

GNOME clipboard rows use symbolic buttons with accessible action names.
A tilted pin becomes upright when pinned. Keep clear-history confirmation
and cancellation explicit, with text labels.

## Cooling

Show Fan Control only for a matching telemetry profile. Display the current
firmware mode independently of the saved preset. Pair CPU and GPU cards horizontally and
stack them in narrow windows. Use independent readings, with stationary
rotors on missing data, reported zero or reduced motion. Show the RPM even
when motion is off. Show zero as an explicit sensor report, separate from missing data. Keep preset editing available and disable hardware actions until a verified write path exists.

## Keyboard Backlit

Use one animation selector with five names, independent of color and speed.
Keep speed under Breathing. Show color only for Breathing, Shifting and
Zoom. Mark preview-only colors explicitly. Never substitute a default for
unknown timeout state. Hide RGB controls on single-red hardware. Limit motion to
visible previews that respect the animation preference. Do not infer
physical illumination from a stored color or brightness percentage.

Persist fan and lighting preferences on change. Clearly label previews.
Send verified effects only on deliberate selections. Coalesce brightness
slider movement and verify readback. Opening, refreshing or restoring a
page must never send a hardware request. Keep recovery actions explicit.
