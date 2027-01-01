// TuxDeck GNOME Shell 50 integration. Clipboard payloads stay in this process.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

const APP = 'io.github.tuxdeck.TuxDeck';
const TYPE = Meta.SelectionType.SELECTION_CLIPBOARD;
const now = () => GLib.get_monotonic_time() / 1000000;

export default class TuxDeck extends Extension {
    enable() {
        this.s = this.getSettings();
        this.language = this.s.get_string('language');
        this.items = [];
        this.pending = new Map();
        this.cancelLaunch = () => {};
        this.sequence = 0;
        this.selection = global.display.get_selection();
        this.desktop = this.worker = false;
        this.changed = this.s.connect('changed', (_, key) => {
            if (key === 'open-history') {
                this.s.get_uint(key);
                if (this.running) {
                    this.ensureHistory();
                    this.history.menu.open();
                }
            } else {
                this.sync();
            }
        });
        this.s.get_uint('open-history');
        this.watches = [[APP, 'desktop'], ['io.github.tuxdeck.Background1', 'worker']]
            .map(([name, key]) => Gio.bus_watch_name(Gio.BusType.SESSION, name,
                Gio.BusNameWatcherFlags.NONE,
                () => { this[key] = true; this.sync(); },
                () => { this[key] = false; this.sync(); }));
        this.sync();
    }

    disable() {
        this.watches.forEach(id => Gio.bus_unwatch_name(id));
        this.s.disconnect(this.changed);
        this.stop();
        this.selection = this.s = null;
    }

    stop() {
        this.cancelLaunch();
        this.pendingAction = null;
        this.running = false;
        this.stopCapture();
        this.items = [];
        this.destroyHistory();
        this.app?.destroy();
        this.app = null;
        if (this.owner)
            Gio.bus_unown_name(this.owner);
        this.owner = 0;
        this.scheduleExpiry();
    }

    tr(key) {
        return translations[this.language]?.[key] ?? key;
    }

