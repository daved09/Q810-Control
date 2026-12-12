/*
 * Plasma widget (unofficial) for the JBL Quantum 810 Wireless.
 *
 * Talks to the quantumd daemon via `quantumctl ipc` (QML can't use Unix sockets):
 * - State: `quantumctl ipc --wait N` runs in a loop and returns as soon as
 *   something changes (battery, mute button, ANC …) or after N seconds.
 * - Commands: `quantumctl ipc '{"cmd":…}'`, the reply is the new state.
 */
pragma ComponentBehavior: Bound

import QtQuick

import org.kde.notification
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasma5support as Plasma5Support
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root

    // --- State -----------------------------------------------------------------

    /// Last state from the daemon (ipc::State), null until the first reply.
    property var st: null
    /// Daemon reachable?
    property bool daemonOk: false
    /// Error message of the last call (daemon unreachable or command rejected).
    property string lastError: ""
    /// A command is in flight.
    property int pending: 0

    readonly property var status: st ? st.status : null
    readonly property bool dongle: daemonOk && st !== null && st.device_connected
    readonly property bool headsetOn: dongle && status !== null && status.wireless_connected === true
    readonly property var battery: headsetOn && status.battery_percent !== null ? status.battery_percent : null
    /// Mute event of the headset: 0 = muted.
    readonly property bool micMuted: headsetOn && status.mic_state_raw === 0
    readonly property string anc: headsetOn && status.anc ? status.anc : ""
    readonly property string sidetone: headsetOn && status.sidetone ? status.sidetone : ""
    readonly property bool lightOn: headsetOn && status.light_on === true
    /// Bluetooth device (e.g. phone) connected to the headset.
    readonly property bool btConnected: headsetOn && status.bluetooth_connected === true
    readonly property string btDevice: btConnected && status.bluetooth_device ? status.bluetooth_device : ""
    readonly property var lightPresets: st ? st.light_presets : []

    readonly property string ctl: Plasmoid.configuration.quantumctlPath || "quantumctl"
    readonly property string waitSeconds: "25"

    readonly property var ancLabels: ({ off: i18n("Off"), anc: i18n("ANC"), talkthrough: i18n("Talk-Through"), ambient_aware: i18n("Ambient Aware") })
    readonly property var sidetoneLabels: ({ off: i18n("Off"), low: i18n("Low"), medium: i18n("Medium"), high: i18n("High") })

    // --- Appearance ------------------------------------------------------------

    Plasmoid.icon: "audio-headset"
    Plasmoid.title: i18n("Q810 Control")
    Plasmoid.status: headsetOn ? PlasmaCore.Types.ActiveStatus : PlasmaCore.Types.PassiveStatus

    toolTipMainText: i18n("JBL Quantum 810")
    toolTipSubText: summary()

    function summary() {
        if (!daemonOk)
            return i18n("Daemon quantumd is not running");
        if (!dongle)
            return i18n("Dongle not found");
        if (!headsetOn)
            return i18n("Headset off or out of range");
        const parts = [];
        if (battery !== null)
            parts.push(i18n("Battery %1 %", battery));
        if (anc)
            parts.push(i18n("Noise cancelling: %1", ancLabels[anc] || anc));
        parts.push(micMuted ? i18n("Microphone muted") : i18n("Microphone on"));
        if (btConnected)
            parts.push(btDevice ? i18n("Bluetooth: %1", btDevice) : i18n("Bluetooth connected"));
        return parts.join("\n");
    }

    compactRepresentation: CompactRepresentation {
        plasmoidItem: root
    }

    fullRepresentation: FullRepresentation {
        plasmoidItem: root
    }

    Plasmoid.contextualActions: [
        PlasmaCore.Action {
            text: i18n("Open Q810 Control")
            icon.name: "audio-headset"
            onTriggered: root.openGui()
        },
        PlasmaCore.Action {
            text: i18n("Refresh")
            icon.name: "view-refresh"
            enabled: root.daemonOk
            onTriggered: root.send({ cmd: "refresh" })
        }
    ]

    // --- Processes -------------------------------------------------------------

    Plasma5Support.DataSource {
        id: exec
        engine: "executable"
        connectedSources: []
        property var callbacks: ({})
        property int seq: 0

        onNewData: (source, data) => {
            disconnectSource(source);
            const cb = callbacks[source];
            delete callbacks[source];
            // Only continue after this signal: a callback that immediately starts the next command
            // should not run nested inside this call.
            if (cb)
                Qt.callLater(() => cb(data["exit code"], data["stdout"], data["stderr"]));
        }

        /// Runs `cmd` in a shell; `cb(exitCode, stdout, stderr)` when it finishes.
        /// The source gets a unique name (shell comment at the end): with the same
        /// name the engine would immediately return the old result instead of restarting.
        function run(cmd, cb) {
            const source = cmd + " #" + (++seq);
            callbacks[source] = cb;
            connectSource(source);
        }
    }

    /// Put in single quotes for the shell.
    function quote(s) {
        return "'" + String(s).replace(/'/g, "'\\''") + "'";
    }

    /// Processes the output of `quantumctl ipc`. Returns true on success.
    function accept(code, out, err) {
        if (code === 0) {
            try {
                applyState(JSON.parse(out));
                daemonOk = true;
                return true;
            } catch (e) {
                lastError = i18n("Invalid reply from quantumctl: %1", String(e));
                return false;
            }
        }
        const msg = String(err || out).trim().replace(/^Fehler:\s*/, "");
        // Exit 127: program not found; otherwise the text tells whether the daemon is missing.
        if (code === 127 || /is not running|not found/.test(msg))
            daemonOk = false;
        lastError = msg || i18n("quantumctl exited with code %1", code);
        return false;
    }

    /// Sends a command to the daemon (JSON object as in ipc::Command).
    function send(command) {
        pending++;
        exec.run(ctl + " ipc " + quote(JSON.stringify(command)), (code, out, err) => {
            pending--;
            if (accept(code, out, err))
                lastError = "";
        });
    }

    /// Checksum of the last seen state (like `fnv1a_hex` in quantumctl).
    property string seenHash: ""

    /// FNV-1a (32 bit) over the UTF-8 bytes of `s`, 8 hex digits.
    function fnv1a(s) {
        const bytes = unescape(encodeURIComponent(s));
        let h = 0x811c9dc5;
        for (let i = 0; i < bytes.length; i++) {
            h ^= bytes.charCodeAt(i);
            h = Math.imul(h, 0x01000193);
        }
        return (h >>> 0).toString(16).padStart(8, "0");
    }

    /// Main loop: fetch the state immediately first, then wait for each next change.
    /// `--since` makes sure a change between two calls is reported immediately.
    function watch(wait) {
        const cmd = ctl + " ipc" + (wait ? " --wait " + waitSeconds + " --since " + seenHash : "");
        exec.run(cmd, (code, out, err) => {
            if (accept(code, out, err)) {
                seenHash = fnv1a(String(out).trim());
                watch(true);
            } else {
                retryTimer.start();
            }
        });
    }

    Timer {
        id: retryTimer
        interval: 5000
        onTriggered: root.watch(false)
    }

    function openGui() {
        const gui = Plasmoid.configuration.guiCommand || "quantum-gui";
        exec.run("setsid " + quote(gui) + " >/dev/null 2>&1 &", null);
    }

    function startDaemon() {
        lastError = "";
        exec.run("systemctl --user start quantumd.service", (code, out, err) => {
            if (code !== 0)
                lastError = String(err).trim() || i18n("Daemon could not be started");
            retryTimer.interval = 1000;
            retryTimer.restart();
        });
    }

    Component.onCompleted: watch(false)

    // --- Notifications ---------------------------------------------------------

    /// Battery warning already shown (until the battery is clearly above the threshold again).
    property bool batteryWarned: false

    function applyState(next) {
        const prev = st;
        st = next;
        retryTimer.interval = 5000;
        if (prev === null)
            return;
        const cfg = Plasmoid.configuration;
        const wasOn = prev.device_connected && prev.status.wireless_connected === true;
        const isOn = next.device_connected && next.status.wireless_connected === true;

        if (cfg.notifyConnection) {
            if (prev.device_connected && !next.device_connected)
                notify(i18n("Dongle disconnected"), i18n("The JBL Quantum 810 USB dongle was removed."), "deviceRemoved");
            else if (!prev.device_connected && next.device_connected)
                notify(i18n("Dongle connected"), i18n("The JBL Quantum 810 USB dongle is back."), "deviceAdded");
            else if (wasOn && !isOn)
                notify(i18n("Headset disconnected"), i18n("The headset is off or out of range."), "notification");
            else if (!wasOn && isOn) {
                const b = next.status.battery_percent;
                notify(i18n("Headset connected"), b !== null ? i18n("Battery %1 %", b) : "", "notification");
            }
        }

        // Only while the headset stays on: switching it off also ends the Bluetooth link.
        if (cfg.notifyBluetooth && wasOn && isOn) {
            const btWas = prev.status.bluetooth_connected === true;
            const btIs = next.status.bluetooth_connected === true;
            if (!btWas && btIs) {
                const name = next.status.bluetooth_device;
                notify(i18n("Bluetooth connected"), name ? i18n("%1 is connected to the headset.", name) : i18n("A Bluetooth device is connected to the headset."), "notification");
            } else if (btWas && !btIs) {
                const name = prev.status.bluetooth_device;
                notify(i18n("Bluetooth disconnected"), name ? i18n("%1 was disconnected from the headset.", name) : i18n("The Bluetooth device was disconnected from the headset."), "notification");
            }
        }

        if (isOn && next.status.battery_percent !== null) {
            const b = next.status.battery_percent;
            const limit = cfg.batteryThreshold;
            if (cfg.notifyBattery && !batteryWarned && b <= limit) {
                batteryWarned = true;
                notify(i18n("Headset battery low"), i18n("%1 % left. Please charge soon.", b), "warning", Notification.HighUrgency);
            } else if (b > limit + 5) {
                batteryWarned = false;
            }
        }
    }

    Component {
        id: notificationComponent
        Notification {
            componentName: "plasma_workspace"
            iconName: "audio-headset"
            autoDelete: true
        }
    }

    function notify(title, text, eventId, urgency) {
        const n = notificationComponent.createObject(root, {
            eventId: eventId,
            title: title,
            text: text,
            urgency: urgency === undefined ? Notification.NormalUrgency : urgency
        });
        n.sendEvent();
    }
}
