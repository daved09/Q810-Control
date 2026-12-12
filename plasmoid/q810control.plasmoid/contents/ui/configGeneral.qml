import QtQuick
import QtQuick.Controls as QQC2

import org.kde.kcmutils as KCM
import org.kde.kirigami as Kirigami

KCM.SimpleKCM {
    property alias cfg_showBatteryInPanel: showBattery.checked
    property alias cfg_notifyConnection: notifyConnection.checked
    property alias cfg_notifyBluetooth: notifyBluetooth.checked
    property alias cfg_notifyBattery: notifyBattery.checked
    property alias cfg_batteryThreshold: threshold.value
    property alias cfg_quantumctlPath: ctlPath.text
    property alias cfg_guiCommand: guiCommand.text

    Kirigami.FormLayout {
        QQC2.CheckBox {
            id: showBattery
            Kirigami.FormData.label: i18n("Panel:")
            text: i18n("Show battery level on the icon")
        }

        Item { Kirigami.FormData.isSection: true }

        QQC2.CheckBox {
            id: notifyConnection
            Kirigami.FormData.label: i18n("Notify:")
            text: i18n("when the headset or dongle connects or disconnects")
        }
        QQC2.CheckBox {
            id: notifyBluetooth
            text: i18n("when a Bluetooth device connects to the headset or disconnects")
        }
        QQC2.CheckBox {
            id: notifyBattery
            text: i18n("on low battery")
        }
        QQC2.SpinBox {
            id: threshold
            Kirigami.FormData.label: i18n("Battery low at:")
            enabled: notifyBattery.checked
            from: 5
            to: 50
            stepSize: 5
            textFromValue: (v, locale) => i18n("%1 %", v)
            valueFromText: (t, locale) => parseInt(t)
        }

        Item { Kirigami.FormData.isSection: true }

        QQC2.TextField {
            id: ctlPath
            Kirigami.FormData.label: i18n("quantumctl:")
            placeholderText: "quantumctl"
        }
        QQC2.TextField {
            id: guiCommand
            Kirigami.FormData.label: i18n("GUI:")
            placeholderText: "quantum-gui"
        }
    }
}
