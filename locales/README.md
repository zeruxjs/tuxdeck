# Translating TuxDeck

Use [en.json](en.json) as a reference. English is the default and fallback.
Add one UTF-8 JSON file named for the language tag, such as `fr.json`,
`pt-BR.json` or `zh-Hant.json`. Use the language's own name for `_name`.
A minimal French contribution looks like this.

```json
{
  "_name": "Français",
  "Settings": "Paramètres"
}
```

Copy English keys exactly, including case, punctuation and spaces. Only
translate the values. Omit unfinished messages. Blank values and unchanged
English do not count. A language appears once it has a distinct translation.
Each regional variant falls back directly to English. Use plain single-line
text. Avoid markup, duplicate keys, control characters and trailing commas.
Review permission and privacy wording carefully with a fluent speaker.

Run `make build` from the project root. The build uses Python 3's standard
library to generate static Rust tables and a smaller menu-only table for
GNOME. The English reference file and untranslated rows are not shipped.
No locale download, system language pack or Python runtime is needed by
the installed app for translation.

Choose Settings → Customization → Language. Translated navigation, settings and dropdowns update in place.
Check long labels, narrow windows, search, dialogs and panel menus.
The GNOME integration must be active to see its menu translations.

Developers should add new English messages to en.json and use tr for
presentation only. Keep routing IDs and user content unchanged. The GTK
label helper already translates text. Use plain_label for clipboard text.
Shell menus use this.tr with double-quoted English strings. Dynamic values,
native system dialogs and command-line output are outside this catalog.
