// For the Mac's CI: turn the mouse's wheel at a place on the screen.
//   osascript -l JavaScript ci-scroll.js X Y LINES     (fewer than none scrolls down)
ObjC.import('CoreGraphics')
function run(argv) {
  const at = { x: Number(argv[0]), y: Number(argv[1]) }
  $.CGEventPost($.kCGHIDEventTap, $.CGEventCreateMouseEvent($(), $.kCGEventMouseMoved, at, $.kCGMouseButtonLeft))
  delay(0.3)
  // 1: the wheel is counted in lines.
  $.CGEventPost($.kCGHIDEventTap, $.CGEventCreateScrollWheelEvent2($(), 1, 1, Number(argv[2]), 0, 0))
  delay(0.3)
}