    launch(action) {
        if (!this.desktop) {
            this.pendingAction = action;
            Shell.AppSystem.get_default().lookup_app(APP + '.desktop')?.activate();
            return;
        }
        const actions = Gio.DBusActionGroup.get(Gio.DBus.session, APP, '/io/github/tuxdeck/TuxDeck');
        if (actions.has_action(action)) {
            actions.activate_action(action, null);
            return;
        }
        // The desktop can acquire its bus name before GTK maps the window.
        this.cancelLaunch();
        const handler = actions.connect('action-added', (_, name) => {
            if (name === action) {
                this.cancelLaunch();
                actions.activate_action(action, null);
            }
        });
        const timer = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 5, () => {
            actions.disconnect(handler);
            this.cancelLaunch = () => {};
            return GLib.SOURCE_REMOVE;
        });
        this.cancelLaunch = () => {
            actions.disconnect(handler);
            GLib.Source.remove(timer);
            this.cancelLaunch = () => {};
        };
    }

    button(key, title) {
        const button = new PanelMenu.Button(0, title);
        button.icon = new St.Icon({style_class: 'system-status-icon'});
        button.add_child(button.icon);
        Main.panel.addToStatusArea('tuxdeck-' + key, button);
        return button;
    }

    sync() {
        if (!this.s?.get_boolean('integration-enabled')) {
            this.stop();
            return;
        }
        const code = this.s.get_string('language');
        if (this.language !== code) {
            this.language = code;
            this.app?.destroy();
            this.app = null;
            this.destroyHistory();
        }
        const enabled = key => this.s.get_boolean(key);
        const suffix = ['', '-plain-symbolic', '-filled-symbolic'][this.s.get_uint('tray-design')];
        if (this.desktop && this.pendingAction) {
            this.launch(this.pendingAction);
            this.pendingAction = null;
        }
        if (this.desktop && (enabled('keep-running') || enabled('show-tray'))) {
            if (!this.app) {
                this.app = this.button('app', 'TuxDeck');
                this.app.menu.addAction(this.tr("Open TuxDeck"), () => this.launch('show'));
                this.app.menu.addAction(this.tr("Settings"), () => this.launch('settings'));
                this.app.menu.addAction(this.tr("Quit TuxDeck"), () => this.launch('quit-desktop'));
            }
            this.app.icon.icon_name = 'tuxdeck' + suffix;
        } else {
            this.app?.destroy();
            this.app = null;
        }
        this.running = enabled('history-enabled') &&
            (this.desktop || (enabled('background') && this.worker));
        this.paused = enabled('private-mode');
        this.hidden = enabled('hide-previews');
        this.png = enabled('images');
        this.limit = this.s.get_int('size-kib') * 1024;
        if (!this.running || this.paused) {
            this.stopCapture();
            if (!this.running)
                this.items = [];
        } else if (!this.listener) {
            this.listener = this.selection.connect('owner-changed', (_, type, source) => {
                if (type === TYPE && source)
                    this.capture();
            });
        }
        if (this.running && enabled('show-clipboard-icon'))
            this.ensureHistory();
        else
            this.destroyHistory();
        if (this.history) {
            this.history.icon.icon_name = 'tuxdeck-clipboard' + suffix;
            this.search.set_text('');
            this.confirm = false;
        }
        this.trim();
        if (!this.owner)
            this.owner = Gio.bus_own_name(Gio.BusType.SESSION, 'io.github.tuxdeck.Integration1',
                Gio.BusNameOwnerFlags.NONE, null, null, null);
    }

    stopCapture() {
        if (this.listener)
            this.selection.disconnect(this.listener);
        this.listener = 0;
        for (const [request, timer] of this.pending) {
            GLib.Source.remove(timer);
            request.cancel();
        }
        this.pending.clear();
    }

    capture() {
        const formats = this.selection.get_mimetypes(TYPE) ?? [];
        if (formats.some(f => /password|secret|sensitive|concealed|keepass/i.test(f)))
            return;
        const mime = ['text/plain;charset=utf-8', 'UTF8_STRING', 'text/plain',
            ...(this.png ? ['image/png'] : [])].find(f => formats.includes(f));
        if (!mime || this.pending.size >= 8)
            return;
        const png = mime === 'image/png';
        const limit = png ? 1048576 : this.limit;
        const output = Gio.MemoryOutputStream.new_resizable();
        const request = new Gio.Cancellable();
        const seq = ++this.sequence;
        const time = now();
        this.pending.set(request, GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 3, () => {
            this.pending.delete(request);
            request.cancel();
            return GLib.SOURCE_REMOVE;
        }));
        this.selection.transfer_async(TYPE, mime, limit + 1, output, request, (selection, result) => {
            try {
                if (!selection.transfer_finish(result) || request.is_cancelled())
                    return;
                output.close(null);
                const bytes = output.steal_as_bytes();
                const size = bytes.get_size();
                if (!size || size > limit)
                    return;
                const data = bytes.get_data();
                if (png && ![137,80,78,71,13,10,26,10].every((b,i) => data[i] === b))
                    return;
                const text = png ? null : new TextDecoder('utf-8', {fatal:true}).decode(data);
                if (!png && (!text.trim() || text.includes('\0')))
                    return;
                const old = this.items.find(item => item.bytes.equal(bytes));
                if (old && old.seq > seq)
                    return;
                this.items = this.items.filter(item => item !== old);
                this.items.push({bytes, size, text, seq, time, pinned: old?.pinned ?? false});
                this.trim();
            } catch {
                // An offer may vanish, be malformed or be cancelled. Never log its payload.
            } finally {
                if (this.pending.has(request))
                    GLib.Source.remove(this.pending.get(request));
                this.pending.delete(request);
            }
        });
    }

    trim() {
        const age = this.s.get_int('minutes') * 60;
        let images = 0;
        this.items.sort((a,b) => b.pinned - a.pinned || b.seq - a.seq);
        this.items = this.items.filter(item => item.time + age > now() &&
            (item.text === null ? this.png && ++images <= 8 : item.size <= this.limit))
            .slice(0, this.s.get_int('limit'));
        this.scheduleExpiry();
        this.render();
    }

    scheduleExpiry() {
        if (this.timer)
            GLib.Source.remove(this.timer);
        this.timer = 0;
        if (!this.items.length)
            return;
        const expiry = Math.min(...this.items.map(i => i.time)) + this.s.get_int('minutes') * 60;
        this.timer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, Math.max(1, Math.ceil((expiry-now())*1000)), () => {
            this.timer = 0;
            this.trim();
            return GLib.SOURCE_REMOVE;
        });
    }

    destroyHistory() {
        const old = this.history;
        this.history = this.search = this.rows = this.pause = null;
        old?.destroy();
    }

    ensureHistory() {
        if (this.history)
            return;
        this.history = this.button('clipboard', this.tr("TuxDeck Clipboard"));
        this.history.icon.icon_name = 'tuxdeck-clipboard';
        this.page = 0;
        const menu = this.history.menu;
        const field = new PopupMenu.PopupBaseMenuItem({reactive:false, can_focus:false});
        this.search = new St.Entry({hint_text:this.tr("Search history"), x_expand:true, can_focus:true});
        field.add_child(this.search);
        menu.addMenuItem(field);
        this.search.clutter_text.connect('text-changed', () => { this.page = 0; this.render(); });
        this.rows = new PopupMenu.PopupMenuSection();
        menu.addMenuItem(this.rows);
        menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        this.pause = menu.addAction(this.tr("Private mode"), () => this.s.set_boolean('private-mode', !this.paused), 'media-playback-pause-symbolic');
        menu.addAction(this.tr("Clipboard settings"), () => this.launch('clipboard'), 'preferences-system-symbolic');
        menu.connect('open-state-changed', (_, open) => {
            if (!this.history)
                return;
            this.confirm = false;
            this.page = 0;
            this.search.set_text('');
            this.trim();
            if (!open && !this.s.get_boolean('show-clipboard-icon'))
                this.destroyHistory();
        });
        this.render();
    }

    render() {
        if (!this.rows)
            return;
        this.rows.removeAll();
        this.search.visible = !this.paused && !this.hidden;
        this.pause.setIcon(this.paused ? 'media-playback-start-symbolic' : 'media-playback-pause-symbolic');
        this.pause.label.text = this.paused ? this.tr("Resume capture") : this.tr("Pause · Private mode");
        if (!this.history.menu.isOpen)
            return;
        const query = this.search.get_text().toLowerCase();
        const matches = this.paused ? [] : this.items.filter(i =>
            !query || (!this.hidden && i.text?.toLowerCase().includes(query)));
        this.page = Math.min(this.page, Math.max(0, Math.ceil(matches.length / 5)-1));
        if (!matches.length)
            this.rows.addMenuItem(new PopupMenu.PopupMenuItem(
                this.paused ? this.tr("Private mode") : query ? this.tr("No matches") : this.tr("No copies yet"), {reactive:false}));
        for (const item of matches.slice(this.page*5, this.page*5+5)) {
            const row = new PopupMenu.PopupBaseMenuItem();
            const title = !this.hidden && item.text ?
                [...item.text.slice(0,100).replace(/[\s\p{C}]+/gu,' ')].slice(0,36).join('') :
                (item.text ? this.tr("Text") : this.tr("PNG")) + ' · ' + item.size + ' bytes';
            row.add_child(new St.Label({text:title, x_expand:true, style:'max-width: 18em;'}));
            row.connect('activate', () => {
                if (!this.items.includes(item) || this.paused)
                    return;
                const clipboard = St.Clipboard.get_default();
                if (item.text)
                    clipboard.set_text(St.ClipboardType.CLIPBOARD, item.text);
                else
                    clipboard.set_content(St.ClipboardType.CLIPBOARD, 'image/png', item.bytes);
            });
            const pin = this.control(row, 'view-pin-symbolic', item.pinned ? this.tr("Unpin") : this.tr("Pin"), () => { item.pinned = !item.pinned; this.trim(); });
            // A tilted pin becomes upright and highlighted when pinned.
            if (item.pinned)
                pin.add_style_pseudo_class('checked');
            else {
                pin.get_child().set_pivot_point(0.5, 0.5);
                pin.get_child().rotation_angle_z = 45;
            }
            this.control(row, 'user-trash-symbolic', this.tr("Delete"), () => { this.items = this.items.filter(i => i !== item); this.trim(); });
            this.rows.addMenuItem(row);
        }
        const footer = new PopupMenu.PopupBaseMenuItem({reactive:false, can_focus:false});
        if (this.page)
            this.control(footer, 'go-previous-symbolic', this.tr("Previous"), () => { this.page--; this.render(); });
        if ((this.page+1)*5 < matches.length)
            this.control(footer, 'go-next-symbolic', this.tr("Next"), () => { this.page++; this.render(); });
        if (this.items.length && this.confirm) {
            const cancel = new St.Button({label:this.tr("Cancel"), can_focus:true, style_class:'button'});
            cancel.connect('clicked', () => { this.confirm = false; this.render(); });
            footer.add_child(cancel);
            const clear = new St.Button({label:this.tr("Confirm clear"), can_focus:true,
                style_class:'button destructive-action'});
            clear.connect('clicked', () => {
                this.stopCapture();
                this.items = [];
                this.sync();
            });
            footer.add_child(clear);
        } else if (this.items.length) {
            this.control(footer, 'edit-clear-all-symbolic', this.tr("Clear…"), () => {
                this.confirm = true;
                this.render();
            });
        }
        if (footer.get_n_children())
            this.rows.addMenuItem(footer);
        else
            footer.destroy();
    }

    control(row, icon, label, callback) {
        const button = new St.Button({
            accessible_name: label,
            can_focus: true,
            style_class: 'button',
            style: 'padding: 8px; min-width: 20px; min-height: 20px;',
            child: new St.Icon({icon_name: icon, icon_size: 18}),
        });
        button.connect('clicked', callback);
        row.add_child(button);
        return button;
    }
}
