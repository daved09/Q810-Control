/*
 * Panel icon: headset with the battery level below; crossed-out microphone when muted.
 * Left click opens the popup, middle click cycles noise cancelling.
 */
import QtQuick

import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents
import org.kde.plasma.plasmoid

MouseArea {
    id: compact

    required property var plasmoidItem

    readonly property bool showBattery: Plasmoid.configuration.showBatteryInPanel && plasmoidItem.battery !== null

    acceptedButtons: Qt.LeftButton | Qt.MiddleButton
    hoverEnabled: true

    property bool wasExpanded: false
    onPressed: mouse => {
        if (mouse.button === Qt.LeftButton)
            wasExpanded = plasmoidItem.expanded;
    }
    onClicked: mouse => {
        if (mouse.button === Qt.MiddleButton) {
            if (plasmoidItem.headsetOn) {
                const next = { off: "anc", anc: "talkthrough", talkthrough: "off" }[plasmoidItem.anc] || "anc";
                plasmoidItem.send({ cmd: "set_anc", mode: next });
            }
            return;
        }
        plasmoidItem.expanded = !wasExpanded;
    }

    Kirigami.Icon {
        id: icon
        anchors.fill: parent
        source: Plasmoid.icon
        active: compact.containsMouse
        opacity: compact.plasmoidItem.headsetOn ? 1 : 0.5
    }

    Kirigami.Icon {
        anchors.right: parent.right
        anchors.top: parent.top
        width: Math.round(parent.width * 0.5)
        height: width
        visible: compact.plasmoidItem.micMuted
        source: "microphone-sensitivity-muted-symbolic"
        color: Kirigami.Theme.negativeTextColor
        isMask: true
    }

    PlasmaComponents.Label {
        id: badge
        visible: compact.showBattery
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        text: compact.plasmoidItem.battery + "%"
        font.pixelSize: Math.max(Kirigami.Theme.smallFont.pixelSize * 0.85, Math.round(parent.height * 0.32))
        font.bold: true
        color: compact.plasmoidItem.battery <= Plasmoid.configuration.batteryThreshold
            ? Kirigami.Theme.negativeTextColor : Kirigami.Theme.textColor
        leftPadding: 1
        rightPadding: 1
        background: Rectangle {
            color: Kirigami.Theme.backgroundColor
            opacity: 0.75
            radius: 2
        }
    }
}
