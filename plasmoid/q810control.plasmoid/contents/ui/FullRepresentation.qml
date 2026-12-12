/*
 * Popup: status (battery, microphone) and quick switches (ANC, sidetone, lighting).
 */
pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts

import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents
import org.kde.plasma.extras as PlasmaExtras
import org.kde.plasma.plasmoid

PlasmaExtras.Representation {
    id: full

    required property var plasmoidItem
    readonly property var p: plasmoidItem

    Layout.minimumWidth: Kirigami.Units.gridUnit * 18
    Layout.preferredWidth: Kirigami.Units.gridUnit * 20
    Layout.minimumHeight: Kirigami.Units.gridUnit * 12
    collapseMarginsHint: true

    header: PlasmaExtras.PlasmoidHeading {
        RowLayout {
            anchors.fill: parent
            spacing: Kirigami.Units.smallSpacing

            Kirigami.Heading {
                Layout.fillWidth: true
                Layout.leftMargin: Kirigami.Units.smallSpacing
                level: 1
                text: i18n("JBL Quantum 810")
                elide: Text.ElideRight
            }
            PlasmaComponents.BusyIndicator {
                Layout.preferredHeight: Kirigami.Units.iconSizes.small
                Layout.preferredWidth: Kirigami.Units.iconSizes.small
                visible: full.p.pending > 0
                running: visible
            }
            PlasmaComponents.ToolButton {
                icon.name: "view-refresh"
                enabled: full.p.daemonOk
                onClicked: full.p.send({ cmd: "refresh" })
                PlasmaComponents.ToolTip { text: i18n("Re-read values from the headset") }
            }
            PlasmaComponents.ToolButton {
                icon.name: "configure"
                onClicked: full.p.openGui()
                PlasmaComponents.ToolTip { text: i18n("Open Q810 Control (equalizer, surround, lighting)") }
            }
        }
    }

    // --- Placeholder while there is nothing to control --------------------------

    PlasmaExtras.PlaceholderMessage {
        anchors.centerIn: parent
        width: parent.width - Kirigami.Units.gridUnit * 2
        visible: !full.p.headsetOn
        iconName: !full.p.daemonOk ? "dialog-warning" : "audio-headset"
        text: !full.p.daemonOk ? i18n("Daemon quantumd is not running")
            : !full.p.dongle ? i18n("Dongle not found")
            : i18n("Headset off or out of range")
        explanation: !full.p.daemonOk ? full.p.lastError
            : !full.p.dongle ? (full.p.st.device_error || i18n("Is the USB dongle plugged in and the udev rule installed?"))
            : i18n("Turn the headset on; it will then connect by itself.")
        helpfulAction: Kirigami.Action {
            enabled: !full.p.daemonOk
            icon.name: "media-playback-start"
            text: i18n("Start daemon")
            onTriggered: full.p.startDaemon()
        }
    }

    // --- Controls ----------------------------------------------------------------

    PlasmaComponents.ScrollView {
        anchors.fill: parent
        visible: full.p.headsetOn
        contentWidth: availableWidth

        ColumnLayout {
            width: parent.width
            spacing: Kirigami.Units.largeSpacing

            // Battery
            RowLayout {
                Layout.fillWidth: true
                Layout.margins: Kirigami.Units.smallSpacing
                spacing: Kirigami.Units.smallSpacing

                Kirigami.Icon {
                    Layout.preferredWidth: Kirigami.Units.iconSizes.medium
                    Layout.preferredHeight: Kirigami.Units.iconSizes.medium
                    source: {
                        const b = full.p.battery;
                        if (b === null)
                            return "battery-missing";
                        return "battery-" + String(Math.min(100, Math.round(b / 10) * 10)).padStart(3, "0");
                    }
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 0
                    RowLayout {
                        PlasmaComponents.Label {
                            Layout.fillWidth: true
                            text: i18n("Battery")
                        }
                        PlasmaComponents.Label {
                            text: full.p.battery === null ? i18n("unknown") : i18n("%1 %", full.p.battery)
                            color: full.p.battery !== null && full.p.battery <= Plasmoid.configuration.batteryThreshold
                                ? Kirigami.Theme.negativeTextColor : Kirigami.Theme.textColor
                        }
                    }
                    PlasmaComponents.ProgressBar {
                        Layout.fillWidth: true
                        from: 0
                        to: 100
                        value: full.p.battery === null ? 0 : full.p.battery
                    }
                }
            }

            // Microphone (display only: muting is done by the button on the headset)
            RowLayout {
                Layout.fillWidth: true
                Layout.leftMargin: Kirigami.Units.smallSpacing
                Layout.rightMargin: Kirigami.Units.smallSpacing
                spacing: Kirigami.Units.smallSpacing

                Kirigami.Icon {
                    Layout.preferredWidth: Kirigami.Units.iconSizes.medium
                    Layout.preferredHeight: Kirigami.Units.iconSizes.medium
                    source: full.p.micMuted ? "microphone-sensitivity-muted" : "audio-input-microphone"
                }
                PlasmaComponents.Label {
                    Layout.fillWidth: true
                    text: full.p.micMuted ? i18n("Microphone muted") : i18n("Microphone on")
                    color: full.p.micMuted ? Kirigami.Theme.negativeTextColor : Kirigami.Theme.textColor
                }
                PlasmaComponents.Label {
                    text: i18n("Button on the headset")
                    opacity: 0.6
                    font: Kirigami.Theme.smallFont
                }
            }

            // Bluetooth device connected to the headset (display only)
            RowLayout {
                Layout.fillWidth: true
                Layout.leftMargin: Kirigami.Units.smallSpacing
                Layout.rightMargin: Kirigami.Units.smallSpacing
                spacing: Kirigami.Units.smallSpacing

                Kirigami.Icon {
                    Layout.preferredWidth: Kirigami.Units.iconSizes.medium
                    Layout.preferredHeight: Kirigami.Units.iconSizes.medium
                    source: full.p.btConnected ? "network-bluetooth-activated" : "network-bluetooth-inactive"
                }
                PlasmaComponents.Label {
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    text: !full.p.btConnected ? i18n("No Bluetooth device")
                        : full.p.btDevice ? i18n("Bluetooth: %1", full.p.btDevice)
                        : i18n("Bluetooth connected")
                    opacity: full.p.btConnected ? 1 : 0.6
                }
            }

            Kirigami.Separator { Layout.fillWidth: true }

            // Noise cancelling
            Choice {
                title: i18n("Noise cancelling")
                options: [
                    { value: "off", label: i18n("Off") },
                    { value: "anc", label: i18n("ANC") },
                    { value: "talkthrough", label: i18n("Talk-Through") }
                ]
                current: full.p.anc
                onChosen: value => full.p.send({ cmd: "set_anc", mode: value })
            }

            // Sidetone
            Choice {
                title: i18n("Sidetone")
                options: [
                    { value: "off", label: i18n("Off") },
                    { value: "low", label: i18n("Low") },
                    { value: "medium", label: i18n("Medium") },
                    { value: "high", label: i18n("High") }
                ]
                current: full.p.sidetone
                onChosen: value => full.p.send({ cmd: "set_sidetone", level: value })
            }

            Kirigami.Separator { Layout.fillWidth: true }

            // Lighting
            ColumnLayout {
                Layout.fillWidth: true
                Layout.leftMargin: Kirigami.Units.smallSpacing
                Layout.rightMargin: Kirigami.Units.smallSpacing
                spacing: Kirigami.Units.smallSpacing

                RowLayout {
                    Layout.fillWidth: true
                    PlasmaComponents.Label {
                        Layout.fillWidth: true
                        text: i18n("Lighting")
                        font.bold: true
                    }
                    PlasmaComponents.Switch {
                        checked: full.p.lightOn
                        onToggled: {
                            const on = checked;
                            checked = Qt.binding(() => full.p.lightOn);
                            full.p.send({ cmd: "set_light", on: on });
                        }
                    }
                }
                PlasmaComponents.ComboBox {
                    id: presetBox
                    Layout.fillWidth: true
                    enabled: full.p.lightPresets.length > 0
                    // The device doesn't report which preset is active: entry 0 is only the prompt.
                    model: [i18n("Apply preset …")].concat(full.p.lightPresets)
                    currentIndex: 0
                    onActivated: index => {
                        if (index > 0) {
                            if (!full.p.lightOn)
                                full.p.send({ cmd: "set_light", on: true });
                            full.p.send({ cmd: "apply_light_preset", name: full.p.lightPresets[index - 1] });
                        }
                        currentIndex = 0;
                    }
                }
            }

            // Error of the last command
            Kirigami.InlineMessage {
                Layout.fillWidth: true
                Layout.margins: Kirigami.Units.smallSpacing
                type: Kirigami.MessageType.Error
                visible: full.p.daemonOk && full.p.lastError !== ""
                text: full.p.lastError
            }
        }
    }

    /// Title plus a row of mutually exclusive buttons.
    component Choice: ColumnLayout {
        id: choice

        required property string title
        required property var options
        required property string current
        signal chosen(string value)

        Layout.fillWidth: true
        Layout.leftMargin: Kirigami.Units.smallSpacing
        Layout.rightMargin: Kirigami.Units.smallSpacing
        spacing: Kirigami.Units.smallSpacing

        PlasmaComponents.Label {
            text: choice.title
            font.bold: true
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing
            uniformCellSizes: true

            Repeater {
                model: choice.options
                PlasmaComponents.Button {
                    required property var modelData
                    Layout.fillWidth: true
                    text: modelData.label
                    checkable: true
                    checked: choice.current === modelData.value
                    // The device determines the state; the button only displays it.
                    onClicked: {
                        checked = Qt.binding(() => choice.current === modelData.value);
                        if (choice.current !== modelData.value)
                            choice.chosen(modelData.value);
                    }
                }
            }
        }
    }
}
