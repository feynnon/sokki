import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.Commons
import qs.Commons as Commons
import qs.Ui

// What shows on screen while you dictate (`dictation.indicator` in
// sokki.toml), copied in behaviour from Superwhisper on Omarchy:
// - "glow": light rising from the bottom edge of the screen, breathing while
//   Sokki listens, a sweep along it while the text is worked out;
// - "pill": a small pill above the bottom edge with the same two states;
// - "off": nothing (the bar still shows the microphone).
// In the theme's accent colour. Visual only: it takes no keyboard and no
// clicks (an empty input region, as Omarchy's own OSD), so typing and
// clicking go on as before. Escape cancels through a key bind the daemon
// sets for the dictation's length, not through this window.
Item {
  id: root

  property var service: null
  readonly property var current: service ? service.current : null
  readonly property string dictation: current ? current.dictation : "idle"
  readonly property string kind: current && current.indicator ? current.indicator : "glow"
  readonly property bool listening: dictation === "listening"
  readonly property bool working: dictation === "transcribing"
  readonly property bool shown: !!service && service.connected && (listening || working) && kind !== "off"

  // Omarchy 4.6 has an accent; older shells don't.
  readonly property color accent: Commons.Color.accent !== undefined ? Commons.Color.accent : Commons.Color.urgent

  OverlayWindow {
    id: window
    shown: root.shown
    shownLayer: WlrLayer.Overlay
    shownKeyboardFocus: WlrKeyboardFocus.None
    WlrLayershell.namespace: "sokki-dictation"
    mask: Region {}

    // ------------------------------------------------------------ glow
    Item {
      id: glow
      visible: root.kind === "glow"
      anchors.left: parent.left
      anchors.right: parent.right
      anchors.bottom: parent.bottom
      // As tall as Superwhisper's (about 200 px at 1080p), so it reads over
      // a dark window too.
      height: Math.round(parent.height * 0.18)
      opacity: root.listening ? breath : 0.9

      // 0.55–1, while listening.
      property real breath: 1

      Rectangle {
        anchors.fill: parent
        gradient: Gradient {
          GradientStop { position: 0.0; color: Qt.rgba(root.accent.r, root.accent.g, root.accent.b, 0) }
          GradientStop { position: 0.55; color: Qt.rgba(root.accent.r, root.accent.g, root.accent.b, 0.18) }
          GradientStop { position: 0.85; color: Qt.rgba(root.accent.r, root.accent.g, root.accent.b, 0.5) }
          GradientStop { position: 1.0; color: Qt.rgba(root.accent.r, root.accent.g, root.accent.b, 0.85) }
        }
      }
      // The bright line at the very edge.
      Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: Math.max(3, Style.space(4))
        color: root.accent
        opacity: 1
      }
      // While working: a brighter band sweeping along the edge.
      Rectangle {
        id: sweep
        visible: root.working
        width: parent.width * 0.3
        height: parent.height
        anchors.bottom: parent.bottom
        x: -width
        gradient: Gradient {
          orientation: Gradient.Horizontal
          GradientStop { position: 0.0; color: Qt.rgba(root.accent.r, root.accent.g, root.accent.b, 0) }
          GradientStop { position: 0.5; color: Qt.rgba(root.accent.r, root.accent.g, root.accent.b, 0.45) }
          GradientStop { position: 1.0; color: Qt.rgba(root.accent.r, root.accent.g, root.accent.b, 0) }
        }
        NumberAnimation on x {
          running: root.shown && root.working && root.kind === "glow" && Style.duration(1000) > 0
          loops: Animation.Infinite
          from: -sweep.width
          to: glow.width
          duration: Style.duration(1100)
        }
      }

      SequentialAnimation on breath {
        running: root.shown && root.listening && root.kind === "glow" && Style.duration(1000) > 0
        loops: Animation.Infinite
        NumberAnimation { from: 1; to: 0.55; duration: Style.duration(900); easing.type: Easing.InOutSine }
        NumberAnimation { from: 0.55; to: 1; duration: Style.duration(900); easing.type: Easing.InOutSine }
        onRunningChanged: if (!running) glow.breath = 1
      }
    }

    // Up the side edges from the bottom corners, fading out.
    Repeater {
      model: root.kind === "glow" ? 2 : 0
      Rectangle {
        required property int index
        width: Math.round(parent.width * 0.012)
        height: Math.round(parent.height * 0.45)
        anchors.bottom: parent.bottom
        x: index === 0 ? 0 : parent.width - width
        opacity: glow.opacity
        gradient: Gradient {
          GradientStop { position: 0.0; color: Qt.rgba(root.accent.r, root.accent.g, root.accent.b, 0) }
          GradientStop { position: 1.0; color: Qt.rgba(root.accent.r, root.accent.g, root.accent.b, 0.6) }
        }
      }
    }

    // ------------------------------------------------------------ pill
    Rectangle {
      id: pill
      visible: root.kind === "pill"
      anchors.horizontalCenter: parent.horizontalCenter
      anchors.bottom: parent.bottom
      anchors.bottomMargin: Style.space(48)
      width: Style.space(76)
      height: Style.space(26)
      radius: height / 2
      color: Qt.alpha(Commons.Color.background, 0.95)
      border.color: root.accent
      border.width: Math.max(1, Style.space(2))

      Row {
        anchors.centerIn: parent
        spacing: Style.space(4)
        Repeater {
          model: 5
          Rectangle {
            required property int index
            width: Style.space(4)
            radius: width / 2
            anchors.verticalCenter: parent.verticalCenter
            color: root.accent
            // Listening: bars at rest heights that breathe; working: a wave.
            property real level: [0.45, 0.8, 1, 0.7, 0.4][index]
            height: Math.max(width, pill.height * 0.55 * level * bars.scale(index))
          }
        }
      }

      // An Item, not a QtObject: only an Item can hold the animation.
      Item {
        id: bars
        property real phase: 0
        function scale(i) {
          if (!root.working) return 0.75 + 0.25 * Math.sin(phase * 2 * Math.PI)
          return 0.35 + 0.65 * Math.abs(Math.sin(phase * 2 * Math.PI - i * 0.6))
        }
        NumberAnimation on phase {
          running: root.shown && root.kind === "pill" && Style.duration(1000) > 0
          loops: Animation.Infinite
          from: 0
          to: 1
          duration: Style.duration(root.working ? 900 : 1800)
        }
      }
    }
  }
}
