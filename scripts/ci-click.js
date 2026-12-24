// For the Mac's CI: a real click of the mouse at a place on the screen.
//   osascript -l JavaScript ci-click.js X Y
ObjC.import('CoreGraphics')
function run(argv) {
  const at = { x: Number(argv[0]), y: Number(argv[1]) }
  for (const kind of [$.kCGEventMouseMoved, $.kCGEventLeftMouseDown, $.kCGEventLeftMouseUp]) {
    $.CGEventPost($.kCGHIDEventTap, $.CGEventCreateMouseEvent($(), kind, at, $.kCGMouseButtonLeft))
    delay(0.1)
  }
}
